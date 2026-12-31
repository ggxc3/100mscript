//! The reference table is indexed by centres in EPSG:32634, including the
//! part of Slovakia west of the natural boundary of UTM zone 34.
use super::*;
use std::io::{BufRead, BufReader};

pub type Center = (i32, i32);

fn transform(Point(x, y): Point, inverse: bool) -> Point {
    let mut p = Point::default();
    blood::utm(x, y, inverse.into(), &mut p.0, &mut p.1);
    p
}
#[cfg(test)]
fn forward(p: Point) -> Point {
    transform(p, false)
}
fn inverse(p: Point) -> Point {
    transform(p, true)
}

fn corners(values: [f64; 8]) -> [(f64, f64); 4] {
    std::array::from_fn(|i| (values[2 * i], values[2 * i + 1]))
}
pub(crate) fn outline((east, north): Center) -> [(f64, f64); 4] {
    let mut xy = [0.; 8];
    blood::grid_outline(east, north, &mut xy);
    corners(xy)
}

pub const LABELS: [&str; 5] = ["POKRYTI", "KOD_OBEC", "KOD_OKRES", "SILNICE", "ZELEZNICE"];

#[derive(Clone, Copy)]
pub struct Cell {
    pub id: u32,
    pub residents: u32,
    pub center: Center,
    metadata: u32,
}
impl Cell {
    pub(crate) fn location(self) -> Point {
        inverse(Point(self.center.0.into(), self.center.1.into()))
    }
    pub fn projected(self) -> (f64, f64) {
        let Point(e, n) = projection::forward(self.location());
        (e, n)
    }
    pub fn outline(self) -> [(f64, f64); 4] {
        outline(self.center)
    }
    pub fn coordinates(self) -> (f64, f64) {
        let Point(lon, lat) = self.location();
        (lat, lon)
    }
}

impl From<blood::GridCell> for Cell {
    fn from(row: blood::GridCell) -> Self {
        Self {
            id: row.id,
            residents: row.residents,
            center: (row.east, row.north),
            metadata: row.metadata,
        }
    }
}

/// Dense cells and one-based center slots are immutable once loaded.
/// The membership mask keeps "wrong municipality" distinct from "not in
/// the definition", even when the map shows a single municipality.
#[derive(Default)]
pub struct Grid {
    cells: Vec<blood::GridCell>,
    slots: Vec<u32>,
    labels: Vec<[String; 5]>,
    members: Vec<u8>,
}
impl Grid {
    pub(super) fn match_samples(&self, points: &mut [blood::GridSample], last: &mut u64) {
        blood::grid_match(&self.cells, &self.slots, &self.members, points, last);
    }
    pub(super) fn cell(&self, point: blood::GridSample) -> Option<Cell> {
        point
            .index
            .checked_sub(1)
            .map(|i| self.cells[i as usize].into())
    }
    fn lookup(&self, Point(lon, lat): Point) -> Option<Cell> {
        let mut sample = [blood::GridSample {
            lon,
            lat,
            ..Default::default()
        }];
        let mut last = u64::MAX;
        self.match_samples(&mut sample, &mut last);
        self.cell(sample[0])
    }
    pub fn labels(&self, cell: Cell) -> &[String; 5] {
        &self.labels[cell.metadata as usize]
    }
    pub fn read(c: &Config, stop: &Cancellation) -> Result<Self> {
        let path = &c.coverage.grid_file_path;
        let mut csv = reader(path)?;
        let columns: Vec<_> = csv.headers()?.iter().map(str::to_string).collect();
        let [id, pop, east, north] =
            required_columns(&columns, !c.coverage.municipality_code.is_empty())?;
        let indices = LABELS.map(|key| find(&columns, &[key]));
        let mut metadata = HashMap::<[String; 5], u32>::new();
        let mut keys = [const { String::new() }; 5];
        let mut grid = Grid::default();
        let municipality = c.coverage.municipality_code.trim().as_bytes();
        let mut ids = Vec::new();
        let mut record = csv::ByteRecord::new();
        let encoding = c.encoding_overrides.get(path).copied().unwrap_or_default();
        let mut row = 1;
        while csv.read_byte_record(&mut record)? {
            row += 1;
            if row % 4096 == 0 {
                stop.check()?;
            }
            let field = |idx| encoding.decode(record.get(idx).unwrap_or_default());
            // The input can contain millions of rows. Extend the index
            // geometrically and release the temporary ID table after parsing.
            if grid.cells.len() >= grid.slots.len() / 4 * 3 {
                let size = grid.slots.len().max(512) * 2;
                grid.slots.resize(size, 0);
                ids.resize(size, 0);
                blood::grid_rebuild(&grid.cells, &mut ids, &mut grid.slots);
            }
            grid.cells.push(blood::GridCell::default());
            let status = blood::grid_insert(
                field(id)?.trim().as_bytes(),
                field(pop)?.trim().as_bytes(),
                field(east)?.trim().as_bytes(),
                field(north)?.trim().as_bytes(),
                &mut grid.cells,
                &mut ids,
                &mut grid.slots,
            );
            let item = grid.cells.last_mut().unwrap();
            match status {
                0 => {}
                1..=4 => {
                    let i = [id, pop, east, north][status as usize - 1];
                    bail!("Mriežka, riadok {row} · neplatné pole {}", columns[i]);
                }
                5 => bail!("Mriežka, riadok {row} · očakávam stredy UTM 34N v násobkoch 100 m."),
                6 => bail!("Mriežka, riadok {row} · duplicitné ID {}.", item.id),
                7 => bail!(
                    "Mriežka, riadok {row} · duplicitný stred {}, {}.",
                    item.east,
                    item.north
                ),
                _ => unreachable!(),
            }
            for (key, index) in keys.iter_mut().zip(indices) {
                key.clear();
                key.push_str(field(index)?.trim());
            }
            item.metadata = if let Some(&v) = metadata.get(&keys) {
                v
            } else {
                let v = u32::try_from(grid.labels.len())?;
                grid.members
                    .push(blood::grid_member(municipality, keys[1].as_bytes()));
                grid.labels.push(keys.clone());
                metadata.insert(keys.clone(), v);
                v
            };
        }
        ensure!(!grid.cells.is_empty(), "Prázdna definičná mriežka.");
        Ok(grid)
    }
}

