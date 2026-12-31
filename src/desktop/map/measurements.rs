use super::*;
use engine::{MapInput, Observation, Observations};
use std::collections::BTreeSet;

pub(super) type Network = (u16, u16);
const BLOCK: usize = 256;
pub(super) fn network_id(network: Option<Network>) -> u64 {
    network.map_or(u64::MAX, |(mcc, mnc)| u64::from(mcc) << 16 | u64::from(mnc))
}

/// A result may outlive edits to the list or to a file on disk. Never
/// overlay the current import onto results from a different set of sources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::desktop) struct Inputs {
    files: Vec<MapInput>,
    pub(super) grid: Option<(String, String)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Version(Vec<(u64, SystemTime)>);

impl Inputs {
    /// Use the stream selected for the finished calculation. A generic
    /// Latitude/Longitude/RSRP CSV may have no technology in its header.
    pub(super) fn report_streams(&self, config: &Config) -> Vec<&'static str> {
        self.files
            .iter()
            .map(|f| {
                if config.task() == Mode::Frequencies {
                    if f.technology == Some(Technology::Lte) {
                        "lte"
                    } else {
                        "5g"
                    }
                } else {
                    f.technology.unwrap_or(config.coverage.technology).label()
                }
            })
            .collect()
    }

    fn stamp(path: &str) -> Option<(u64, SystemTime)> {
        let metadata = std::fs::metadata(path).ok()?;
        Some((metadata.len(), metadata.modified().ok()?))
    }

    // Picking a time needs measurements but works before a grid is supplied.
    pub(super) fn csv_version(&self) -> Option<Version> {
        self.files
            .iter()
            .map(|f| Self::stamp(&f.path))
            .collect::<Option<Vec<_>>>()
            .map(Version)
    }

    fn with_grid(&self, mut files: Version) -> Option<Version> {
        if let Some((path, _)) = &self.grid {
            files.0.push(Self::stamp(path)?);
        }
        Some(files)
    }

    pub fn version(&self) -> Option<Version> {
        self.with_grid(self.csv_version()?)
    }
}

pub(super) struct SourceData {
    pub name: String,
    pub data: Observations,
    pub error: Option<String>,
    pub networks: BTreeSet<Network>,
}

/// Contiguous blocks in acquisition order. Skip whole blocks while panning
/// a long trace. Every row, including co-located fixes, remains selectable.
struct Chunk {
    source: usize,
    start: usize,
    extent: Extent,
    offset: usize,
    rows: Vec<u16>,
}
#[derive(Default)]
pub(super) struct Subset {
    pub len: usize,
    pub timed: usize,
    pub extent: Extent,
    chunks: Vec<Chunk>,
}

impl Subset {
    fn new(
        files: &[SourceData],
        network: Option<Network>,
        include: impl Fn(usize) -> bool,
    ) -> Self {
        let mut subset = Self::default();
        let mut entries = [blood::MapEntry::default(); BLOCK];
        let mut rows = [0; BLOCK];
        let mut timed = 0;
        for (i, f) in files.iter().enumerate() {
            if !include(i) || network.is_some_and(|n| !f.networks.contains(&n)) {
                continue;
            }
            for (part, points) in f.data.points.chunks(BLOCK).enumerate() {
                for (entry, p) in entries.iter_mut().zip(points) {
                    *entry = blood::MapEntry {
                        x: p.east,
                        y: p.north,
                        network: network_id(p.network),
                        timed: p.time.is_some().into(),
                    };
                }
                let mut area = Extent::default().metric();
                let n = blood::map_subset(
                    &entries[..points.len()],
                    network_id(network),
                    &mut area,
                    &mut rows,
                    &mut timed,
                ) as usize;
                if n != 0 {
                    let extent = Extent::from(area);
                    subset.chunks.push(Chunk {
                        source: i,
                        start: subset.len,
                        offset: part * BLOCK,
                        extent,
                        rows: rows[..n].to_vec(),
                    });
                    subset.len += n;
                    subset.extent.include(extent);
                }
            }
        }
        subset.timed = timed as usize;
        subset
    }
}

