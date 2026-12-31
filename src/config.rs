use super::*;
use serde::{Deserialize, Serialize};
pub type Names = HashMap<String, String>;

/// Selection is applied only to the exported copy, in original column order.
/// None keeps all columns. Some([]) is a validation error, never a blank file.
#[derive(Debug, Default, PartialEq, Eq, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputColumns {
    pub zones: Option<Vec<String>>,
    pub stats: Option<Vec<String>>,
    pub frequencies_5g: Option<Vec<String>>,
    pub frequencies_lte: Option<Vec<String>>,
}

impl OutputColumns {
    pub fn for_task(&self, task: Mode) -> [&Option<Vec<String>>; 2] {
        if task == Mode::Frequencies {
            [&self.frequencies_5g, &self.frequencies_lte]
        } else {
            [&self.zones, &self.stats]
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageExport {
    #[default]
    Operators,
    #[serde(alias = "best_operator")]
    AnyNetwork,
    Both,
}

impl CoverageExport {
    pub(crate) fn includes(self, combined: bool) -> bool {
        self == Self::Both || combined == (self == Self::AnyNetwork)
    }
}

// Treat null as an empty collection in saved configurations. Filter lists
// keep null so older jobs can supply explicit paths per technology.
fn nullable<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(PartialEq, Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct CustomOperator {
    pub mcc: String,
    pub mnc: String,
    pub pci: String,
}
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct TimeWindow {
    pub start: String,
    pub end: String,
}
#[derive(PartialEq, Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct FrequencyInput {
    pub file_path: String,
    pub technology: String,
    pub frequency_column: String,
    pub plmn_column: String,
}
/// An omitted mode preserves the two historical JSON workflows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Zones,
    Frequencies,
    Coverage,
    Area,
    Points,
}
impl Mode {
    pub fn is_coverage(self) -> bool {
        matches!(self, Self::Coverage | Self::Area | Self::Points)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Technology {
    Gsm,
    #[default]
    Lte,
    #[serde(rename = "5g_sa")]
    Sa,
    #[serde(rename = "5g_nsa")]
    Nsa,
}
impl Technology {
    #[doc(hidden)]
    pub fn wire(self) -> u8 {
        match self {
            Self::Gsm => 0,
            Self::Lte => 1,
            Self::Sa => 2,
            Self::Nsa => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Gsm => "GSM",
            Self::Lte => "LTE",
            Self::Sa => "5G SA",
            Self::Nsa => "5G NSA",
        }
    }
}

/// Additional raw measurements for an NSA anchor or a combined report.
#[derive(PartialEq, Debug, Default, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Companion {
    pub input_file_paths: Vec<String>,
    pub column_mapping_names: Names,
    pub power_threshold: Option<f64>,
    pub sinr_threshold: Option<f64>,
    pub use_sinr: Option<bool>,
}

#[derive(PartialEq, Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverageOptions {
    pub technology: Technology,
    pub use_sinr: bool,
    pub antenna_db: f64,
    pub building_db: f64,
    pub grid_file_path: String,
    pub municipality_code: String,
    pub radius_m: f64,
    pub point_prefer_passing: bool,
    pub check_both_gsm_powers: bool,
    pub max_speed_kmh: Option<f64>,
    /// Ordered fragments of one drive, including gaps between consecutive files.
    pub contiguous_files: bool,
    pub start_segment: Option<u64>,
    pub end_segment: Option<u64>,
    pub lte: Companion,
    pub gsm: Companion,
    pub municipality: String,
    pub template_path: String,
    pub workbook_path: String,
    pub db: bool,
}
impl Default for CoverageOptions {
    fn default() -> Self {
        Self {
            technology: Technology::Lte,
            use_sinr: true,
            antenna_db: 0.,
            building_db: 0.,
            grid_file_path: String::new(),
            municipality_code: String::new(),
            radius_m: 1.5,
            point_prefer_passing: false,
            check_both_gsm_powers: true,
            max_speed_kmh: None,
            contiguous_files: false,
            start_segment: None,
            end_segment: None,
            lte: Companion::default(),
            gsm: Companion::default(),
            municipality: String::new(),
            template_path: String::new(),
            workbook_path: String::new(),
            db: false,
        }
    }
}
#[derive(PartialEq, Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    pub coverage: CoverageOptions,
    /// Stream to use in zones. Protocols and frequencies specify their own technology.
    pub sqc_technology: crate::SqcStream,
    #[serde(deserialize_with = "nullable")]
    pub encoding_overrides: HashMap<String, Encoding>,
    #[serde(deserialize_with = "nullable")]
    pub frequency_column_mappings: HashMap<String, Names>,
    pub frequency_5g_output_path: String,
    pub frequency_lte_output_path: String,
    pub frequency_mode_enabled: bool,
    #[serde(deserialize_with = "nullable")]
    pub frequency_inputs: Vec<FrequencyInput>,
    pub frequency_lte_bv_mhz: f64,
    pub frequency_5g_bv_mhz: f64,
    pub frequency_lte_filter_paths: Option<Vec<String>>,
    pub frequency_5g_filter_paths: Option<Vec<String>>,
    pub file_path: String,
    #[serde(deserialize_with = "nullable")]
    pub input_file_paths: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub column_mapping: HashMap<String, usize>,
    #[serde(deserialize_with = "nullable")]
    pub column_mapping_names: Names,
    pub keep_original_rows: bool,
    #[serde(deserialize_with = "nullable")]
    pub excluded_original_rows: Vec<usize>,
    #[serde(deserialize_with = "nullable")]
    pub time_windows: Vec<TimeWindow>,
    pub zone_mode: String,
    pub zone_size_m: f64,
    pub rsrp_threshold: f64,
    pub sinr_threshold: f64,
    pub include_empty_zones: bool,
    pub add_custom_operators: bool,
    #[serde(deserialize_with = "nullable")]
    pub custom_operators: Vec<CustomOperator>,
    pub filter_paths: Option<Vec<String>>,
    pub output_suffix: String,
    pub output_columns: OutputColumns,
    pub coverage_export: CoverageExport,
    pub output_zones_file_path: String,
    pub output_stats_file_path: String,
    pub mobile_mode_enabled: bool,
    pub mobile_nsa_lte_file_path: String,
    #[serde(deserialize_with = "nullable")]
    pub mobile_nsa_lte_file_paths: Vec<String>,
    pub mobile_time_tolerance_ms: i64,
    pub mobile_require_nr_yes: bool,
    pub mobile_nr_column_name: String,
    pub progress_enabled: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: None,
            output_columns: OutputColumns::default(),
            coverage_export: CoverageExport::default(),
            coverage: CoverageOptions::default(),
            sqc_technology: Default::default(),
            encoding_overrides: Default::default(),
            frequency_column_mappings: Default::default(),
            frequency_5g_output_path: Default::default(),
            frequency_lte_output_path: Default::default(),
            frequency_mode_enabled: Default::default(),
            frequency_inputs: Default::default(),
            frequency_lte_bv_mhz: Default::default(),
            frequency_5g_bv_mhz: Default::default(),
            frequency_lte_filter_paths: Default::default(),
            frequency_5g_filter_paths: Default::default(),
            file_path: Default::default(),
            input_file_paths: Default::default(),
            column_mapping: Default::default(),
            column_mapping_names: Default::default(),
            keep_original_rows: Default::default(),
            excluded_original_rows: Default::default(),
            time_windows: Default::default(),
            zone_mode: "segments".into(),
            zone_size_m: 100.,
            rsrp_threshold: -110.,
            sinr_threshold: -5.,
            include_empty_zones: Default::default(),
            add_custom_operators: Default::default(),
            custom_operators: Default::default(),
            filter_paths: Default::default(),
            output_suffix: Default::default(),
            output_zones_file_path: Default::default(),
            output_stats_file_path: Default::default(),
            mobile_mode_enabled: Default::default(),
            mobile_nsa_lte_file_path: Default::default(),
            mobile_nsa_lte_file_paths: Default::default(),
            mobile_time_tolerance_ms: 1000,
            mobile_require_nr_yes: Default::default(),
            mobile_nr_column_name: "5G NR".into(),
            progress_enabled: true,
        }
    }
}
impl Config {
    pub(crate) fn track_index(&self, source: usize) -> usize {
        if self.mode == Some(Mode::Coverage) && self.coverage.contiguous_files {
            0
        } else {
            source
        }
    }

