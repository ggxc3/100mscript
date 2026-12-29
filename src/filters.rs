use super::*;
use regex::Regex;
use std::{cell::LazyCell, sync::Arc};
pub fn discover(dir: &Path) -> Result<Vec<String>> {
    let mut files = vec![];
    for folder in ["filters", "filtre_5G"] {
        let dir = dir.join(folder);
        if !dir.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_file()
                && path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
            {
                files.push(path.to_string_lossy().into_owned())
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Prefer the working directory as in the original app. A portable installation
/// can keep editable filter folders beside the executable or the Mac bundle.
pub fn default_filters() -> Result<Vec<String>> {
    installation_filters(&std::env::current_dir()?, &std::env::current_exe()?)
}

fn installation_filters(cwd: &Path, exe: &Path) -> Result<Vec<String>> {
    let mut roots = vec![cwd.to_owned()];
    if let Some(dir) = exe.parent() {
        roots.push(dir.to_owned());
        if dir.ends_with("Contents/MacOS") {
            if let Some(parent) = dir.ancestors().nth(3) {
                roots.push(parent.to_owned());
            }
            if let Some(contents) = dir.parent() {
                roots.push(contents.join("Resources"));
            }
        } else if cfg!(target_os = "macos") {
            // The standalone CLI is shipped next to the application.
            roots.push(dir.join("100mscript.app/Contents/Resources"));
        }
    }
    roots.dedup();
    for base in roots {
        let files = discover(&base)?;
        if !files.is_empty() {
            return Ok(files);
        }
    }
    Ok(vec![])
}

#[test]
fn portable_filter_sets_do_not_mix_with_local_overrides() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("working");
    let app = root.path().join("100mscript.app").join("Contents");
    let exe = app.join("MacOS").join("100mscript");
    for folder in [
        app.join("Resources").join("filters"),
        root.path().join("filtre_5G"),
        cwd.join("filters"),
    ] {
        fs::create_dir_all(&folder).unwrap();
        let expected = folder.join("filter.TXT");
        fs::write(&expected, "test").unwrap();
        fs::write(folder.join("ignore.csv"), "ignore").unwrap();
        let found = installation_filters(&cwd, &exe).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(Path::new(&found[0]), expected);
    }
}
pub(super) fn paths(c: &Config) -> Result<Vec<String>> {
    if let Some(paths) = &c.filter_paths {
        return Ok(unique(paths, ""));
    }
    if c.frequency_mode_enabled
        && (c.frequency_lte_filter_paths.is_some() || c.frequency_5g_filter_paths.is_some())
    {
        let p = [
            c.frequency_lte_filter_paths.as_deref().unwrap_or_default(),
            c.frequency_5g_filter_paths.as_deref().unwrap_or_default(),
        ]
        .concat();
        return Ok(unique(&p, ""));
    }
    default_filters()
}
/// Parsed TXT condition. Equal endpoints denote equality. Otherwise the
/// lower endpoint is included and the upper endpoint is excluded.
#[derive(Debug)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
pub struct FilterCondition {
    pub field: String,
    pub lo: f64,
    pub hi: f64,
}
impl FilterCondition {
    pub fn physical_frequency(&self) -> bool {
        matches!(
            token(&self.field).as_str(),
            "frequency" | "freq" | "ssref" | "frekvenciahz"
        )
    }
}
#[derive(Debug)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
pub struct Rule {
    pub name: String,
    pub groups: Vec<Vec<FilterCondition>>,
    pub set: BTreeMap<String, Vec<f64>>,
}
static QUERY: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?is)<Query>(.*?)</Query>").unwrap());
static GROUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^()]*)\)").unwrap());
static FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"]+)"\s*=\s*([-\d.,\s]+)"#).unwrap());
static RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(-?\d+(?:[.,]\d+)?)\s*-\s*(-?\d+(?:[.,]\d+)?)$").unwrap());
// A malformed condition must never silently broaden the rule. Device TXT
// exports can have redundant semicolons and nested OR groups around terms.
static SEPARATORS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:[\s();]|AND\b|OR\b)*$").unwrap());