#[derive(Clone)]
pub(super) struct Raw {
    pub files: Arc<Vec<SourceData>>,
    pub visible: Arc<Subset>,
    pub file: Option<usize>,
    pub network: Option<Network>,
    pub selected: usize,
    pub version: Option<Version>,
    pub csv_version: Option<Version>,
}

impl Raw {
    fn read(input: &Inputs, stop: &engine::Cancellation) -> Option<Self> {
        let csv_version = input.csv_version();
        let version = csv_version.clone().and_then(|v| input.with_grid(v));
        let mut files = vec![];
        for file in &input.files {
            if stop.is_cancelled() {
                return None;
            }
            let (data, error) = match engine::read_observations(file, stop) {
                Ok(data) => (data, None),
                Err(e) => (Observations::default(), Some(format!("{e:#}"))),
            };
            let networks = data.points.iter().filter_map(|p| p.network).collect();
            files.push(SourceData {
                name: measurement_name(&file.path, file.technology),
                data,
                error,
                networks,
            });
        }
        if stop.is_cancelled() {
            return None;
        }
        let visible = Arc::new(Subset::new(&files, None, |_| true));
        let csv_version = csv_version.filter(|v| Some(v) == input.csv_version().as_ref());
        let version = version.filter(|before| {
            Some(before)
                == csv_version
                    .clone()
                    .and_then(|v| input.with_grid(v))
                    .as_ref()
        });
        Some(Self {
            files: Arc::new(files),
            visible,
            file: None,
            network: None,
            selected: 0,
            version,
            csv_version,
        })
    }
    pub fn filter(&mut self, file: Option<usize>, network: Option<Network>) {
        self.file = file;
        self.network = network;
        self.visible = Arc::new(Subset::new(&self.files, network, |i| {
            file.is_none_or(|f| f == i)
        }));
        self.selected = 0;
    }