    pub fn task(&self) -> Mode {
        self.mode.unwrap_or(if self.frequency_mode_enabled {
            Mode::Frequencies
        } else {
            Mode::Zones
        })
    }

    /// Primary scanner used for a row in the expanded input list. The two
    /// scanners of a frequency job can have exactly the same file name.
    pub fn main_technology(&self, source: usize) -> Technology {
        match self.task() {
            Mode::Frequencies => match self.frequency_inputs.get(source) {
                Some(input) if input.technology == "5g" => Technology::Sa,
                _ => Technology::Lte,
            },
            Mode::Zones if self.mobile_mode_enabled => Technology::Nsa,
            Mode::Zones => self.sqc_technology.technology(),
            _ => self.coverage.technology,
        }
    }
}

/// First-sheet preview, collected only for rows actually written. The
/// desktop can display this even after the input drive is disconnected.
#[derive(Debug, Clone)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
pub enum WorkbookRow {
    Area {
        row: u32,
        stats: CoverageStats,
    },
    Station {
        row: u32,
        station: usize,
        network: (u16, u16),
        measured: bool,
        power: f64,
        quality: Option<f64>,
        mhz: f64,
        nr: Option<bool>,
    },
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct CoverageStats {
    pub mcc: u16,
    pub mnc: u16,
    #[serde(flatten)]
    pub totals: CoverageTotals,
}

impl std::ops::Deref for CoverageStats {
    type Target = CoverageTotals;
    fn deref(&self) -> &Self::Target {
        &self.totals
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct MunicipalCoverage {
    pub code: String,
    #[serde(flatten)]
    pub totals: CoverageTotals,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct CoverageTotals {
    pub technology: String,
    pub zones: usize,
    pub missing: usize,
    pub outside: usize,
    pub inside: usize,
    pub residents: u64,
    pub residents_outside: u64,
    pub residents_inside: u64,
    pub outside_percent: f64,
    pub inside_percent: f64,
    pub residents_outside_percent: Option<f64>,
    pub residents_inside_percent: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Diagnostics {
    pub read: usize,
    pub invalid: usize,
    /// Each rejected input row contributes its first error once, before
    /// network sharing or grouping. Spatial exclusions are counted separately.
    #[serde(default)]
    pub invalid_by_reason: BTreeMap<String, usize>,
    pub outside_grid: usize,
    pub outside_municipality: usize,
    pub outside_radius: usize,
    pub missing_anchor: usize,
    #[serde(default)]
    pub empty_segments: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longest_empty_range: Option<[u64; 2]>,
    /// Global segment number at the start of each independent route
    /// before cuts. Never count the distance between unrelated recordings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub route_starts: Vec<u64>,
    pub examples: Vec<String>,
    pub warnings: Vec<String>,
}
impl Diagnostics {
    /// One-based route number and zero-based local segment on that route.
    pub fn route_segment(&self, id: u64) -> Option<(usize, u64)> {
        let route = self.route_starts.partition_point(|&start| start <= id);
        Some((route, id - self.route_starts[route.checked_sub(1)?]))
    }
}
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct OperatorStats {
    pub mcc: String,
    pub mnc: String,
    pub good: usize,
    pub bad: usize,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct FrequencyStats {
    pub technology: String,
    pub rows: usize,
    pub matching: usize,
    pub matching_bw: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct Summary {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub coverage_stats: Vec<CoverageStats>,
    /// One union per technology. No fictitious MCC/MNC and no cross-technology pairing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overall_coverage: Vec<CoverageTotals>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub municipal_coverage: Vec<MunicipalCoverage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Diagnostics>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub workbook_file: String,
    #[serde(skip)]
    pub workbook_rows: Vec<WorkbookRow>,
    /// Actual power and quality headings mapped by the coverage export.
    /// A desktop column preset can reuse them without reopening the inputs.
    #[serde(skip)]
    pub signal_columns: Vec<String>,
    #[serde(skip)]
    pub segment_times: BTreeMap<i64, BTreeMap<usize, (i64, i64)>>,
    pub frequency_5g_file: String,
    pub frequency_lte_file: String,
    pub corrected_mnc: usize,
    pub zones_file: String,
    pub stats_file: String,
    pub include_empty_zones: bool,
    pub unique_zones: usize,
    pub unique_operators: usize,
    /// Historical number of statistical groups, retained for JSON consumers.
    pub total_zone_rows: usize,
    /// Actual data rows (excluding headers). Frequency mode combines both files.
    pub exported_rows: usize,
    pub generated_rows: usize,
    pub exported_zones: usize,
    /// Generated together with the CSV so the UI never needs to reopen an export.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operator_stats: Vec<OperatorStats>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frequency_stats: Vec<FrequencyStats>,
    pub excluded_measurements: usize,
    pub excluded_zones: usize,
    pub min_x: Option<f64>,
    pub max_x: Option<f64>,
    pub min_y: Option<f64>,
    pub max_y: Option<f64>,
    pub range_x_m: Option<f64>,
    pub range_y_m: Option<f64>,
    pub theoretical_total_zones: Option<f64>,
    pub coverage_percent: Option<f64>,
}

impl TimeWindow {
    pub fn validate(&self) -> Result<()> {
        crate::timing::windows(std::slice::from_ref(self)).map(|_| ())
    }
}

impl Config {
    /// Compare only the calculation, independently of the chosen export paths.
    pub fn same_calculation(&self, other: &Self) -> bool {
        let mut candidate = self.clone();
        candidate
            .output_zones_file_path
            .clone_from(&other.output_zones_file_path);
        candidate
            .output_stats_file_path
            .clone_from(&other.output_stats_file_path);
        candidate
            .frequency_5g_output_path
            .clone_from(&other.frequency_5g_output_path);
        candidate
            .frequency_lte_output_path
            .clone_from(&other.frequency_lte_output_path);
        candidate
            .coverage
            .workbook_path
            .clone_from(&other.coverage.workbook_path);
        candidate.output_suffix.clone_from(&other.output_suffix);
        candidate.output_columns.clone_from(&other.output_columns);
        candidate.coverage_export = other.coverage_export;
        &candidate == other
    }
}
