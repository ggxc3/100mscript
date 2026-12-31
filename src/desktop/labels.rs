use super::engine::blood;

// Enough space for every finite f64 rendered in fixed-point with two
// decimals, its sign and the decimal separator.
fn label(kind: u8, a: u64, b: u64, value: f64) -> String {
    let mut buf = [0; 320];
    let n = blood::pdf_label(kind, a, b, value, &mut buf) as usize;
    std::str::from_utf8(&buf[..n])
        .expect("formatted label")
        .to_owned()
}

pub(super) fn count(n: usize) -> String {
    label(0, n as u64, 0, 0.)
}

#[cfg(not(target_os = "wasi"))]
pub(super) fn network((mcc, mnc): (u16, u16)) -> String {
    label(2, mcc.into(), mnc.into(), 0.)
}

#[cfg(not(target_os = "wasi"))]
pub(super) fn decimal(v: f64) -> String {
    label(1, 0, 0, v)
}

#[cfg(all(test, not(target_os = "wasi")))]
mod tests {
    use super::*;
    #[test]
    fn paired_ui_and_report_labels_use_identical_rounding_and_codes() {
        for v in [
            -0.,
            0.,
            0.125,
            1.375,
            -98.175,
            0.00499,
            f64::MAX,
            f64::NAN,
            f64::INFINITY,
        ] {
            let expected = format!("{v:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
                .replace('-', "−");
            assert_eq!(decimal(v), expected);
        }
        assert_eq!(count(1_234_567), "1\u{a0}234\u{a0}567");
        assert_eq!(network((231, 3)), "4ka");
        assert_eq!(network((999, 3)), "999/3");
    }
}
