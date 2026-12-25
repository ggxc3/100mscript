use super::*;
use std::io::{BufWriter, Write};
type Operator<'a> = (&'a str, &'a str);
#[derive(Default)]
struct Average {
    first: usize,
    first_point: Point,
    rsrp: f64,
    sinr: f64,
    sinr_count: usize,
    nr: bool,
    rows: Vec<usize>,
}
impl Average {
    fn power(&self) -> f64 {
        self.rsrp / self.rows.len() as f64
    }
    fn quality(&self) -> Option<f64> {
        if self.sinr_count == 0 {
            return None;
        }
        Some(self.sinr / self.sinr_count as f64)
    }
    fn good(&self, c: &Config, require_sinr: bool) -> bool {
        self.power() >= c.rsrp_threshold
            && self
                .quality()
                .map_or(!require_sinr, |q| q >= c.sinr_threshold)
    }
    fn passes(&self, c: &Config) -> bool {
        self.good(c, false) && (!c.mobile_mode_enabled || self.nr)
    }
}
struct Stat<'a> {
    zone: Zone,
    op: Operator<'a>,
    pci: &'a str,
    freq: &'a str,
    value: Average,
}

// Use a single borrowed spelling for comparison and grouping. The text
// written to CSV still comes from the group's first actual measurement.
fn radio_id<'a>(spellings: &mut HashMap<u64, &'a str>, raw: &'a str) -> &'a str {
    let text = raw.trim();
    let Some(value) = number(text) else {
        return text;
    };
    let bits = if value == 0. { 0 } else { value.to_bits() };
    spellings.entry(bits).or_insert(text)
}

