use super::*;

/// Apply only files supplied with this job. An explicit empty list also
/// clears the old per-technology options in saved frequency configurations.
pub(super) fn paths(c: &Config) -> Vec<String> {
    if let Some(paths) = &c.filter_paths {
        return unique(paths, "");
    }
    if c.task() == Mode::Frequencies {
        let paths = [
            c.frequency_lte_filter_paths.as_deref().unwrap_or_default(),
            c.frequency_5g_filter_paths.as_deref().unwrap_or_default(),
        ]
        .concat();
        return unique(&paths, "");
    }
    vec![]
}

#[test]
fn old_frequency_jobs_use_only_their_explicit_files() {
    let mut job = Config {
        mode: Some(Mode::Frequencies),
        frequency_lte_filter_paths: Some(vec!["mine.txt".into()]),
        frequency_5g_filter_paths: Some(vec!["mine.txt".into(), "another.txt".into()]),
        ..Config::default()
    };
    assert_eq!(paths(&job), ["mine.txt", "another.txt"]);
    job.filter_paths = Some(vec![]);
    assert!(paths(&job).is_empty());
    job.filter_paths = None;
    job.mode = Some(Mode::Coverage);
    assert!(paths(&job).is_empty());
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
        blood::physical_name(self.field.as_bytes()) != 0
    }
}
#[derive(Debug)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
pub struct Rule {
    pub name: String,
    pub groups: Vec<Vec<FilterCondition>>,
    pub set: BTreeMap<String, Vec<f64>>,
}
pub fn inspect_filter(path: &str) -> Result<Rule> {
    let bytes = fs::read(path)?;
    parse_filter(path, &Encoding::Auto.decode(&bytes)?)
}
fn parse_filter(path: &str, text: &str) -> Result<Rule> {
    let mut terms = vec![blood::FilterTerm::default(); 64];
    let mut n = blood::filter_terms(text.as_bytes(), &mut terms);
    if n > terms.len() as i64 {
        terms.resize(n as usize, blood::FilterTerm::default());
        n = blood::filter_terms(text.as_bytes(), &mut terms);
    }
    let label = |term: &blood::FilterTerm| &text[term.first as usize..term.end as usize];
    match n {
        -1 => bail!("Chýbajú podmienky filtra"),
        -2 => bail!("Neplatný filter. Skontroluj názvy polí a číselné hodnoty."),
        -3 => bail!("Nadbytočná zátvorka filtra"),
        -4 => bail!("Neuzavretá zátvorka filtra"),
        -5 => bail!("Neplatná hodnota priradenia"),
        -6 => bail!("Neplatný začiatok rozsahu"),
        -7 => bail!("Neplatný koniec rozsahu"),
        -8 => bail!("Neplatná podmienka poľa {}", label(&terms[0])),
        -10 => bail!("Vo filtri sú podmienky mimo skupín v zátvorkách."),
        i if i <= 0 => bail!("Neplatný filter"),
        _ => {}
    }
    let mut groups: Vec<Vec<FilterCondition>> = Vec::new();
    let mut set = BTreeMap::<String, Vec<f64>>::new();
    for term in &terms[..n as usize] {
        let field = label(term).to_owned();
        if term.group == 0 {
            let list = set.entry(field).or_default();
            if !list.contains(&term.low) {
                list.push(term.low);
            }
        } else {
            if term.group as usize > groups.len() {
                groups.push(Vec::new());
            }
            groups[term.group as usize - 1].push(FilterCondition {
                field,
                lo: term.low,
                hi: term.high,
            });
        }
    }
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
fn mapping(map: Option<&Mapping>) -> Vec<u64> {
    map.map(|m| {
        KEYS.iter()
            .map(|k| {
                let i = m.index(k);
                if i == usize::MAX { u64::MAX } else { i as u64 }
            })
            .collect()
    })
    .unwrap_or_default()
}
fn source_frequencies(t: &Table) -> Vec<usize> {
    t.schemas
        .iter()
        .enumerate()
        .map(|(i, schema)| {
            let labels =
                ColumnNames::from_iter(t.columns.iter().chain(&schema.columns).map(String::as_str));
            blood::source_hz(
                &labels.data,
                &labels.ends,
                t.columns.len() as u64,
                &mapping(t.maps.get(i)),
            ) as usize
        })
        .collect()
}
type SetValues = BTreeMap<usize, Vec<f64>>;
pub(super) struct Rules {
    sets: Vec<SetValues>,
    tests: Vec<blood::Predicate>,
    assignments: Vec<blood::Assignment>,
    source_hz: Vec<usize>,
}
impl Rules {
    pub fn new(t: &Table, rules: &[Rule], source: Option<usize>) -> Result<Self> {
        if rules.is_empty() {
            return Ok(Self {
                sets: vec![],
                tests: vec![],
                assignments: vec![],
                source_hz: vec![],
            });
        }
        let columns = source.map_or(&t.columns, |i| &t.schemas[i].columns);
        let mut labels = ColumnNames::new(columns);
        if source.is_some() {
            for name in &t.columns {
                labels.push(name);
            }
        }
        let config = blood::FilterColumns {
            width: columns.len() as u64,
            global_width: (labels.ends.len() - columns.len()) as u64,
            physical: source.is_some() as u8,
            multiple: (t.schemas.len() > 1) as u8,
        };
        let mapped = mapping(t.maps.get(source.unwrap_or(0)));
        let mut tests = Vec::new();
        let mut assignments = Vec::new();
        for (i, rule) in rules.iter().enumerate() {
            for g in &rule.groups {
                for test in g {
                    tests.push(blood::Predicate {
                        rule: i as u64,
                        count: g.len() as u64,
                        column: labels.push(&test.field),
                        low: test.lo,
                        high: test.hi,
                        kind: 0,
                    });
                }
            }
            for (name, values) in &rule.set {
                let column = labels.push(name);
                assignments.extend(values.iter().map(|&expected| blood::Assignment {
                    rule: i as u64,
                    column,
                    expected,
                }));
            }
        }
        let error = blood::bind_filters(
            &labels.data,
            &labels.ends,
            &config,
            &mapped,
            &mut tests,
            &mut assignments,
        );
        if error != 0 {
            let item = &tests[(error - 1) as usize];
            bail!(
                "Filter {} potrebuje stĺpec {}",
                rules[item.rule as usize].name,
                labels.get(item.column as usize)
            );
        }
        let source_hz = if tests.iter().any(|test| test.kind == 2) {
            source_frequencies(t)
        } else {
            vec![]
        };
        assignments.retain(|a| a.column != u64::MAX);
        let mut sets = vec![SetValues::new(); rules.len()];
        for a in &assignments {
            sets[a.rule as usize]
                .entry(a.column as usize)
                .or_default()
                .push(a.expected);
        }
        Ok(Self {
            sets,
            tests,
            source_hz,
            assignments,
        })
    }

    fn select(&self, r: &Row, f: f64) -> Option<usize> {
        if self.tests.is_empty() {
            return None;
        }
        let hz = self.source_hz.get(r.source).copied().unwrap_or(usize::MAX);
        let id = r
            .data
            .fields(|text, ends, wide| blood::select(text, ends, wide, &self.tests, f, hz as u64));
        (id as usize).checked_sub(1)
    }
    pub fn bandwidth(&self, r: &Row, f: f64, width: f64) -> (bool, bool) {
        let status = r.data.fields(|text, ends, wide| {
            blood::bandwidth(text, ends, wide, &self.tests, &self.assignments, f, width)
        });
        (status != 0, status == 2)
    }
    pub fn assignment(&self, r: &Row, hz: f64) -> Option<&SetValues> {
        self.select(r, hz).map(|i| &self.sets[i])
    }
}
type Changes = Vec<(usize, String)>;
fn combinations(rule: &SetValues, columns: &[String]) -> Result<Vec<Changes>> {
    if rule.is_empty() {
        return Ok(vec![vec![]]);
    }
    let labels = ColumnNames::from_iter(rule.keys().map(|&i| columns[i].as_str()));
    let sizes: Vec<_> = rule.values().map(|v| v.len() as u64).collect();
    let mut indices = [0; 16];
    let count = blood::filter_combinations(&labels.data, &labels.ends, &sizes, &mut indices);
    let mut larger = Vec::new();
    let plan = if count > indices.len() as u64 {
        let count = usize::try_from(count).context("Príliš veľa kombinácií filtra.")?;
        larger
            .try_reserve_exact(count)
            .context("Príliš veľa kombinácií filtra.")?;
        larger.resize(count, 0);
        blood::filter_combinations(&labels.data, &labels.ends, &sizes, &mut larger);
        &larger[..]
    } else {
        &indices[..count as usize]
    };
    let actions: Vec<_> = rule
        .iter()
        .flat_map(|(&i, values)| values.iter().map(move |x| (i, x.to_string())))
        .collect();
    Ok(plan
        .chunks_exact(rule.len())
        .map(|ids| ids.iter().map(|&i| actions[i as usize].clone()).collect())
        .collect())
}
pub(super) fn apply(t: &mut Table, rules: &[Rule], keep: bool, stop: &Cancellation) -> Result<()> {
    if rules.is_empty() {
        return Ok(());
    }
    let names: Vec<_> = rules.iter().flat_map(|rule| rule.set.keys()).collect();
    let labels = ColumnNames::from_iter(
        t.columns
            .iter()
            .chain(names.iter().copied())
            .map(String::as_str),
    );
    let mut append = vec![0; names.len()];
    blood::filter_columns(
        &labels.data,
        &labels.ends,
        t.columns.len() as u64,
        &mapping(t.maps.first()),
        &mut append,
    );
    t.columns.extend(
        names
            .into_iter()
            .zip(append)
            .filter(|(_, add)| *add != 0)
            .map(|(name, _)| name.clone()),
    );
    let rules = Rules::new(t, rules, None)?;
    let combos = rules
        .sets
        .iter()
        .map(|r| combinations(r, &t.columns))
        .collect::<Result<Vec<_>>>()?;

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
#[cfg(test)]
mod parser_tests {
    use super::*;

    #[test]
    fn nested_and_ungrouped_device_rules_preserve_values_and_group_order() {
        let input = "intro<qUery>\u{feff}(\"MCC\" = 231 AND \"MNC\" = 3 AND \"MNC\" = 3); OR ; (; (\"Frequency\" = 801000000 - 811000000 AND \"RSRP\" = -79,5\u{a0}- -104); OR ; (\"SSRef\" = 3); );</QuErY>tail";
        let rule = parse_filter("test.txt", input).unwrap();
        assert_eq!(rule.set["MNC"], vec![3.]);
        assert_eq!(rule.groups.len(), 2);
        assert!(rule.groups[0][0].physical_frequency());
        assert_eq!((rule.groups[0][1].lo, rule.groups[0][1].hi), (-104., -79.5));
        assert!(rule.groups[1][0].physical_frequency());
        let alternatives = (0..100)
            .map(|i| format!(r#"("MNC"={i})"#))
            .collect::<Vec<_>>()
            .join(" OR ");
        let rule = parse_filter("wide.txt", &format!("\"MCC\"=231;{alternatives}")).unwrap();
        assert_eq!(rule.groups.len(), 100);
        assert_eq!(rule.groups[99][0].hi, 99.);
    }

    #[test]
    fn bad_filter_errors_retain_field_and_parenthesis_diagnostics() {
        for (text, expected) in [
            (r#""A"=1; "B"=1-2-3"#, "Neplatná podmienka poľa B"),
            (r#""A"=1; ("B"=2) OR "C"=3"#, "mimo skupín"),
            (r#""A"=1; "B"=2)"#, "Nadbytočná"),
            (r#""A"=1; ("B"=2"#, "Neuzavretá"),
            (r#""A"=1-2; "B"=3"#, "priradenia"),
            (r#""A"=1; ("B"=2 GHz)"#, "Neplatný filter"),
        ] {
            assert!(
                parse_filter("bad.txt", text)
                    .unwrap_err()
                    .to_string()
                    .contains(expected),
                "{text}"
            );
        }
    }

    #[test]
    fn assignment_product_uses_label_order_and_original_value_order() {
        let columns = ["MNC".to_owned(), "MCC".to_owned()];
        let set = BTreeMap::from([(0, vec![6., 3.]), (1, vec![231., 230.])]);
        let result = combinations(&set, &columns).unwrap();
        let pairs = result
            .iter()
            .map(|row| {
                assert_eq!((row[0].0, row[1].0), (1, 0));
                (row[0].1.as_str(), row[1].1.as_str())
            })
            .collect::<Vec<_>>();
        assert_eq!(
            pairs,
            [("231", "6"), ("231", "3"), ("230", "6"), ("230", "3")]
        );
    }
}