    /// Intersect the overlay with the printed layer. Never widen a user's
    /// file or network filter, or highlight an unrelated row after filtering.
    pub fn for_layer(&self, layer: &MapLayer, streams: &[&str]) -> Option<Self> {
        let network = if layer.combined() {
            self.network
        } else {
            let key = (layer.mcc.parse().ok()?, layer.mnc.parse().ok()?);
            if self.network.is_some_and(|n| n != key) {
                return None;
            }
            Some(key)
        };
        let technology = layer.technology.unwrap_or_default().as_bytes();
        let visible = Subset::new(&self.files, network, |i| {
            blood::map_print_stream(
                i as u64,
                self.file.map_or(u64::MAX, |f| f as u64),
                technology,
                streams.get(i).copied().unwrap_or_default().as_bytes(),
            ) != 0
        });
        if visible.len == 0 {
            return None;
        }
        let index = self.source_row(self.selected).and_then(|(source, row)| {
            visible.chunks.iter().find_map(|c| {
                if c.source != source || row < c.offset || row >= c.offset + BLOCK {
                    return None;
                }
                c.rows
                    .binary_search(&((row - c.offset) as u16))
                    .ok()
                    .map(|pos| c.start + pos)
            })
        });
        Some(Self {
            // A print-only view may have no selected point on this page.
            selected: index.unwrap_or(visible.len),
            visible: Arc::new(visible),
            network,
            ..self.clone()
        })
    }
    pub fn current(&self) -> Option<(&SourceData, &Observation)> {
        let (source, p) = self.at(self.selected)?;
        Some((&self.files[source], p))
    }
    pub fn at(&self, i: usize) -> Option<(usize, &Observation)> {
        let (source, row) = self.source_row(i)?;
        Some((source, &self.files[source].data.points[row]))
    }
    fn source_row(&self, i: usize) -> Option<(usize, usize)> {
        let index = self
            .visible
            .chunks
            .partition_point(|c| c.start <= i)
            .checked_sub(1)?;
        let chunk = &self.visible.chunks[index];
        let row = *chunk.rows.get(i - chunk.start)?;
        Some((chunk.source, chunk.offset + usize::from(row)))
    }
    pub fn shown_files(&self) -> impl Iterator<Item = &SourceData> {
        self.files
            .iter()
            .enumerate()
            .filter(|(i, _)| self.file.is_none_or(|s| s == *i))
            .map(|(_, f)| f)
    }
    pub fn timed_rows(&self, start: i64, end: i64) -> usize {
        let mut times = [0; BLOCK];
        let mut count = 0;
        for chunk in &self.visible.chunks {
            let points = &self.files[chunk.source].data.points;
            let mut n = 0;
            for &row in &chunk.rows {
                if let Some(t) = points[chunk.offset + usize::from(row)].time {
                    times[n] = t;
                    n += 1;
                }
            }
            count += blood::map_time_count(&times[..n], start, end);
        }
        count as usize
    }
    pub fn visit(&self, area: Extent, mut f: impl FnMut(usize, &Observation)) {
        let mut vertices = [blood::MapXY::default(); BLOCK];
        let mut hits = [0; BLOCK];
        let frame = area.metric();
        for c in &self.visible.chunks {
            let inside = blood::map_block(&frame, &c.extent.metric());
            if inside == 0 {
                continue;
            }
            let points = &self.files[c.source].data.points;
            let at = |row: u16| &points[c.offset + usize::from(row)];
            if inside == 2 {
                for (i, &row) in c.rows.iter().enumerate() {
                    f(c.start + i, at(row));
                }
                continue;
            }
            for (v, &row) in vertices.iter_mut().zip(&c.rows) {
                let p = at(row);
                *v = blood::MapXY {
                    x: p.east,
                    y: p.north,
                };
            }
            let n = blood::map_inside(&frame, &vertices[..c.rows.len()], &mut hits) as usize;
            for &hit in &hits[..n] {
                let i = usize::from(hit);
                f(c.start + i, at(c.rows[i]));
            }
        }
    }

    pub fn probes(&self, area: Extent, mut consume: impl FnMut(&mut [blood::MapProbe])) {
        let mut probes = [blood::MapProbe::default(); BLOCK];
        let mut n = 0;
        self.visit(area, |i, p| {
            probes[n] = probe(i, (p.east, p.north), p.heading);
            n += 1;
            if n == BLOCK {
                consume(&mut probes);
                n = 0;
            }
        });
        if n > 0 {
            consume(&mut probes[..n]);
        }
    }
}