fn aggregate<'a>(
    ds: &'a Dataset,
    c: &Config,
    nr: usize,
    progress: &Reporter,
) -> Result<Vec<Stat<'a>>> {
    let t = &ds.table;
    let mut groups = HashMap::<_, Average>::new();
    let mut operators = HashMap::new();
    let mut pci_ids = HashMap::new();
    let mut channels = HashMap::new();
    for (i, s) in ds.samples.iter().enumerate() {
        if i.is_multiple_of(4096) {
            progress.step("Vyhodnotenie zón", 80 + 8 * i / ds.samples.len())?;
        }
        let r = &t.rows[s.index];
        let m = t.map(r);
        let [a, b, pci, freq] = [m.mcc, m.mnc, m.pci, m.freq].map(|i| r.get(i));
        if [a, b, pci, freq].iter().any(|s| s.trim().is_empty()) {
            continue;
        }
        // The output, filter engine and NSA synchronization already treat
        // MCC/MNC as numbers. Keep the first spelling as a borrowed key,
        // but do not count 231/01 and 231/1 as two separate operators.
        let op = (a.trim(), b.trim());
        let op = match (number(a), number(b)) {
            (Some(mcc), Some(mnc)) => *operators
                .entry((mcc.to_bits(), mnc.to_bits()))
                .or_insert(op),
            _ => op,
        };
        let pci = radio_id(&mut pci_ids, pci);
        let freq = radio_id(&mut channels, freq);
        let g = groups
            .entry((s.zone, op, pci, freq))
            .or_insert_with(|| Average {
                first: s.index,
                first_point: s.xy,
                ..Default::default()
            });
        g.rows.push(r.original);
        g.rsrp += s.rsrp;
        if let Some(q) = s.sinr {
            g.sinr += q;
            g.sinr_count += 1
        }
        g.nr |= mobile::nr(r.get(nr)) == "yes";
    }
    let mut stats: Vec<_> = groups
        .into_iter()
        .map(|((zone, op, pci, freq), value)| Stat {
            zone,
            op,
            pci,
            freq,
            value,
        })
        .collect();
    stats.sort_unstable_by(|a, b| {
        let (u, v) = (&a.value, &b.value);
        a.zone
            .cmp(&b.zone)
            .then(a.op.cmp(&b.op))
            .then_with(|| v.good(c, true).cmp(&u.good(c, true)))
            .then_with(|| v.power().total_cmp(&u.power()))
            .then_with(|| v.rows.len().cmp(&u.rows.len()))
            .then_with(|| numeric(a.freq, b.freq))
            .then_with(|| numeric(a.pci, b.pci))
    });
    stats.dedup_by_key(|s| (s.zone, s.op));
    stats.sort_by_cached_key(|s| (s.zone.label(c), format!("{}_{}", s.op.0, s.op.1)));
    Ok(stats)
}
fn integer(s: &str) -> String {
    number(s).map_or_else(|| s.trim().into(), |n| n.to_string())
}
fn stats_file(
    file: &mut impl Write,
    c: &Config,
    stats: &[Stat],
    custom: &[&CustomOperator],
    zones: usize,
) -> Result<Vec<OperatorStats>> {
    if stats.is_empty() && custom.is_empty() {
        writeln!(file)?;
        return Ok(vec![]);
    }
    let mut good = format!("RSRP >= {}", c.rsrp_threshold);
    let mut bad = format!("RSRP < {}", c.rsrp_threshold);
    if stats.iter().any(|s| s.value.sinr_count > 0) {
        good += &format!(" a SINR >= {}", c.sinr_threshold);
        bad += &format!(" alebo SINR < {}", c.sinr_threshold);
    }
    if c.mobile_mode_enabled {
        good += " a 5G NR = yes";
        bad += " alebo 5G NR != yes";
    }
    writeln!(file, "MNC;MCC;{good};{bad}")?;
    let mut order = vec![];
    let mut counts = HashMap::new();
    for s in stats {
        let (yes, no) = counts.entry(s.op).or_insert_with(|| {
            order.push(s.op);
            (0usize, 0usize)
        });
        if s.value.passes(c) {
            *yes += 1
        } else {
            *no += 1
        }
    }
    let mut result = Vec::with_capacity(order.len() + custom.len());
    for op in order {
        let (yes, no) = counts[&op];
        let no = if c.include_empty_zones {
            zones.saturating_sub(yes)
        } else {
            no
        };
        result.push(OperatorStats {
            mcc: integer(op.0),
            mnc: integer(op.1),
            good: yes,
            bad: no,
        });
    }
    for op in custom {
        result.push(OperatorStats {
            mcc: integer(&op.mcc),
            mnc: integer(&op.mnc),
            good: 0,
            bad: zones,
        });
    }
    let mut writer = csv::WriterBuilder::new().delimiter(b';').from_writer(file);
    for op in &result {
        writer.write_record([&op.mnc, &op.mcc, &op.good.to_string(), &op.bad.to_string()])?;
    }
    writer.flush()?;
    Ok(result)
}
fn coverage(c: &Config, zones: &[Zone], out: &mut Summary) {
    if zones.is_empty() || c.zone_mode == "segments" {
        return;
    }
    let mut min = zones[0].corner(c);
    let mut max = min;
    for z in zones {
        let Point(x, y) = z.corner(c);
        min.0 = min.0.min(x);
        min.1 = min.1.min(y);
        max.0 = max.0.max(x);
        max.1 = max.1.max(y);
    }
    let size = c.zone_size_m;
    let (w, h) = (max.0 - min.0 + size, max.1 - min.1 + size);
    let total = (w / size) * (h / size);
    out.min_x = Some(min.0);
    out.max_x = Some(max.0);
    out.min_y = Some(min.1);
    out.max_y = Some(max.1);
    out.range_x_m = Some(w);
    out.range_y_m = Some(h);
    out.theoretical_total_zones = Some(total);
    out.coverage_percent = Some(zones.len() as f64 / total * 100.);
}
fn join(fields: &[String]) -> String {
    let mut line = String::new();
    for (i, s) in fields.iter().enumerate() {
        if i > 0 {
            line.push(';')
        }
        if s.contains([';', '"', '\r', '\n']) {
            line.push('"');
            line.push_str(&s.replace('"', "\"\""));
            line.push('"');
        } else {
            line.push_str(s)
        }
    }
    line
}

const ANNOTATIONS: [&str; 2] = ["Riadky_v_zone", "Frekvencie_v_zone"];

