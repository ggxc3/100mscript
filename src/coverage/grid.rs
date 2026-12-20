//! The reference table is indexed by centres in EPSG:32634, including the
//! part of Slovakia west of the natural boundary of UTM zone 34.
use super::*;
use std::io::{BufRead, BufReader};

pub type Center = (i32, i32);

// Krüger's transverse Mercator series to fourth order in the third
// flattening. Only the central meridian of zone 34N is used.
struct Utm {
    e: f64,
    scale: f64,
    alpha: [f64; 4],
    beta: [f64; 4],
}
static UTM: LazyLock<Utm> = LazyLock::new(|| {
    let f = 1. / 298.257223563_f64;
    let n = f / (2. - f);
    let (a, b, c) = (n * n, n.powi(3), n.powi(4));
    Utm {
        e: (f * (2. - f)).sqrt(),
        scale: 0.9996 * 6378137. / (1. + n) * (1. + a / 4. + c / 64.),
        alpha: [
            n / 2. - 2. * a / 3. + 5. * b / 16. + 41. * c / 180.,
            13. * a / 48. - 3. * b / 5. + 557. * c / 1440.,
            61. * b / 240. - 103. * c / 140.,
            49561. * c / 161280.,
        ],
        beta: [
            n / 2. - 2. * a / 3. + 37. * b / 96. - c / 360.,
            a / 48. + b / 15. - 437. * c / 1440.,
            17. * b / 480. - 37. * c / 840.,
            4397. * c / 161280.,
        ],
    }
});

fn series(xi: f64, eta: f64, coefficients: &[f64; 4]) -> (f64, f64) {
    let (mut x, mut y) = (0., 0.);
    for (j, k) in coefficients.iter().enumerate() {
        let v = 2. * (j + 1) as f64;
        let (s, c) = (v * xi).sin_cos();
        x += k * s * (v * eta).cosh();
        y += k * c * (v * eta).sinh();
    }
    (x, y)
}

fn forward(Point(lon, lat): Point) -> Point {
    let p = &*UTM;
    let phi = lat.to_radians();
    let (s, c) = (lon - 21.).to_radians().sin_cos();
    let t = (phi.tan().asinh() - p.e * (p.e * phi.sin()).atanh()).sinh();
    let xi = t.atan2(c);
    let eta = (s / t.hypot(c)).asinh();
    let (dx, dy) = series(xi, eta, &p.alpha);
    Point(500_000. + p.scale * (eta + dy), p.scale * (xi + dx))
}

fn inverse(Point(east, north): Point) -> Point {
    let p = &*UTM;
    let (x, y) = (north / p.scale, (east - 500_000.) / p.scale);
    let (dx, dy) = series(x, y, &p.beta);
    let (xi, eta) = (x - dx, y - dy);
    let lon = eta.sinh().atan2(xi.cos());
    let q = (xi.sin() / eta.cosh()).atanh();
    let mut phi = q.sinh().atan();
    for _ in 0..6 {
        phi = (q + p.e * (p.e * phi.sin()).atanh()).sinh().atan();
    }
    Point(21. + lon.to_degrees(), phi.to_degrees())
}

/// Transform each corner separately. A square in UTM is rotated relative
/// to the metric S-JTSK coordinate system used by the desktop map.
pub(crate) fn outline((east, north): Center) -> [(f64, f64); 4] {
    [(-50., -50.), (50., -50.), (50., 50.), (-50., 50.)].map(|(x, y)| {
        let Point(e, n) = projection::forward(inverse(Point(east as f64 + x, north as f64 + y)));
        (e, n)
    })
}