fn validate_syntax(s: &str) -> Result<()> {
    let rest = FIELD.replace_all(s, "");
    ensure!(
        SEPARATORS.is_match(&rest),
        "Neplatný filter. Skontroluj názvy polí a číselné hodnoty."
    );
    let mut depth = 0usize;
    for token in rest.chars() {
        match token {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1).context("Nadbytočná zátvorka filtra")?,
            _ => {}
        }
    }
    ensure!(depth == 0, "Neuzavretá zátvorka filtra");
    Ok(())
}
fn group(s: &str) -> Result<Vec<FilterCondition>> {
    FIELD
        .captures_iter(s)
        .map(|m| {
            let v = m[2].trim();
            let (a, b) = if let Some(r) = RANGE.captures(v) {
                (
                    number(&r[1]).context("Neplatný začiatok rozsahu")?,
                    number(&r[2]).context("Neplatný koniec rozsahu")?,
                )
            } else {
                let x = number(v).with_context(|| format!("Neplatná podmienka poľa {}", &m[1]))?;
                (x, x)
            };
            Ok(FilterCondition {
                field: m[1].into(),
                lo: a.min(b),
                hi: a.max(b),
            })
        })
        .collect()
}
pub fn inspect_filter(path: &str) -> Result<Rule> {
    let text = fs::read(path)?;
    let text = Encoding::Auto.decode(&text)?;
    let s = QUERY
        .captures(&text)
        .and_then(|c| c.get(1))
        .map_or(&*text, |m| m.as_str())
        .trim_start_matches('\u{feff}');
    let (a, b) = s.split_once(';').context("Chýbajú podmienky filtra")?;
    validate_syntax(a)?;
    validate_syntax(b)?;
    let mut set = BTreeMap::<String, Vec<f64>>::new();
    for m in FIELD.captures_iter(a) {
        let v = number(&m[2]).context("Neplatná hodnota priradenia")?;
        let list = set.entry(m[1].into()).or_default();
        if !list.contains(&v) {
            list.push(v)
        }
    }
    let mut groups = vec![];
    for capture in GROUP.captures_iter(b) {
        let g = group(&capture[1])?;
        if !g.is_empty() {
            groups.push(g)
        }
    }
    if groups.is_empty() {
        groups.push(group(b)?);
    }
    ensure!(!set.is_empty() && !groups[0].is_empty(), "Neplatný filter");
    ensure!(
        groups.iter().map(Vec::len).sum::<usize>() == FIELD.find_iter(b).count(),
        "Vo filtri sú podmienky mimo skupín v zátvorkách."
    );
    Ok(Rule {
        name: Path::new(path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        groups,
        set,
    })
}
pub(super) fn load(paths: &[String]) -> Result<Vec<Rule>> {
    let mut rules = paths
        .iter()
        .map(|p| inspect_filter(p).with_context(|| p.clone()))
        .collect::<Result<Vec<_>>>()?;
    rules.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rules)
}
fn resolve(field: &str, columns: &[String], map: Option<&Mapping>, physical: bool) -> usize {
    let k = token(field);
    let logical = match k.as_str() {
        "lat" => "latitude",
        "lon" => "longitude",
        "freq" | "earfcn" | "nrarfcn" => "frequency",
        x => x,
    };
    let direct = find(columns, &[field]);
    if physical && let Some(m) = map {
        if matches!(k.as_str(), "frequency" | "freq" | "ssref" | "frekvenciahz") {
            return m.freq;
        }
        if logical == "frequency" {
            return direct;
        }
        if m.index(logical) != usize::MAX {
            return m.index(logical);
        }
    }
    if direct != usize::MAX {
        return direct;
    }
    if k == "frequency" {
        let ss = find(columns, &["SSRef"]);
        if ss != usize::MAX {
            return ss;
        }
    }
    if let Some(m) = map {
        return m.index(logical);
    }
    suggest(columns)
        .get(logical)
        .map_or(usize::MAX, |s| find(columns, &[s]))
}
enum Operand {
    Column(usize),
    BySource(Arc<[usize]>),
    Probe,
}

// Resolve Hz against the original header before using the merged indices.
// The other technology may contribute a Frequency column containing blanks
// for all 5G records, even though those rows have a perfectly valid SSRef.
fn source_frequencies(t: &Table) -> Vec<usize> {
    t.schemas
        .iter()
        .enumerate()
        .map(|(i, schema)| {
            let source = find(&schema.columns, &["Frequency", "SSRef"]);
            if let Some(name) = schema.columns.get(source) {
                let column = find(&t.columns, &[name]);
                if column != usize::MAX {
                    return column;
                }
            }
            if let Some(m) = t.maps.get(i) {
                return m.freq;
            }
            // The auxiliary NSA input has no user mapping.
            suggest(&schema.columns)
                .get("frequency")
                .map_or(usize::MAX, |s| find(&t.columns, &[s]))
        })
        .collect()
}