impl Desktop {
    pub(in crate::desktop) fn map_inputs(&self, cx: &App) -> Inputs {
        let names = self.columns.each_ref().map(|m| m.names(cx));
        let mut files = vec![];
        for source in &self.sources {
            if self.frequency() && !source.sqc.is_empty() {
                for (_, input) in source.sqc_frequencies() {
                    let (index, tech) = if input.technology == "lte" {
                        (1, Technology::Lte)
                    } else {
                        (2, Technology::Sa)
                    };
                    let mut cols = names[index].clone();
                    cols.insert("frequency".to_owned(), input.frequency_column);
                    files.push(MapInput {
                        path: input.file_path,
                        technology: Some(tech),
                        names: cols,
                        ..Default::default()
                    });
                }
                continue;
            }
            let (mut cols, technology) = if self.task.is_coverage() {
                let inferred = source.schema.as_ref().map(|s| s.technology.as_str());
                let selected = match inferred {
                    Some("gsm") => Some(Technology::Gsm),
                    Some("lte") => Some(Technology::Lte),
                    Some("5g")
                        if !matches!(
                            self.coverage.technology,
                            Technology::Sa | Technology::Nsa
                        ) =>
                    {
                        None
                    }
                    Some("unknown") if !self.coverage.manual_tech => None,
                    _ => Some(self.coverage.technology),
                };
                (names[3].clone(), selected)
            } else if self.frequency() {
                match source.technology.as_str() {
                    "lte" => (names[1].clone(), Some(Technology::Lte)),
                    "5g" => (names[2].clone(), None),
                    _ => (Names::new(), None),
                }
            } else {
                (
                    names[0].clone(),
                    engine::is_sqc(&source.path).then(|| self.zone_stream().technology()),
                )
            };
            if self.frequency()
                && let Some(s) = &source.frequency
                && let Some(freq) = selected(s, cx)
            {
                cols.insert("frequency".to_owned(), freq);
            }
            if let Some(schema) = &source.schema {
                // Automatic mappings from a union of headers can use Lat in
                // one file and Latitude in another. Keep custom choices strict.
                for (key, aliases) in [
                    ("latitude", &["latitude", "lat"][..]),
                    ("longitude", &["longitude", "lon", "lng"][..]),
                ] {
                    if let Some(col) = cols.get(key)
                        && aliases.contains(&engine::token(col).as_str())
                        && !schema
                            .columns
                            .iter()
                            .any(|name| engine::token(name) == engine::token(col))
                    {
                        cols.remove(key);
                    }
                }
            }
            files.push(MapInput {
                path: source.path.clone(),
                encoding: source.charset(cx),
                names: cols,
                technology,
            });
        }
        let mut add = |paths: &[String], tech, names: Names| {
            for path in paths {
                if !files.iter().any(|f| {
                    &f.path == path && (!engine::is_sqc(path) || f.technology == Some(tech))
                }) {
                    files.push(MapInput {
                        path: path.clone(),
                        technology: Some(tech),
                        names: names.clone(),
                        ..Default::default()
                    });
                }
            }
        };
        if self.task == Mode::Zones && self.mobile {
            add(&self.lte_inputs(), Technology::Lte, Names::new());
        }
        if self.task.is_coverage() {
            if self.coverage.technology == Technology::Nsa
                || self.task == Mode::Area
                    && self.reporting()
                    && self.coverage.technology == Technology::Sa
            {
                add(&self.lte_inputs(), Technology::Lte, Names::new());
            }
            if self.task == Mode::Area && self.reporting() {
                let mut names = Names::new();
                if self.coverage.gsm_sch {
                    names.insert("rsrp".into(), "SCHPower".into());
                }
                add(&self.coverage.gsm, Technology::Gsm, names);
            }
        }
        let grid = (self.task == Mode::Area)
            .then(|| {
                (
                    value(&self.coverage.grid, cx),
                    value(&self.coverage.code, cx),
                )
            })
            .filter(|(path, _)| !path.is_empty());
        Inputs { files, grid }
    }

