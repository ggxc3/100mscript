use super::*;
use serde::{Deserialize, Serialize};
pub type Names = HashMap<String, String>;

// Treat null as an empty collection in saved configurations. Filter lists
// keep the distinction between null (discover) and [] (disable).
fn nullable<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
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
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct FrequencyInput {
    pub file_path: String,
    pub technology: String,
    pub frequency_column: String,
    pub plmn_column: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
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
