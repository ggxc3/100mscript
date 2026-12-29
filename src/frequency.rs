use super::*;
use std::io::Write;
const RESERVED: [&str; 5] = [
    "Frekvencia_Hz",
    "technologia",
    "Zdrojovy_subor",
    "__100mscript_source_csv_index",
    "original_excel_row",
];
pub(super) fn prepare(
    t: &mut Table,
    c: &Config,
    out: &mut Summary,
    stop: &Cancellation,
) -> Result<()> {
    let mut plmn = vec![];
    for (schema, f) in t.schemas.iter().zip(&c.frequency_inputs) {
        let mut cols = vec![];
        for name in &schema.columns {
            let k = token(name);
            ensure!(
                !name.starts_with("__frequency_") && !RESERVED.iter().any(|a| token(a) == k),
                "Rezervovaný názov stĺpca {name}"
            );
            if (f.plmn_column.is_empty() && (k.contains("plmn") || name.starts_with("extra_col_")))
                || name == &f.plmn_column
            {
                cols.push(find(&schema.columns, &[name]))
            }
        }
        ensure!(
            f.plmn_column.is_empty() || !cols.is_empty(),
            "V {} chýba stĺpec PLMN",
            f.file_path
        );
        plmn.push(cols);
    }
    let mut valid = vec![false; t.schemas.len()];
    for (i, r) in t.rows.iter_mut().enumerate() {
        if i.is_multiple_of(4096) {
            stop.check()?;
        }
        let m = &t.maps[r.source];
        let f = &c.frequency_inputs[r.source];
        let mut mnc = None;
        for &i in &plmn[r.source] {
            let raw = r.get(i).trim();
            if raw.is_empty() || f.plmn_column.is_empty() && !raw.contains('/') {
                continue;
            }
            let (a, b) = raw.split_once('/').unwrap_or_default();
            let (a, b) = (a.trim(), b.trim());
            ensure!(
                a.len() == 3
                    && (1..=3).contains(&b.len())
                    && a.bytes().chain(b.bytes()).all(|v| v.is_ascii_digit()),
                "Neplatná hodnota PLMN {raw} v {} na riadku {}",
                f.file_path,
                r.original
            );
            let val = b.parse::<u16>()? as f64;
            ensure!(
                mnc.is_none_or(|x| x == val),
                "Rôzne PLMN na riadku {}. Vyber konkrétny stĺpec.",
                r.original
            );
            mnc = Some(val);
        }
        if mnc.is_some() && mnc != number(r.get(m.mnc)) {
            out.corrected_mnc += 1;
        }
        let mut changes = vec![];
        for idx in [m.mcc, m.mnc, m.pci] {
            let raw = r.get(idx);
            let v = if idx == m.mnc && mnc.is_some() {
                mnc
            } else {
                number(raw)
            };
            if raw.is_empty() && v.is_none() {
                continue;
            }
            if raw.as_bytes().first() != Some(&b'0')
                && raw.bytes().all(|b| b.is_ascii_digit())
                && (idx != m.mnc || mnc.is_none())
            {
                continue;
            }
            let value = v.map(|x| x.to_string()).unwrap_or_default();
            if value != raw {
                changes.push((idx, value));
            }
        }
        if !changes.is_empty() {
            r.set(&changes)
        }
        valid[r.source] |= number(r.get(m.freq)).is_some_and(|x| x > 0.);
        for (i, max) in [(m.lat, 90.), (m.lon, 180.)] {
            ensure!(
                r.get(i).is_empty() || number(r.get(i)).is_some_and(|v| v.abs() <= max),
                "Neplatná súradnica v {} na riadku {}",
                f.file_path,
                r.original
            );
        }
    }
    for (ok, f) in valid.iter().zip(&c.frequency_inputs) {
        ensure!(*ok, "{} neobsahuje platnú frekvenciu v Hz", f.file_path)
    }
    Ok(())
}
#[derive(Hash, PartialEq, Eq)]
struct Key<'a> {
    zone: Zone,
    mcc: &'a str,
    mnc: &'a str,
    tech: usize,
    hz: u64,
}
struct Group<'a> {
    best: &'a Sample,
    count: usize,
    pcis: HashSet<&'a str>,
}
pub(super) fn save(
    ds: &Dataset,
    c: &Config,
    rules: &[Rule],
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
    mut map: Option<&mut overview::Collector>,
) -> Result<()> {
    let t = &ds.table;
    // The browser's in/<id>/ prefix distinguishes separate File handles
    // inside one worker. Only the original user-facing name belongs in CSV.
    let sources: Vec<_> = c
        .frequency_inputs
        .iter()
        .map(|input| {
            let path = input.file_path.as_str();
            if cfg!(target_os = "wasi") && path.starts_with("in/") {
                path.rsplit('/').next().unwrap_or(path)
            } else {
                path
            }
        })
        .collect();
    let compiled = t
        .maps
        .iter()
        .enumerate()
        .map(|(i, _)| filters::Rules::new(t, rules, Some(i)))
        .collect::<Result<Vec<_>>>()?;
    let mut groups = HashMap::new();
    for (i, s) in ds.samples.iter().enumerate() {
        if i.is_multiple_of(4096) {
            progress.step("Vyhodnotenie zón", 80 + 8 * i / ds.samples.len())?;
        }
        let r = &t.rows[s.index];
        let m = t.map(r);
        let Some(freq) = number(r.get(m.freq)).filter(|&v| v > 0.) else {
            continue;
        };
        let (mcc, mnc, pci) = (r.get(m.mcc), r.get(m.mnc), r.get(m.pci));
        if mcc.is_empty() || mnc.is_empty() || pci.is_empty() {
            continue;
        }
        let tech = usize::from(c.frequency_inputs[r.source].technology == "lte");
        let g = groups
            .entry(Key {
                zone: s.zone,
                mcc,
                mnc,
                tech,
                hz: freq.to_bits(),
            })
            .or_insert_with(|| Group {
                best: s,
                count: 0,
                pcis: HashSet::new(),
            });
        g.count += 1;
        g.pcis.insert(pci);
        if s.rsrp > g.best.rsrp {
            g.best = s
        }
    }
    let mut ordered: Vec<_> = groups.into_iter().collect();
    ordered.sort_by(|(a, _), (b, _)| {
        a.zone
            .cmp(&b.zone)
            .then_with(|| numeric(a.mcc, b.mcc))
            .then_with(|| numeric(a.mnc, b.mnc))
            .then(a.tech.cmp(&b.tech))
            .then(a.hz.cmp(&b.hz))
    });
    out.total_zone_rows = ordered.len();
    let mut zones = HashMap::new();
    let mut ops = HashSet::new();
    let zone = if c.zone_mode == "segments" {
        "Usek"
    } else {
        "Zona"
    };
    for (tech, name) in ["5g", "lte"].iter().enumerate() {
        progress.step("Export CSV", 90 + tech * 5)?;
        let mut stats = FrequencyStats {
            technology: (*name).to_owned(),
            ..Default::default()
        };
        let mut header = vec![];
        let mut seen = HashSet::new();
        for (f, s) in c.frequency_inputs.iter().zip(&t.schemas) {
            if f.technology != *name {
                continue;
            }
            for col in &s.columns {
                if seen.insert(token(col)) {
                    header.push(col.clone());
                }
            }
        }
        let indices: Vec<Vec<_>> = t
            .schemas
            .iter()
            .map(|schema| {
                header
                    .iter()
                    .map(|col| find(&schema.columns, &[col]))
                    .collect()
            })
            .collect();
        for extra in [
            "Frekvencia_Hz",
            zone,
            &format!("{zone}_latitude"),
            &format!("{zone}_longitude"),
            "Zdrojovy_subor",
            "original_excel_row",
            "Pocet_merani",
            "Operator_sedi",
            "Operator_sedi_BW",
            "Ostatne_PCI",
        ] {
            ensure!(
                seen.insert(token(extra)),
                "Rezervovaný výstupný stĺpec {extra}"
            );
            header.push(extra.to_owned());
        }
        let file = &mut files.0[tech];
        file.write_all(b"\n")?;
        let mut writer = csv::WriterBuilder::new().delimiter(b';').from_writer(file);
        writer.write_record(header)?;
        for (k, g) in ordered.iter().filter(|(k, _)| k.tech == tech) {
            if stats.rows.is_multiple_of(1024) {
                progress.stop.check()?;
            }
            let r = &t.rows[g.best.index];
            let m = t.map(r);
            let &mut Point(x, y) = zones
                .entry(k.zone)
                .or_insert_with(|| projection::inverse(ds.points[&k.zone]));
            ops.insert((k.mcc, k.mnc));
            let f = f64::from_bits(k.hz);
            let bw = if tech == 0 {
                c.frequency_5g_bv_mhz
            } else {
                c.frequency_lte_bv_mhz
            } * 1e6;
            let check = |v| compiled[r.source].accepts(r, v);
            let center = check(f);
            let wide = center && (bw == 0. || check(f - bw) && check(f + bw));
            stats.rows += 1;
            stats.matching += usize::from(center);
            stats.matching_bw += usize::from(wide);
            if let Some(map) = &mut map {
                map.channel(
                    (k.mcc, k.mnc),
                    name,
                    k.zone,
                    ds.points[&k.zone],
                    ds.heading(g.best.index),
                    Channel {
                        hz: f,
                        power: g.best.rsrp,
                        samples: g.count,
                        matching: center,
                        matching_bw: wide,
                    },
                );
            }
            let mut other: Vec<_> = g
                .pcis
                .iter()
                .copied()
                .filter(|&p| p != r.get(m.pci))
                .collect();
            other.sort_by(|a, b| numeric(a, b));
            let yes = |ok| {
                if ok {
                    "yes".to_owned()
                } else {
                    "no".to_owned()
                }
            };
            let extra = [
                f.to_string(),
                k.zone.label(c),
                projection::coordinate(y),
                projection::coordinate(x),
                sources[r.source].to_owned(),
                r.original.to_string(),
                g.count.to_string(),
                yes(center),
                yes(wide),
                other.join(", "),
            ];
            writer.write_record(
                indices[r.source]
                    .iter()
                    .map(|&i| r.get(i))
                    .chain(extra.iter().map(String::as_str)),
            )?;
        }
        writer.flush()?;
        out.frequency_stats.push(stats);
    }
    out.unique_zones = zones.len();
    out.exported_zones = zones.len();
    out.exported_rows = ordered.len();
    out.unique_operators = ops.len();
    Ok(())
}