    pub(in crate::desktop) fn clear_map_inputs(&mut self) {
        let map = &mut self.map;
        if let Some(task) = map.reader.take() {
            task.cancel();
        }
        map.raw = None;
        map.cut = None;
        map.preview = Default::default();
        map.inputs = None;
        map.failure = None;
        map.target = None;
        if self.page == Page::Map {
            map.stage = Stage::Raw;
            map.inspect_raw = true;
            map.camera = Camera::default();
        }
    }
    pub(in crate::desktop) fn load_map_inputs(&mut self, cx: &mut Cx) {
        if self.loading || self.page != Page::Map || self.map.stage == Stage::Results {
            return;
        }
        let inputs = self.map_inputs(cx);
        if self.map.inputs.as_ref() == Some(&inputs) {
            return;
        }
        if let Some(stop) = self.map.reader.take() {
            stop.cancel();
        }
        self.map.raw = None;
        self.map.preview = Default::default();
        self.map.failure = None;
        self.map.inputs = Some(inputs.clone());
        if inputs.files.is_empty() {
            self.map.camera = Camera::default();
            return;
        }
        let stop = engine::Cancellation::default();
        self.map.reader = Some(stop.clone());
        let cancel = stop.clone();
        let task =
            cx.background_spawn(
                async move { std::panic::catch_unwind(|| Raw::read(&inputs, &cancel)) },
            );
        cx.spawn(async move |this, cx| {
            let raw = task.await;
            let _ = this.update(cx, |a, cx| {
                if stop.is_cancelled() {
                    return;
                }
                a.map.reader = None;
                if let Ok(Some(raw)) = raw {
                    a.map.raw = Some(raw);
                    a.map.check_version(a.active.result.as_ref());
                    a.show_target(cx);
                } else {
                    a.map.failure = Some("Body sa nepodarilo načítať. Obnov vstupy.".into());
                }
                if a.map.stage != Stage::Results && !a.map.camera.moved {
                    a.fit_map();
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Desktop {
    pub(in crate::desktop) fn open_raw_row(&mut self, path: String, row: usize, cx: &mut Cx) {
        self.navigate(Page::Map, cx);
        self.map.target = Some((path, row));
        self.show_target(cx);
    }
    fn show_target(&mut self, cx: &mut Cx) {
        if self.map.reader.is_some() {
            return;
        }
        let Some((path, line)) = self.map.target.take() else {
            return;
        };
        let index = self
            .map
            .inputs
            .as_ref()
            .and_then(|input| input.files.iter().position(|f| f.path == path));
        if let Some(i) = index
            && let Some(raw) = self.map.raw.as_mut()
            && let Some(source) = raw.files.get(i)
            && let Some(j) = source.data.points.iter().position(|p| p.row == line)
        {
            let p = &source.data.points[j];
            self.map.camera.center = (p.east, p.north);
            self.map.camera.moved = true;
            raw.filter(Some(i), None);
            raw.selected = j;
            self.map.inspect_raw = true;
            cx.notify();
        } else {
            self.flash(
                "Riadok sa nepodarilo zobraziť. Skontrolujte polohu a zdrojový súbor.",
                cx,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tunnel_at(center: XY) -> &'static tunnels::Tunnel {
        let frame = Bounds::new(point(px(0.), px(0.)), size(px(740.), px(400.)));
        let view = View {
            frame,
            center,
            scale: 1.,
        };
        tunnels::hit(view, frame.center()).unwrap()
    }

    fn passes(tunnel: &tunnels::Tunnel, files: &[String]) -> Vec<[(i64, usize); 2]> {
        let dir = tempfile::tempdir().unwrap();
        let files = files
            .iter()
            .enumerate()
            .map(|(i, data)| {
                let path = dir.path().join(format!("test{i}.csv"));
                std::fs::write(
                    &path,
                    format!("Date;Time;Latitude;Longitude;MCC;MNC\n{data}"),
                )
                .unwrap();
                MapInput {
                    path: path.to_str().unwrap().into(),
                    ..Default::default()
                }
            })
            .collect();
        let raw = Raw::read(&Inputs { files, grid: None }, &Default::default()).unwrap();
        tunnel.passes(&raw)
    }

    #[test]
    fn shared_tunnel_label_finds_both_bores_at_offset_portals() {
        // The two Sitina bores have distinct portals and opposite directions.
        let csv = "10.9.2026;14:00:00;48.1735003;17.0637418;231;1
10.9.2026;14:01:00;48.1634682;17.0742034;231;1
10.9.2026;14:10:00;48.1636529;17.0743263;231;1
10.9.2026;14:11:00;48.1736125;17.0638876;231;1\n";
        for at in [(-576475.59, -1277956.75), (-576471.05, -1277886.89)] {
            let tube = tunnel_at(at);
            assert_eq!(tube.name, "Tunel Sitina");
            let pairs = passes(tube, &[csv.into()]);
            assert_eq!(
                pairs.iter().map(|[a, b]| (a.1, b.1)).collect::<Vec<_>>(),
                [(0, 1), (2, 3)]
            );
        }
    }

    #[test]
    fn tunnel_proposals_do_not_cross_files_networks_or_unrelated_gps_records() {
        let tunnel = tunnel_at((-289769.90, -1206255.25));
        assert_eq!(tunnel.name, "Tunel Branisko");
        let proposals = |files: &[String]| passes(tunnel, files);
        let a = "10.9.2026;14:00:00;49.0102702;20.8429934;231;1\n";
        let b = "10.9.2026;14:04:36;48.9963320;20.9058052;231;1\n";
        let other = "10.9.2026;14:02:24;48.976;20.833;231;1\n";
        assert!(proposals(&[a.into(), b.into()]).is_empty());
        assert!(
            proposals(&[format!("{a}{b}").replace("9058052;231;1", "9058052;231;2")]).is_empty()
        );
        assert!(proposals(&[format!("{a}{other}{b}")]).is_empty());
        assert!(proposals(&[format!("{b}{a}")]).is_empty());
        assert!(proposals(&[format!("{a}{b}").replace("14:04:36", "")]).is_empty());
        let between = other.replace(";231;1", ";231;2");
        assert_eq!(proposals(&[format!("{a}{between}{b}")]).len(), 1);
    }

    #[test]
    fn subset_retains_row_identity_across_chunks_files_and_networks() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = vec![];
        for file in 0..2 {
            let path = dir.path().join(format!("{file}.csv"));
            let mut rows = String::from("Lat;Lon;MCC;MNC\n");
            for i in 0..2050 {
                rows.push_str(&format!(
                    "48.14;17.{:05};231;{}\n",
                    i + 10000 * file,
                    1 + i % 3
                ));
            }
            std::fs::write(&path, rows).unwrap();
            files.push(MapInput {
                path: path.to_str().unwrap().into(),
                ..Default::default()
            });
        }
        let inputs = Inputs { files, grid: None };
        let stop = engine::Cancellation::default();
        let mut raw = Raw::read(&inputs, &stop).unwrap();
        assert_eq!(raw.visible.len, 4100);
        let west = raw.files[0].data.points[0];
        let near = Extent {
            min: (west.east, west.north),
            max: (west.east, west.north),
        }
        .pad(0.1);
        let mut hits = vec![];
        raw.visit(near, |i, _| hits.push(i));
        assert_eq!(hits, [0]);
        raw.filter(Some(1), Some((231, 3)));
        assert_eq!(raw.visible.len, 683);
        raw.visit(near, |_, _| panic!("other file"));
        for i in [0, 85, 255, 256, 512, 682] {
            raw.selected = i;
            let (f, point) = raw.current().unwrap();
            assert_eq!(f.name, "1.csv");
            assert_eq!(point.row, 4 + 3 * i);
            assert_eq!(point.network, Some((231, 3)));
        }
        raw.filter(None, Some((231, 6)));
        assert_eq!(raw.visible.len, 0);
        assert!(raw.current().is_none());
        raw.filter(None, None);
        raw.selected = 2050;
        assert_eq!(raw.current().unwrap().1.row, 2);
        let mut layer = MapLayer {
            mcc: "231".into(),
            mnc: "1".into(),
            technology: Some("NR z LTE"),
            ..Default::default()
        };
        let streams = ["5G NSA", "LTE"];
        let lte = raw.for_layer(&layer, &streams).unwrap();
        assert_eq!(lte.current().unwrap().0.name, "1.csv");
        assert_eq!(lte.visible.len, 684);
        lte.visit(lte.visible.extent, |_, p| {
            assert_eq!(p.network, Some((231, 1)))
        });
        layer.technology = Some("5G NSA");
        let nr = raw.for_layer(&layer, &streams).unwrap();
        assert!(
            nr.current().is_none(),
            "the selected raw point belongs to the LTE file"
        );
        assert_eq!(nr.at(0).unwrap().0, 0);
        raw.filter(Some(1), None);
        assert!(raw.for_layer(&layer, &streams).is_none());
        raw.filter(None, Some((231, 2)));
        assert!(raw.for_layer(&layer, &streams).is_none());
        stop.cancel();
        assert!(Raw::read(&inputs, &stop).is_none());
    }
}
