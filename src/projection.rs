//! EPSG:5514, Krovak east/north after the inverse of S-JTSK to WGS 84 (4).
use crate::blood;
use std::sync::LazyLock;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point(pub f64, pub f64);
impl Point {
    pub fn distance(self, b: Self) -> f64 {
        (self.0 - b.0).hypot(self.1 - b.1)
    }
    pub fn lerp(self, b: Self, t: f64) -> Self {
        Self(self.0 + (b.0 - self.0) * t, self.1 + (b.1 - self.1) * t)
    }
    pub fn cell(self, size: f64) -> (i64, i64) {
        (
            (self.0 / size).floor() as i64,
            (self.1 / size).floor() as i64,
        )
    }
}

pub(crate) static PROJ: LazyLock<blood::Krovak> = LazyLock::new(|| {
    let mut params = blood::Krovak::default();
    blood::projection(&mut params);
    params
});

fn transform(Point(x, y): Point, inverse: bool) -> Point {
    let mut p = Point::default();
    blood::sjtsk(&PROJ, x, y, inverse.into(), &mut p.0, &mut p.1);
    p
}

pub fn forward(point: Point) -> Point {
    transform(point, false)
}
pub fn inverse(point: Point) -> Point {
    transform(point, true)
}

/// CSV coordinates use six decimals. A GPS sample exactly halfway between
/// two printed values can land on either side after a metre-space round
/// trip. Snap only the round-off at a decimal midpoint (5e-13 degrees,
/// below 0.06 micrometres), without changing the actual geometry.
pub(super) fn coordinate(degrees: f64) -> String {
    let rounded = blood::coordinate(degrees);
    format!("{rounded:.6}")
}

#[test]
fn coordinate_rounding_is_stable_at_decimal_midpoints() {
    for (point, lon, lat) in [
        (Point(17.8960808, 48.4461575), "17.896081", "48.446158"),
        (Point(17.1635305, 48.4374225), "17.163530", "48.437422"),
        (Point(18.3861101, 48.3229535), "18.386110", "48.322954"),
    ] {
        let Point(x, y) = inverse(forward(point));
        assert_eq!(coordinate(x), lon);
        assert_eq!(coordinate(y), lat);
    }
    assert_eq!(coordinate(48.4374225001), "48.437423");
    assert_eq!(coordinate(48.4374234999), "48.437423");
}

#[test]
fn round_trip() {
    for p in [Point(17.1077, 48.1486), Point(21.26, 48.72)] {
        assert!(inverse(forward(p)).distance(p) < 1e-9);
    }
}

#[test]
fn matches_reference_coordinates_across_slovakia() {
    // Independent control points catch shared offsets or swapped axes
    // that a forward/inverse round trip alone would miss.
    for (gps, expected) in [
        (
            Point(17.1077, 48.1486),
            Point(-573686.6572317, -1280322.0973846),
        ),
        (
            Point(21.26, 48.72),
            Point(-262642.8544930, -1239634.9490885),
        ),
        (Point(19.2, 49.2), Point(-410003.8812500, -1177302.8112857)),
        (
            Point(22.45, 48.95),
            Point(-174360.6232632, -1217471.9571311),
        ),
        (Point(18.3, 47.75), Point(-489131.2091713, -1332739.4322009)),
    ] {
        assert!(forward(gps).distance(expected) < 0.00001);
        assert!(inverse(expected).distance(gps) < 1e-9);
    }
}
