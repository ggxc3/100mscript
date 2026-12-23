use super::*;
use crate::{Cancellation, Encoding, input::visit_rows};

#[test]
fn channel_rasters_match_downlink_bands_and_reject_bad_steps() {
    for (hz, channel) in [
        (768_000_000, 9310),
        (791_000_000, 6150),
        (937_600_000, 3576),
        (1_855_000_000, 1700),
        (2_115_000_000, 50),
        (2_660_000_000, 3150),
        (3_470_200_000, 42292),
        (3_600_000_000, 43590),
    ] {
        assert_eq!(lte::earfcn(hz).unwrap(), channel);
        assert!(lte::earfcn(hz + 1).is_err());
    }
    for (hz, channel) in [
        (763_450_000, 152690),
        (2_125_445_000, 425089),
        (3_000_000_000, 600000),
        (3_610_560_000, 640704),
    ] {
        assert_eq!(nr::arfcn(hz).unwrap(), channel);
        assert!(nr::arfcn(hz + 1).is_err());
    }
    assert!(lte::earfcn(1_000_000_000).is_err());
    assert!(nr::arfcn(7_500_000_000).is_err());
}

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