fn snap(Point(e, n): Point) -> Center {
    let rounded = |v: f64| ((v / 100.).round() * 100.) as i32;
    (rounded(e), rounded(n))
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

pub struct Grid {
    // Keep the coordinates only in the key. A grid for a whole country can
    // contain several million cells, only a fraction of which are visited.
    cells: HashMap<Center, [u32; 3]>,
    // Most cells in a national definition file share the same few attributes.
    labels: Vec<[String; 5]>,
}
impl Grid {
    pub fn lookup(&self, gps: Point) -> Option<Cell> {
        let center = snap(forward(gps));
        let &[id, residents, metadata] = self.cells.get(&center)?;
        Some(Cell {
            center,
            id,
            residents,
            metadata,
        })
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
        let mut labels = Vec::new();
        let mut cells = HashMap::new();
        let mut ids = HashSet::new();
        let mut record = csv::ByteRecord::new();
        let encoding = c.encoding_overrides.get(path).copied().unwrap_or_default();
        let mut row = 1;
        while csv.read_byte_record(&mut record)? {
            row += 1;
            if row % 4096 == 0 {
                stop.check()?;
            }
            let field = |idx| encoding.decode(record.get(idx).unwrap_or_default());
            let integer = |i: usize| -> Result<u32> {
                field(i)?.trim().parse::<u32>().with_context(|| {
                    format!("Mriežka, riadok {row} · neplatné pole {}", columns[i])
                })
            };
            let id = integer(id)?;
            let residents = integer(pop)?;
            let (e, n) = (integer(east)?, integer(north)?);
            ensure!(
                e > 0 && e <= 1_000_000 && n > 0 && n <= 10_000_000 && e % 100 == 0 && n % 100 == 0,
                "Mriežka, riadok {row} · očakávam stredy UTM 34N v násobkoch 100 m."
            );
            let center = (e as i32, n as i32);
            ensure!(
                ids.insert(id),
                "Mriežka, riadok {row} · duplicitné ID {id}."
            );
            for (key, index) in keys.iter_mut().zip(indices) {
                key.clear();
                key.push_str(field(index)?.trim());
            }
            let label = if let Some(&v) = metadata.get(&keys) {
                v
            } else {
                let v = u32::try_from(labels.len())?;
                labels.push(keys.clone());
                metadata.insert(keys.clone(), v);
                v
            };
            ensure!(
                cells.insert(center, [id, residents, label]).is_none(),
                "Mriežka, riadok {row} · duplicitný stred {e}, {n}."
            );
        }
        ensure!(!cells.is_empty(), "Prázdna definičná mriežka.");
        Ok(Self { cells, labels })
    }
}

/// Optional context for a map. The original definition is kept apart
/// from the set of visited zones and never enters coverage denominators.
pub struct ReferenceGrid {
    grid: Grid,
    bounds: [(f64, f64); 4],
}

impl ReferenceGrid {
    pub fn read(path: &str, municipality: &str, stop: &Cancellation) -> Result<Self> {
        stop.check()?;
        let municipality = municipality.trim();
        let mut cfg = Config::default();
        cfg.coverage.grid_file_path = path.to_owned();
        cfg.coverage.municipality_code = municipality.to_owned();
        let mut grid = Grid::read(&cfg, stop)?;
        let mut min = (i32::MAX, i32::MAX);
        let mut max = (i32::MIN, i32::MIN);
        grid.cells.retain(|&(x, y), row| {
            if !municipality.is_empty() && grid.labels[row[2] as usize][1] != municipality {
                return false;
            }
            min.0 = min.0.min(x);
            min.1 = min.1.min(y);
            max.0 = max.0.max(x);
            max.1 = max.1.max(y);
            true
        });
        stop.check()?;
        ensure!(
            !grid.cells.is_empty(),
            "V mriežke chýbajú zóny pre túto obec."
        );
        let bounds = [min, (min.0, max.1), max, (max.0, min.1)].map(|(x, y)| {
            let Point(e, n) = projection::forward(inverse(Point(x as f64, y as f64)));
            (e, n)
        });
        Ok(Self { grid, bounds })
    }
    pub fn corners(&self) -> [(f64, f64); 4] {
        self.bounds
    }
    pub fn count(&self) -> usize {
        self.grid.cells.len()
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
    /// Only probe centres near the visible S-JTSK rectangle. In particular
    /// never project millions of national grid cells for a single pan.
    pub fn visit(&self, min: (f64, f64), max: (f64, f64), mut callback: impl FnMut(Cell)) {
        let corners = [min, (min.0, max.1), max, (max.0, min.1)]
            .map(|(e, n)| snap(forward(projection::inverse(Point(e, n)))));
        let span = |axis: fn(&Center) -> i32| {
            let lo = corners.iter().map(axis).min().unwrap().saturating_sub(100);
            let hi = corners.iter().map(axis).max().unwrap().saturating_add(100);
            (lo, hi)
        };
        let (x0, x1) = span(|v| v.0);
        let (y0, y1) = span(|v| v.1);
        let count = |a: i32, b: i32| u64::from(a.abs_diff(b) / 100 + 1);
        if count(x0, x1) * count(y0, y1) > 25_000 {
            return;
        }
        for x in (x0..=x1).step_by(100) {
            for y in (y0..=y1).step_by(100) {
                let center = (x, y);
                if let Some(&[id, residents, metadata]) = self.grid.cells.get(&center) {
                    callback(Cell {
                        id,
                        residents,
                        center,
                        metadata,
                    });
                }
            }
        }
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
        assert_eq!(snap(Point(209950., 5339250.)), (210000, 5339300));
        assert_eq!(snap(Point(209949.999, 5339249.999)), (209900, 5339200));
    }
}