/// Optional context for a map. The original definition is kept apart
/// from the set of visited zones and never enters coverage denominators.
pub struct ReferenceGrid {
    grid: Grid,
    count: usize,
    bounds: [(f64, f64); 4],
}

impl ReferenceGrid {
    pub fn read(path: &str, municipality: &str, stop: &Cancellation) -> Result<Self> {
        stop.check()?;
        let municipality = municipality.trim();
        let mut cfg = Config::default();
        cfg.coverage.grid_file_path = path.to_owned();
        cfg.coverage.municipality_code = municipality.to_owned();
        let grid = Grid::read(&cfg, stop)?;
        let mut extent = blood::GridExtent::default();
        for cells in grid.cells.chunks(16384) {
            stop.check()?;
            blood::grid_bounds(cells, &grid.members, &mut extent);
        }
        ensure!(extent.count > 0, "V mriežke chýbajú zóny pre túto obec.");
        let mut xy = [0.; 8];
        blood::grid_frame(&extent, &mut xy);
        Ok(Self {
            grid,
            count: extent.count as usize,
            bounds: corners(xy),
        })
    }
    pub fn corners(&self) -> [(f64, f64); 4] {
        self.bounds
    }
    pub fn count(&self) -> usize {
        self.count
    }
    pub fn at(&self, (e, n): (f64, f64)) -> Option<Cell> {
        self.grid.lookup(projection::inverse(Point(e, n)))
    }
    pub fn for_observation(&self, point: &Observation) -> Option<Cell> {
        self.grid.lookup(Point(point.longitude, point.latitude))
    }
    pub fn municipality(&self, cell: Cell) -> &str {
        self.grid
            .labels
            .get(cell.metadata as usize)
            .map_or("", |labels| labels[1].as_str())
    }
    fn visible(&self, min: (f64, f64), max: (f64, f64)) -> Vec<u32> {
        let mut hits = vec![0; self.count.min(25_000)];
        let n = blood::grid_visible(
            &self.grid.cells,
            &self.grid.slots,
            &self.grid.members,
            &[min.0, min.1, max.0, max.1],
            &mut hits,
        );
        hits.truncate(n as usize);
        hits
    }
    pub fn visit(&self, min: (f64, f64), max: (f64, f64), mut callback: impl FnMut(Cell)) {
        for index in self.visible(min, max) {
            callback(self.grid.cells[index as usize].into());
        }
    }
    /// Browser map buffer with ID, residents and the four projected corners.
    pub fn packed(&self, min: (f64, f64), max: (f64, f64)) -> Vec<f64> {
        let hits = self.visible(min, max);
        let mut data = vec![0.; 10 * hits.len()];
        if !data.is_empty() {
            blood::grid_pack(&self.grid.cells, &hits, &mut data);
        }
        data
    }
}

fn reader(path: &str) -> Result<csv::Reader<impl std::io::Read>> {
    let mut reader = BufReader::new(fs::File::open(path)?);
    let mut header = vec![];
    while reader.read_until(b'\n', &mut header)? > 0 {
        if header.iter().any(|b| !b.is_ascii_whitespace()) {
            break;
        }
        header.clear();
    }
    let sep = input::separator(&String::from_utf8_lossy(&header));
    use std::io::Read;
    let csv = csv::ReaderBuilder::new()
        .delimiter(sep as u8)
        .trim(csv::Trim::All)
        .from_reader(std::io::Cursor::new(header).chain(reader));

    Ok(csv)
}

fn required_columns(columns: &[String], code: bool) -> Result<[usize; 4]> {
    let mut seen = HashSet::new();
    for col in columns {
        ensure!(seen.insert(token(col)), "Duplicitný stĺpec mriežky {col}.");
    }
    let required = |key: &str| -> Result<usize> {
        let i = find(columns, &[key]);
        ensure!(i != usize::MAX, "V mriežke chýba stĺpec {key}.");
        Ok(i)
    };
    let (id, pop, east, north) = (
        required("ID")?,
        required("POCET_OBYV")?,
        required("X_UTM")?,
        required("Y_UTM")?,
    );

    if code {
        required("KOD_OBEC")?;
    }
    Ok([id, pop, east, north])
}