// A previous zones export is itself a possible input. Keep its values
// accessible under unique names and reserve the plain names for this run.
fn label_annotations(header: &mut Vec<String>) {
    let derived = ANNOTATIONS.map(token);
    let mut used: HashSet<_> = header.iter().map(|name| token(name)).collect();
    for name in header.iter_mut() {
        if derived.contains(&token(name)) {
            for suffix in 2.. {
                let alias = format!("{name}_{suffix}");
                if used.insert(token(&alias)) {
                    *name = alias;
                    break;
                }
            }
        }
    }
    header.extend(ANNOTATIONS.map(String::from));
}

pub(super) fn save(
    ds: &Dataset,
    c: &Config,
    synchronized_nr: Option<usize>,
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
    mut map: Option<&mut overview::Collector>,
) -> Result<()> {
    let t = &ds.table;
    let m = &t.maps[0];
    let nr = synchronized_nr
        .unwrap_or_else(|| find(&t.columns, &[&c.mobile_nr_column_name, "5G NR", "NR"]));
    let stats = aggregate(ds, c, nr, progress)?;
    let mut sorted: Vec<_> = stats.iter().collect();
    sorted.sort_by(|a, b| {
        numeric(a.op.0, b.op.0)
            .then_with(|| numeric(a.op.1, b.op.1))
            .then_with(|| numeric(a.pci, b.pci))
    });
    let mut header = t.export_columns.clone();
    if nr < t.columns.len() && !header.contains(&t.columns[nr]) {
        header.push(t.columns[nr].clone())
    }
    let indices: Vec<_> = header
        .iter()
        .map(|s| t.columns.iter().position(|v| s == v).unwrap_or(usize::MAX))
        .collect();
    label_annotations(&mut header);
    let encode = |row: &[String]| {
        join(
            &indices
                .iter()
                .map(|&i| row.get(i).cloned().unwrap_or_default())
                .collect::<Vec<_>>(),
        )
    };
    let base = |r: &Row| -> Vec<String> {
        (0..t.columns.len())
            .map(|i| {
                if [m.mcc, m.mnc, m.pci].contains(&i) {
                    integer(r.get(i))
                } else if i == nr {
                    if mobile::nr(r.get(i)) == "yes" {
                        "yes".into()
                    } else {
                        "no".into()
                    }
                } else {
                    r.get(i).trim().to_owned()
                }
            })
            .collect()
    };
    let coordinates = |row: &mut [String], point: Point| {
        let Point(x, y) = projection::inverse(point);
        row[m.lat] = projection::coordinate(y);
        row[m.lon] = projection::coordinate(x);
    };
    progress.step("Export zón", 90)?;
    let mut stream = BufWriter::new(&mut files.0[0]);
    write!(stream, "\n{}", join(&header))?;
    let mut ops = vec![];
    let mut known = HashSet::new();
    let mut zones = vec![];
    let mut seen = HashSet::new();
    let mut measured = HashSet::new();
    for (i, s) in sorted.into_iter().enumerate() {
        if i.is_multiple_of(1024) {
            progress.step("Export zón", 90 + 4 * i / stats.len())?;
        }
        if seen.insert(s.zone) {
            zones.push(s.zone)
        }
        if known.insert(s.op) {
            ops.push(s.op)
        }
        measured.insert((s.zone, s.op));
        let v = &s.value;
        let mut row = base(&t.rows[v.first]);
        row[m.rsrp] = format!("{:.2}", v.power());
        if nr < row.len() {
            row[nr] = if v.nr { "yes".into() } else { "no".into() }
        }
        if let Some(q) = v.quality() {
            row[m.sinr] = format!("{q:.2}")
        }
        let location = if c.zone_mode == "original" {
            for i in [m.lat, m.lon] {
                row[i] = integer(&row[i]);
            }
            v.first_point
        } else {
            let point = ds.points[&s.zone];
            coordinates(&mut row, point);
            point
        };
        if let Some(map) = &mut map {
            let marker = map.record(
                (&row[m.mcc], &row[m.mnc]),
                None,
                s.zone,
                location,
                Reading::Signal {
                    rsrp: v.power(),
                    sinr: v.quality(),
                    good: v.passes(c),
                },
            );
            marker.heading = ds.heading(v.first);
            marker.detail.samples = v.rows.len();
            marker.detail.pci = row[m.pci].trim().parse().ok();
            marker.detail.nr = (nr < row.len()).then_some(v.nr);
        }
        let ids = v
            .rows
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let detail = format!("{} # Meraní: {}", row[m.freq], v.rows.len());
        write!(stream, "\n{};{}", encode(&row), join(&[ids, detail]))?;
    }
    out.unique_zones = zones.len();
    coverage(c, &zones, out);
    out.exported_rows = stats.len();
    let mut custom = vec![];
    if c.include_empty_zones {
        progress.step("Export zón", 94)?;
        let segments = c.zone_mode == "segments";
        if segments {
            zones.extend(ds.points.keys().copied().filter(|z| !seen.contains(z)))
        }
        let pair = |op: Operator<'_>| (integer(op.0), integer(op.1));
        if c.add_custom_operators && !zones.is_empty() {
            let mut used: HashSet<_> = ops.iter().copied().map(pair).collect();
            for op in &c.custom_operators {
                let key = (op.mcc.trim(), op.mnc.trim());
                if !key.0.is_empty() && !key.1.is_empty() && used.insert(pair(key)) {
                    known.insert(key);
                    custom.push(op);
                }
            }
        }
        // Source spellings can differ (01, 1, 1.0). Empty rows inherit metadata
        // from the first measurement of the normalized operator pair.
        let mut templates = HashMap::new();
        for s in &ds.samples {
            let r = &t.rows[s.index];
            let key = pair((r.get(m.mcc), r.get(m.mnc)));
            templates.entry(key).or_insert(r);
        }
        let mut added = false;
        for extra in [false, true] {
            let mut entries = vec![];
            if extra {
                if let Some(s) = ds.samples.first() {
                    for op in &custom {
                        entries.push((
                            (op.mcc.trim(), op.mnc.trim()),
                            Some(op.pci.trim()),
                            &t.rows[s.index],
                        ));
                    }
                }
            } else {
                for &op in &ops {
                    entries.push((op, None, templates[&pair(op)]));
                }
            }
            let comment = match (segments, extra) {
                (true, false) => "Prázdny úsek - automaticky vygenerovaný",
                (true, true) => "Prázdny úsek - vlastný operátor",
                (false, false) => "Prázdna zóna - automaticky vygenerovaná",
                (false, true) => "Prázdna zóna - vlastný operátor",
            };
            for (i, &z) in zones.iter().enumerate() {
                if i.is_multiple_of(1024) {
                    progress.stop.check()?;
                }
                for &(op, pci, r) in &entries {
                    if measured.contains(&(z, op)) {
                        continue;
                    }
                    let mut row = base(r);
                    row[m.mcc] = integer(op.0);
                    row[m.mnc] = integer(op.1);
                    if let Some(pci) = pci {
                        row[m.pci] = integer(pci);
                        added = true
                    }
                    let pt = if segments {
                        ds.points[&z]
                    } else {
                        let Point(x, y) = z.corner(c);
                        Point(x + c.zone_size_m / 2., y + c.zone_size_m / 2.)
                    };
                    coordinates(&mut row, pt);
                    if let Some(map) = &mut map {
                        map.record((&row[m.mcc], &row[m.mnc]), None, z, pt, Reading::Generated);
                    }
                    row[m.rsrp] = "-174".into();
                    if m.sinr < row.len() {
                        row[m.sinr] = "-50".into()
                    }
                    if nr < row.len() {
                        row[nr] = "no".into()
                    }
                    write!(stream, "\n{};; # {comment}", encode(&row))?;
                    out.generated_rows += 1;
                }
            }
        }
        if added {
            writeln!(stream)?;
        }
    }
    stream.flush()?;
    drop(stream);
    progress.step("Export štatistík", 97)?;
    out.operator_stats = stats_file(&mut files.0[1], c, &stats, &custom, zones.len())?;
    out.unique_operators = known.len();
    out.total_zone_rows = stats.len() + custom.len();
    out.exported_rows += out.generated_rows;
    out.exported_zones = if out.exported_rows == 0 {
        0
    } else {
        zones.len()
    };
    Ok(())
}
