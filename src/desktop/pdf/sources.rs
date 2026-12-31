use super::*;

impl Plan {
    /// Preserve all alternatives. The planner selects the active input
    /// family and strips the directory component on *both* platforms.
    pub(super) fn source_paths(&mut self, c: &Config) {
        let mut add = |path: &str, kind: u8| {
            let k = self.push(path);
            self.files.push(blood::PdfFile {
                path: k,
                kind,
                sqc: engine::is_sqc(path).into(),
            });
        };
        add(&c.file_path, 0);
        for path in &c.input_file_paths {
            add(path, 1);
        }
        for input in &c.frequency_inputs {
            add(
                &input.file_path,
                if input.technology == "5g" { 3 } else { 2 },
            );
        }
        for path in &c.coverage.lte.input_file_paths {
            add(path, 4);
        }
        for path in &c.mobile_nsa_lte_file_paths {
            add(path, 5);
        }
        add(&c.mobile_nsa_lte_file_path, 6);
        for path in &c.coverage.gsm.input_file_paths {
            add(path, 7);
        }
        add(&c.coverage.grid_file_path, 8);
        add(&c.coverage.template_path, 9);
        for path in c.filter_paths.as_deref().unwrap_or_default() {
            add(path, 10);
        }
    }
}