/// Cheap file-role check. Coordinates, duplicate IDs and residents are
/// validated during inspection, after the user has selected both inputs.
pub fn check_grid_header(path: &str) -> Result<()> {
    let mut csv = reader(path).with_context(|| format!("Mriežka · {path}"))?;
    let columns: Vec<_> = csv.headers()?.iter().map(str::to_string).collect();
    if required_columns(&columns, false).is_err()
        && find(&columns, &["latitude", "lat"]) != usize::MAX
        && find(&columns, &["longitude", "lon", "lng"]) != usize::MAX
    {
        bail!(
            "Tu má byť mriežka územia. Súbor obsahuje polohy meraní. Potrebujeme čísla zón a stredy v UTM 34N."
        );
    }
    required_columns(&columns, false)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_zone_34_matches_proj_even_in_the_west() {
        // Independent EPSG:4326 -> EPSG:32634 references, longitude first.
        for (gps, utm) in [
            (
                Point(17.10075, 48.14),
                Point(209945.67803436, 5339217.02412407),
            ),
            (
                Point(17.10095, 48.14),
                Point(209960.55296040, 5339216.26902734),
            ),
            (
                Point(22.55, 49.05),
                Point(613255.45648460, 5434171.23688500),
            ),
            (
                Point(16.8333, 48.),
                Point(189211.41322219, 5324705.32414682),
            ),
            (Point(21., 49.5), Point(500000., 5483040.82718954)),
        ] {
            assert!(forward(gps).distance(utm) < 0.0001);
            assert!(inverse(utm).distance(gps) < 1e-8);
        }
    }

    #[test]
    fn large_grid_reindexes_and_browser_map_matches_visible_desktop_cells() {
        use std::{fmt::Write as _, io::Write as _};
        let stop = Cancellation::default();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut csv = String::from("ID,POCET_OBYV,X_UTM,Y_UTM,KOD_OBEC\n");
        for i in 0u32..18_432 {
            let code = if i % 3 == 0 { "0012" } else { "12" };
            let e = 200000 + i % 128 * 100;
            let n = 5339200 + i / 128 * 100;
            let id = if i == 1 { u32::MAX } else { i };
            writeln!(csv, "{id},+{i},{e},{n},{code}").unwrap();
        }
        file.write_all(csv.as_bytes()).unwrap();
        let path = file.path().to_owned();
        let path = path.to_str().unwrap();
        let all = ReferenceGrid::read(path, "", &stop).unwrap();
        let town = ReferenceGrid::read(path, "0012", &stop).unwrap();
        assert_eq!((all.count(), town.count()), (18432, 6144));
        for i in [0u32, 1, 766, 767, 768, 1536, 10000, 18431] {
            let east = 200000 + i % 128 * 100;
            let north = 5339200 + i / 128 * 100;
            let gps = inverse(Point(east.into(), north.into()));
            let cell = all.grid.lookup(gps).unwrap();
            assert_eq!(cell.id, if i == 1 { u32::MAX } else { i });
            assert_eq!(cell.residents, i);
            assert_eq!(town.grid.lookup(gps).is_some(), i % 3 == 0);
        }
        let fix = |east, row| {
            let Point(lon, lat) = inverse(Point(east, 5339200.));
            blood::GridSample {
                lon,
                lat,
                row,
                ..Default::default()
            }
        };
        let mut points = [
            fix(199900., 0),
            fix(199900., 0),
            fix(200100., 1),
            fix(200100., 1),
            fix(200000., 2),
        ];
        let mut previous = u64::MAX;
        town.grid.match_samples(&mut points[..1], &mut previous);
        town.grid.match_samples(&mut points[1..3], &mut previous);
        town.grid.match_samples(&mut points[3..], &mut previous);
        assert_eq!(points.map(|p| p.reject), [1, 0, 2, 0, 0]);
        assert_eq!(points.map(|p| p.index), [0, 0, 0, 0, 1]);
        let Point(x, y) = projection::forward(inverse(Point(200000., 5339200.)));
        let lo = (x - 300., y - 300.);
        let hi = (x + 900., y + 900.);
        let mut expected = Vec::new();
        town.visit(lo, hi, |cell| {
            expected.extend([cell.id as f64, cell.residents as f64]);
            for (x, y) in cell.outline() {
                expected.extend([x, y])
            }
        });
        assert!(!expected.is_empty());
        assert_eq!(town.packed(lo, hi), expected);
        assert!(
            all.packed((x - 25000., y - 25000.), (x + 25000., y + 25000.))
                .is_empty()
        );
        file.write_all(b"0,0,500000,5400000,0012\n").unwrap();
        let message = ReferenceGrid::read(path, "", &stop)
            .err()
            .unwrap()
            .to_string();
        assert!(
            message.contains("18434") && message.contains("duplicitné ID 0"),
            "{message}"
        );
    }
}
