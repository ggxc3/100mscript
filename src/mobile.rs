use super::*;
pub(super) fn nr(s: &str) -> &'static str {
    match blood::flag(s.as_bytes()) {
        2 => "yes",
        1 => "no",
        _ => "",
    }
}
// An index is tied to one synchronous job on one thread. The Rust shell
// lends only the current chunk and releases the Blood object on early
// cancellation, invalid files, and successful completion alike.
struct Timeline {
    state: blood::Local,
    fields: ColumnNames,
    rows: Vec<blood::MobileSample>,
}
impl Timeline {
    fn new() -> Self {
        Self {
            state: blood::Local::new(blood::mobile_open(), blood::mobile_close),
            fields: ColumnNames::default(),
            rows: Vec::new(),
        }
    }
    fn pack(&mut self, rows: &[Row], columns: impl Fn(&Row) -> [usize; 2], flag: Option<usize>) {
        self.rows.clear();
        self.fields.data.clear();
        self.fields.ends.clear();
        for row in rows {
            for i in columns(row) {
                self.fields.push(row.get(i));
            }
            if let Some(i) = flag {
                self.fields.push(row.get(i));
            }
            self.rows.push(blood::MobileSample {
                time: row.time.unwrap_or(i64::MIN),
                source: row.source as u64,
                flag: 0,
            });
        }
    }
    fn anchors(
        &mut self,
        lte: &Table,
        columns: [usize; 3],
        record: bool,
        usable: &mut [u8],
        stop: &Cancellation,
    ) -> Result<()> {
        let [a, b, n] = columns;
        for chunk in lte.rows.chunks(4096) {
            stop.check()?;
            self.pack(chunk, |_| [a, b], Some(n));
            blood::mobile_anchors(
                self.state.handle(),
                &self.fields.data,
                &self.fields.ends,
                &self.rows,
                record.into(),
                usable,
            );
        }
        Ok(())
    }
}

fn mobile_fields(columns: &[String]) -> Option<[usize; 3]> {
    let names = ColumnNames::new(columns);
    let mut ids = [u64::MAX; 3];
    (blood::mobile_fields(&names.data, &names.ends, &mut ids) != 0).then(|| ids.map(|v| v as usize))
}
pub(super) fn sync(
    table: &mut Table,
    c: &Config,
    paths: &[String],
    files: &[String],
    rules: &[Rule],
    progress: &Reporter,
) -> Result<usize> {
    ensure!(!files.is_empty(), "Pridaj meranie NSA LTE v CSV alebo SQC.");
    let mut lte = read_files(
        files,
        c,
        Some(Technology::Lte),
        progress,
        ("Synchronizácia NSA LTE", 45, 48),
    )?;
    for (s, path) in lte.schemas.iter_mut().zip(files) {
        let [_, _, i] = mobile_fields(&s.columns)
            .with_context(|| format!("{path} potrebuje MCC, MNC a 5G NR."))?;
        s.columns[i] = "5G NR".into();
    }
    merge(&mut lte, &Names::new())?;
    timing::stamp(&mut lte, false);
    let columns = mobile_fields(&lte.columns).context("NSA LTE potrebuje MCC, MNC a 5G NR.")?;
    let mut usable = vec![0; files.len()];
    let mut timeline = Timeline::new();
    timeline.anchors(&lte, columns, rules.is_empty(), &mut usable, progress.stop)?;
    for (ok, path) in usable.iter().zip(files) {
        ensure!(
            *ok != 0,
            "{path} nemá použiteľný čas, MCC, MNC a 5G NR v rovnakom riadku."
        )
    }
    filters::apply(&mut lte, rules, c.keep_original_rows, progress.stop)?;
    progress.step("Synchronizácia NSA LTE", 49)?;
    if !rules.is_empty() {
        timeline.anchors(&lte, columns, true, &mut usable, progress.stop)?;
    }
    drop(lte);
    ensure!(
        blood::mobile_ready(timeline.state.handle()) != 0,
        "V NSA LTE sa nenašlo 5G NR = yes."
    );
    let mut matched = vec![0; paths.len()];

    let nr_col = match c.mobile_nr_column_name.trim() {
        "" => "5G NR",
        name => name,
    };
    let idx = table
        .columns
        .iter()
        .position(|s| s == nr_col)
        .unwrap_or_else(|| {
            table.columns.push(nr_col.into());
            table.columns.len() - 1
        });
    let tol = c.mobile_time_tolerance_ms.max(0);
    progress.step("Synchronizácia NSA LTE", 50)?;
    for chunk in table.rows.chunks_mut(4096) {
        progress.stop.check()?;
        timeline.pack(
            chunk,
            |r| {
                let m = &table.maps[r.source];
                [m.mcc, m.mnc]
            },
            None,
        );
        blood::mobile_match(
            timeline.state.handle(),
            &timeline.fields.data,
            &timeline.fields.ends,
            &mut timeline.rows,
            tol,
            &mut matched,
        );
        for (r, probe) in chunk.iter_mut().zip(&timeline.rows) {
            let value = if probe.flag == 2 { "yes" } else { "no" };
            if idx < r.data.len() {
                r.set(&[(idx, value.into())])
            } else {
                while r.data.len() < idx {
                    r.data.push_field("")
                }
                r.data.push_field(value)
            }
        }
    }

    for (ok, p) in matched.iter().zip(paths) {
        ensure!(
            *ok != 0,
            "Pre {p} sa nenašla zhoda s NSA LTE. Skontroluj čas, MCC/MNC a toleranciu ±{tol} ms."
        )
    }
    // The exported flag belongs to this exact column. The original CSV may
    // also contain e.g. "5GNR", which normalizes to the same header token.
    Ok(idx)
}
