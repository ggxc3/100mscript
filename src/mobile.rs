use super::*;
pub(super) fn nr(s: &str) -> &'static str {
    match s.trim().to_lowercase().as_str() {
        "yes" | "true" | "1" | "y" | "t" | "a" | "ano" | "áno" => "yes",
        "no" | "false" | "0" | "n" | "f" => "no",
        _ => "",
    }
}
fn key(s: &str) -> String {
    number(s).map_or_else(|| s.trim().replace(',', "."), |n| n.to_string())
}
#[derive(Default)]
pub(super) struct Lookup {
    yes: Vec<i64>,
    no: Vec<i64>,
}
impl Lookup {
    pub(super) fn add(&mut self, ms: i64, yes: bool) {
        if yes { &mut self.yes } else { &mut self.no }.push(ms)
    }
    pub(super) fn sort(&mut self) {
        self.yes.sort_unstable();
        self.no.sort_unstable();
    }
    pub(super) fn check(&self, t: i64, w: i64) -> Option<bool> {
        let hit = |v: &[i64]| {
            v.get(v.partition_point(|&x| x < t.saturating_sub(w)))
                .is_some_and(|&x| x <= t.saturating_add(w))
        };
        if hit(&self.yes) {
            Some(true)
        } else if hit(&self.no) {
            Some(false)
        } else {
            None
        }
    }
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
        let i = find(&s.columns, &["5G NR", "NR"]);
        ensure!(
            i != usize::MAX
                && find(&s.columns, &["MCC"]) != usize::MAX
                && find(&s.columns, &["MNC"]) != usize::MAX,
            "{path} potrebuje MCC, MNC a 5G NR."
        );
        s.columns[i] = "5G NR".into();
    }
    merge(&mut lte, &Names::new())?;
    timing::stamp(&mut lte, false);
    let [a, b, n] = ["MCC", "MNC", "5G NR"].map(|s| find(&lte.columns, &[s]));
    let mut usable = vec![false; files.len()];
    for r in &lte.rows {
        if r.time.is_some()
            && !r.get(a).trim().is_empty()
            && !r.get(b).trim().is_empty()
            && !nr(r.get(n)).is_empty()
        {
            usable[r.source] = true;
        }
    }
    for (ok, path) in usable.iter().zip(files) {
        ensure!(
            *ok,
            "{path} nemá použiteľný čas, MCC, MNC a 5G NR v rovnakom riadku."
        )
    }
    filters::apply(&mut lte, rules, c.keep_original_rows, progress.stop)?;
    progress.step("Synchronizácia NSA LTE", 49)?;
    let mut lookups = HashMap::<_, Lookup>::new();
    let mut global = Lookup::default();
    for r in lte.rows {
        let Some(t) = r.time else { continue };
        let op = (key(r.get(a)), key(r.get(b)));
        let flag = nr(r.get(n));
        if op.0.is_empty() || op.1.is_empty() || flag.is_empty() {
            continue;
        }
        global.add(t, flag == "yes");
        lookups.entry(op).or_default().add(t, flag == "yes");
    }
    ensure!(!global.yes.is_empty(), "V NSA LTE sa nenašlo 5G NR = yes.");
    global.sort();
    for v in lookups.values_mut() {
        v.sort()
    }
    let mut matched = vec![false; paths.len()];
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
    for (i, r) in table.rows.iter_mut().enumerate() {
        if i.is_multiple_of(4096) {
            progress.stop.check()?;
        }
        let m = &table.maps[r.source];
        let op = (key(r.get(m.mcc)), key(r.get(m.mnc)));
        let lookup = if op.0.is_empty() || op.1.is_empty() {
            Some(&global)
        } else {
            lookups.get(&op)
        };
        let flag = lookup.and_then(|l| l.check(r.time?, tol));
        matched[r.source] |= flag.is_some();
        let value = if flag == Some(true) { "yes" } else { "no" };
        if idx < r.data.len() {
            r.set(&[(idx, value.into())])
        } else {
            while r.data.len() < idx {
                r.data.push_field("")
            }
            r.data.push_field(value)
        }
    }
    for (ok, p) in matched.iter().zip(paths) {
        ensure!(
            *ok,
            "Pre {p} sa nenašla zhoda s NSA LTE. Skontroluj čas, MCC/MNC a toleranciu ±{tol} ms."
        )
    }
    // The exported flag belongs to this exact column. The original CSV may
    // also contain e.g. "5GNR", which normalizes to the same header token.
    Ok(idx)
}
