use super::*;

impl Report {
    fn source_list(&self) -> Vec<String> {
        let mut files = vec![];
        let c = &self.config;
        let mut add = |path: &str, label: &str| {
            if path.is_empty() {
                return;
            }
            let name = path.rsplit(['/', '\\']).next().unwrap_or("");
            files.push(format!("{name} ({label})"));
        };
        if c.task() == Mode::Frequencies {
            for input in &c.frequency_inputs {
                add(
                    &input.file_path,
                    if input.technology == "5g" {
                        "5G NR"
                    } else {
                        "LTE"
                    },
                );
            }
        } else {
            let paths = if c.input_file_paths.is_empty() {
                std::slice::from_ref(&c.file_path)
            } else {
                &c.input_file_paths
            };
            for path in paths {
                let tag = if c.task().is_coverage() {
                    c.coverage.technology.label()
                } else if c.mobile_mode_enabled {
                    "5G NSA"
                } else if engine::is_sqc(path) {
                    match c.sqc_technology {
                        SqcStream::Lte => "LTE",
                        SqcStream::Nr => "5G NR",
                    }
                } else {
                    "Meranie"
                };
                add(path, tag)
            }
        }
        for path in c
            .coverage
            .lte
            .input_file_paths
            .iter()
            .chain(&c.mobile_nsa_lte_file_paths)
        {
            add(path, "Doplnkové LTE")
        }
        if c.mobile_nsa_lte_file_paths.is_empty() {
            add(&c.mobile_nsa_lte_file_path, "Doplnkové LTE")
        }
        for path in &c.coverage.gsm.input_file_paths {
            add(path, "Doplnkové GSM")
        }
        add(&c.coverage.grid_file_path, "mriežka");
        add(&c.coverage.template_path, "šablóna");
        for filter in c.filter_paths.as_deref().unwrap_or_default() {
            add(filter, "filter");
        }
        files
    }

    pub(super) fn sources(&self, book: &mut Book) {
        let files = self.source_list().join("  ·  ");
        if files.is_empty() {
            return;
        }
        // Short lists fit between the signature and the footer even when
        // the results take the full first page. Longer lists flow normally.
        let lines = wrap(&book.fonts, &files, NOTE, SPACE);
        if lines.len() <= 2 {
            for (i, line) in lines.into_iter().enumerate() {
                book.pages[0].text(M, BOTTOM - 3. + i as f32 * 12., line, NOTE);
            }
            return;
        }
        let heading = "POUŽITÉ SÚBORY";
        book.reserve(26. + 13. * lines.len().min(12) as f32, heading);
        book.current().heading("Použité súbory");
        for line in lines {
            book.reserve(13., heading);
            let page = book.current();
            page.text(M, page.y + 9., line, NOTE);
            page.y += 13.;
        }
    }
}
