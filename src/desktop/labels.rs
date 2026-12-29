pub(super) fn count(n: usize) -> String {
    let v = n.to_string();
    let mut s = String::new();
    for (i, c) in v.chars().enumerate() {
        if i > 0 && (v.len() - i).is_multiple_of(3) {
            s.push('\u{a0}');
        }
        s.push(c);
    }
    s
}
pub(super) fn network((mcc, mnc): (u16, u16)) -> String {
    match (mcc, mnc) {
        (231, 1) => "Orange".into(),
        (231, 2) => "Telekom".into(),
        (231, 3) => "4ka".into(),
        (231, 6) => "O2".into(),
        _ => format!("{mcc}/{mnc}"),
    }
}
pub(super) fn decimal(v: f64) -> String {
    format!("{v:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
        .replace('-', "−")
}