struct Condition {
    operand: Operand,
    lo: f64,
    hi: f64,
}
impl Condition {
    fn matches(&self, r: &Row, f: f64) -> bool {
        let value = match &self.operand {
            Operand::Probe => Some(f),
            Operand::Column(i) => number(r.get(*i)),
            Operand::BySource(indices) => number(r.get(indices[r.source])),
        };
        let Some(v) = value else {
            return false;
        };
        if self.lo == self.hi {
            v == self.lo
        } else {
            v >= self.lo && v < self.hi
        }
    }
}
struct Compiled {
    groups: Vec<Vec<Condition>>,
    set: BTreeMap<usize, Vec<f64>>,
}
pub(super) struct Rules(Vec<Compiled>);
impl Rules {
    pub fn new(t: &Table, rules: &[Rule], source: Option<usize>) -> Result<Self> {
        let freq = source.is_some();
        let columns = source.map_or(&t.columns, |i| &t.schemas[i].columns);
        let map = t.maps.get(source.unwrap_or(0));
        let frequencies = LazyCell::new(|| Arc::from(source_frequencies(t)));
        let mut list = vec![];
        for rule in rules {
            let mut groups = vec![];
            for g in &rule.groups {
                let mut conditions = vec![];
                for test in g {
                    let index = resolve(&test.field, columns, map, freq);
                    let physical = freq && test.physical_frequency();
                    ensure!(
                        !freq
                            || index != usize::MAX
                            || KEYS.contains(&token(&test.field).as_str())
                            || find(&t.columns, &[&test.field]) != usize::MAX,
                        "Filter {} potrebuje stĺpec {}",
                        rule.name,
                        test.field
                    );
                    let operand = if physical {
                        Operand::Probe
                    } else if !freq && t.schemas.len() > 1 && token(&test.field) == "frequency" {
                        Operand::BySource(Arc::clone(&frequencies))
                    } else {
                        Operand::Column(index)
                    };
                    conditions.push(Condition {
                        operand,
                        lo: test.lo,
                        hi: test.hi,
                    });
                }
                groups.push(conditions)
            }
            let mut set = BTreeMap::<usize, Vec<f64>>::new();
            for (k, values) in &rule.set {
                let idx = resolve(k, columns, map, freq);
                if idx == usize::MAX || freq && map.is_some_and(|m| idx != m.mcc && idx != m.mnc) {
                    continue;
                }
                let v = set.entry(idx).or_default();
                for x in values {
                    if !v.contains(x) {
                        v.push(*x)
                    }
                }
            }
            list.push(Compiled { groups, set });
        }
        Ok(Self(list))
    }
    fn select(&self, r: &Row, f: f64) -> Option<usize> {
        let mut size = 0;
        let mut best = None;
        for (i, rule) in self.0.iter().enumerate() {
            for g in &rule.groups {
                if g.len() > size && g.iter().all(|c| c.matches(r, f)) {
                    best = Some(i);
                    size = g.len();
                }
            }
        }
        best
    }
    pub fn accepts(&self, r: &Row, f: f64) -> bool {
        let Some(i) = self.select(r, f) else {
            return self.0.is_empty();
        };
        self.0[i]
            .set
            .iter()
            .all(|(&idx, values)| values.iter().all(|&x| Some(x) == number(r.get(idx))))
    }
    /// Coverage uses the same winning rule as the frequency probes. Only
    /// operator fields are assignments in a per-source, physical-Hz plan.
    pub fn assignment(&self, r: &Row, hz: f64) -> Option<&BTreeMap<usize, Vec<f64>>> {
        self.select(r, hz).map(|i| &self.0[i].set)
    }
}
pub(super) fn apply(t: &mut Table, rules: &[Rule], keep: bool, stop: &Cancellation) -> Result<()> {
    if rules.is_empty() {
        return Ok(());
    }
    for rule in rules {
        for field in rule.set.keys() {
            if resolve(field, &t.columns, t.maps.first(), false) == usize::MAX {
                t.columns.push(field.clone())
            }
        }
    }
    let rules = Rules::new(t, rules, None)?;
    let mut combos = vec![];
    for rule in &rules.0 {
        let mut sets = vec![vec![]];
        let mut sorted: Vec<_> = rule.set.iter().collect();
        sorted.sort_by_key(|(i, _)| &t.columns[**i]);
        for (&i, vals) in sorted {
            let mut next = vec![];
            for set in sets {
                for val in vals {
                    let mut updated = set.clone();
                    updated.push((i, val.to_string()));
                    next.push(updated);
                }
            }
            sets = next;
        }
        combos.push(sets);
    }
    let mut out = Vec::with_capacity(t.rows.len());
    for (index, mut row) in t.rows.drain(..).enumerate() {
        if index.is_multiple_of(4096) {
            stop.check()?;
        }
        if let Some(i) = rules.select(&row, 0.) {
            if keep {
                out.push(row.clone())
            }
            if let Some((last, others)) = combos[i].split_last() {
                for set in others {
                    let mut duplicate = row.clone();
                    duplicate.set(set);
                    out.push(duplicate)
                }
                row.set(last);
            }
        }
        out.push(row);
    }
    t.rows = out;
    Ok(())
}
