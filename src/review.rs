//! Read-only checks for the desktop. Counts refer to actual files, not
//! to the header sample, a filename convention or an assumed frequency plan.
use super::*;
use std::time::SystemTime;

/// A reminder to re-check if a file changed between inspecting and running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputVersion(Vec<(String, u64, SystemTime)>);

impl InputVersion {
    pub fn read(c: &Config) -> Result<Self> {
        let p = plan(c, Target::Preview)?;
        Self::from_plan(&p)
    }

    pub fn with_added_rule(&self, after: &Self, path: &str) -> bool {
        after.0.len() == self.0.len() + 1
            && after.0.starts_with(&self.0)
            && after.0.last().is_some_and(|(p, _, _)| p == path)
    }

    pub fn verify(&self, c: &Config) -> Result<()> {
        self.compare(&Self::read(c)?)
    }

    fn compare(&self, new: &Self) -> Result<()> {
        if self != new {
            let path = self
                .0
                .iter()
                .zip(&new.0)
                .find(|(a, b)| a != b)
                .map_or("Zoznam vstupov", |(a, _)| a.0.as_str());
            bail!("Zmenil sa vstup · {path}. Obnovte súbory a zopakujte kontrolu dát.");
        }
        Ok(())
    }

    fn from_plan(p: &Plan) -> Result<Self> {
        let mut files = vec![];
        for path in p.paths.iter().chain(&p.nsa).chain(&p.filters) {
            let meta = fs::metadata(path).with_context(|| path.clone())?;
            files.push((path.clone(), meta.len(), meta.modified()?));
        }
        Ok(Self(files))
    }
}

/// Values in the source row before the rule is applied. These are kept for
/// a bounded number of examples only. A channel number is never shown as Hz.
#[derive(Debug, Clone)]
pub struct Unassigned {
    pub file: String,
    pub row: usize,
    pub hz: Option<f64>,
    pub mcc: String,
    pub mnc: String,
}

#[derive(Debug, Default)]
pub struct RuleSuggestion {
    pub path: String,
    pub network: (u16, u16),
    pub recovered: usize,
    pub examples: Vec<Unassigned>,
}

#[derive(Debug)]
pub struct InvalidValue {
    pub row: usize,
    pub value: String,
}

#[derive(Debug)]
pub struct RowIssue {
    pub file: String,
    pub reason: &'static str,
    pub column: String,
    pub expected: String,
    pub count: usize,
    pub examples: Vec<InvalidValue>,
}

/// Keep the reason used by existing exports and capture a small, concrete
/// example only during inspection. Large bad files do not create a string
/// for every discarded row.
pub(super) struct Rejection {
    pub reason: &'static str,
    column: usize,
    expected: Expected,
}

enum Expected {
    Text(&'static str),
    Speed(f64),
}

impl Rejection {
    pub fn new(column: usize, reason: &'static str, expected: &'static str) -> Self {
        Self {
            column,
            reason,
            expected: Expected::Text(expected),
        }
    }

    pub fn speed(column: usize, max: f64) -> Self {
        Self {
            column,
            reason: "neplatná alebo privysoká rýchlosť",
            expected: Expected::Speed(max),
        }
    }

    pub fn record(&self, report: &mut Review, columns: &[String], paths: &[String], r: &Row) {
        let i = self.column;
        let issue = report
            .issues
            .entry((r.source, self.reason, i))
            .or_insert_with(|| RowIssue {
                file: paths[r.source].clone(),
                reason: self.reason,
                column: columns.get(i).cloned().unwrap_or_default(),
                expected: match self.expected {
                    Expected::Text(text) => text.into(),
                    Expected::Speed(max) => format!("Rýchlosť musí byť od 0 do {max} km/h."),
                },
                count: 0,
                examples: vec![],
            });
        issue.count += 1;
        if issue.examples.len() < 3 {
            issue.examples.push(InvalidValue {
                row: r.original,
                value: r.get(i).trim().chars().take(32).collect(),
            });
        }
    }
}

#[derive(Debug, Default)]
pub struct Review {
    /// Counts for the primary inputs only. Two assignments from one shared
    /// reading increase 'assignments', but not 'read'.
    pub read: usize,
    pub assignments: usize,
    pub sites: usize,
    pub networks: BTreeMap<(u16, u16), usize>,
    pub unassigned: usize,
    /// Rows without a unique suggested repair, kept separate from each suggestion.
    pub examples: Vec<Unassigned>,
    pub suggestions: Vec<RuleSuggestion>,
    pub source_rows: Vec<usize>,
    pub issues: BTreeMap<(usize, &'static str, usize), RowIssue>,
    pub diagnostics: Diagnostics,
    pub excluded: usize,
    pub corrected_mnc: usize,
    pub blocked: Option<String>,
    pub active_filters: usize,
}

impl Review {
    pub fn needs_confirmation(&self) -> bool {
        self.unassigned > 0
            || self.diagnostics.invalid > 0
            || self.diagnostics.outside_grid > 0
            || !self.diagnostics.warnings.is_empty()
    }
}

/// The limits themselves affect evaluation, not the set of imported
/// measurements. Removing the SINR requirement, in contrast, changes the set.
impl Config {
    pub fn same_review(&self, other: &Self) -> bool {
        let mut check = self.clone();
        check.rsrp_threshold = other.rsrp_threshold;
        check.sinr_threshold = other.sinr_threshold;
        check.coverage.antenna_db = other.coverage.antenna_db;
        check.coverage.building_db = other.coverage.building_db;
        check
            .coverage
            .municipality
            .clone_from(&other.coverage.municipality);
        for (a, b) in [
            (&mut check.coverage.lte, &other.coverage.lte),
            (&mut check.coverage.gsm, &other.coverage.gsm),
        ] {
            a.power_threshold = b.power_threshold;
            a.sinr_threshold = b.sinr_threshold;
        }
        check.same_calculation(other)
    }
}

/// No CSV, workbook or staging file is created by a check. Only rules
/// explicitly supplied as available but inactive can produce a suggestion.
pub fn inspect(
    config: &Config,
    inactive: &[String],
    progress: &ActivityListener,
    stop: &Cancellation,
) -> Result<(Review, InputVersion)> {
    stop.check()?;
    let p = plan(config, Target::Preview)?;
    let before = InputVersion::from_plan(&p)?;
    let progress = Reporter::new(progress, stop);
    let mut review = if p.config.task().is_coverage() {
        coverage::inspect(&p, inactive, &progress)?
    } else {
        let mut report = Review::default();
        let Legacy {
            ds, summary, rules, ..
        } = prepare_legacy(&p, &progress, Some(&mut report))?;
        if p.config.frequency_mode_enabled {
            for i in 0..ds.table.schemas.len() {
                filters::Rules::new(&ds.table, &rules, Some(i))?;
            }
        }
        if ds.samples.is_empty() {
            report.diagnostics.warnings.push(
                "Žiadne merania s polohou a výkonom. Skontrolujte stĺpce, čas a vstupné súbory."
                    .into(),
            );
        }
        Review {
            assignments: ds.samples.len(),
            sites: ds.points.len(),
            corrected_mnc: summary.corrected_mnc,
            excluded: summary.excluded_measurements,
            ..report
        }
    };
    review.active_filters = p.filters.len();
    before.compare(&InputVersion::from_plan(&p)?)?;
    progress.step("Kontrola dokončená", 100)?;
    Ok((review, before))
}
