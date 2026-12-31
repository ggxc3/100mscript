use super::*;
use crate::{Cancellation, Encoding, input::visit_rows};
use std::collections::HashMap;

// Optional local differential test. No instrument recordings are in git.
// Compare the *ordered* input, before any filters, interpolation or rollups.
#[test]
#[ignore = "requires a local ROMES recording and matching CSV exports"]
fn compare_romes_exports() -> Result<()> {
    let source = std::env::var("SQC_SOURCE")?;
    for (tech, key) in [
        (Technology::Lte, "SQC_LTE_CSV"),
        (Technology::Sa, "SQC_NR_CSV"),
    ] {
        let path = std::env::var(key)?;
        let mut data = Vec::new();
        let schema = read(&source, tech, false, &|_| Ok(()), |r, _| data.push(r))?;
        let csv = crate::preview(&path)?;
        let mut compared = 0;
        let mut failures = HashMap::<String, usize>::new();
        let mut names = csv.columns;
        if !names.iter().any(|name| name == "extra_col_1") {
            names.push("extra_col_1".into());
        }
        let indices: Vec<_> = schema
            .columns
            .iter()
            .enumerate()
            // The archive stores UTC correctly, some ROMES versions shift the
            // UTC column by a month. The engine consumes local Date + Time.
            .filter(|(_, name)| name.as_str() != "UTC")
            .map(|(i, name)| (i, name, names.iter().position(|v| v == name).unwrap()))
            .collect();
        visit_rows(&path, Encoding::Auto, tech, &Cancellation::default(), |r| {
            let row = &data[compared];
            for &(i, name, j) in &indices {
                if row.get(i).unwrap_or_default() != r.get(j) {
                    *failures.entry(name.clone()).or_default() += 1;
                }
            }
            compared += 1;
        })?;
        eprintln!(
            "{} / {} ordered rows · differing columns {failures:?}",
            compared,
            data.len()
        );
        assert_eq!(compared, data.len());
        assert!(failures.is_empty());
    }
    Ok(())
}
