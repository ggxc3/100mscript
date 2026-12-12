//! EPSG:5514, Krovak east/north after the inverse of S-JTSK to WGS 84 (4).
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4 as Q, PI};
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
struct Ellipsoid {
    a: f64,
    b: f64,
    e2: f64,
}
impl Ellipsoid {
    const fn new(a: f64, rf: f64) -> Self {
        let f = 1. / rf;
        Self {
            a,
            b: a * (1. - f),
            e2: 2. * f - f * f,
        }
    }
    fn radius(&self, lat: f64) -> f64 {
        self.a / (1. - self.e2 * lat.sin().powi(2)).sqrt()
    }
}
const WGS: Ellipsoid = Ellipsoid::new(6378137., 298.257223563);
const BES: Ellipsoid = Ellipsoid::new(6377397.155, 299.1528128);

fn bessel(lon: f64, lat: f64) -> Point {
    let n = WGS.radius(lat);
    let x = n * lat.cos() * lon.cos() - 485.;
    let y = n * lat.cos() * lon.sin() - 169.5;
    let z = n * (1. - WGS.e2) * lat.sin() - 483.8;
    const SEC: f64 = PI / (180. * 3600.);
    let (a, b, c) = (7.786 * SEC, 4.398 * SEC, 4.103 * SEC);
    let det = 1. + a * a + b * b + c * c;
    let u = ((1. + a * a) * x + (a * b + c) * y + (a * c - b) * z) / det;
    let v = ((a * b - c) * x + (1. + b * b) * y + (a + b * c) * z) / det;
    let w = ((b + a * c) * x + (b * c - a) * y + (1. + c * c) * z) / det;
    let p = u.hypot(v);
    let theta = (w * BES.a).atan2(p * BES.b);
    let ep = (BES.a * BES.a - BES.b * BES.b) / (BES.b * BES.b);
    let mut phi =
        (w + ep * BES.b * theta.sin().powi(3)).atan2(p - BES.e2 * BES.a * theta.cos().powi(3));
    for _ in 0..3 {
        let r = BES.radius(phi);
        let next = w.atan2(p * (1. - BES.e2 * (r / (p / phi.cos()))));
        if (next - phi).abs() < 1e-14 {
            phi = next;
            break;
        }
        phi = next;
    }
    Point(v.atan2(u), phi)
}
struct Krovak {
    alpha: f64,
    e: f64,
    k: f64,
    n: f64,
    r: f64,
    ad: f64,
}
fn asin(x: f64) -> f64 {
    x.clamp(-1., 1.).asin()
}
fn tan_half(x: f64) -> f64 {
    (x / 2. + Q).tan()
}
const LON: f64 = 24.8333333333333 * PI / 180.;
static PROJ: LazyLock<Krovak> = LazyLock::new(|| {
    let lat = 49.5 * PI / 180.;
    let s = 78.5 * PI / 180.;
    let e = BES.e2.sqrt();
    let alpha = (1. + BES.e2 * lat.cos().powi(4) / (1. - BES.e2)).sqrt();
    let v = e * lat.sin();
    let k = tan_half(asin(lat.sin() / alpha)) / tan_half(lat).powf(alpha)
        * ((1. + v) / (1. - v)).powf(alpha * e / 2.);
    let n = s.sin();
    let r = 0.9999 * (BES.a * (1. - BES.e2).sqrt() / (1. - BES.e2 * lat.sin().powi(2))) / s.tan()
        * tan_half(s).powf(n);
    Krovak {
        alpha,
        e,
        k,
        n,
        r,
        ad: FRAC_PI_2 - 1.04216856380474,
    }
});
pub fn forward(Point(lon, lat): Point) -> Point {
    let p = &*PROJ;
    let Point(lon, lat) = bessel(lon * PI / 180., lat * PI / 180.);
    let v = p.e * lat.sin();
    let g = ((1. + v) / (1. - v)).powf(p.alpha * p.e / 2.);
    let u = 2. * ((p.k * tan_half(lat).powf(p.alpha) / g).atan() - Q);
    let dv = (LON - lon) * p.alpha;
    let s = asin(p.ad.cos() * u.sin() + p.ad.sin() * u.cos() * dv.cos());
    let eps = p.n * asin(u.cos() * dv.sin() / s.cos());
    let r = p.r / tan_half(s).powf(p.n);
    Point(-r * eps.sin(), -r * eps.cos())
}
pub fn inverse(Point(x, y): Point) -> Point {
    let p = &*PROJ;
    let d = (-x).atan2(-y) / p.n;
    let s = 2. * ((p.r / x.hypot(y)).powf(1. / p.n).atan() - Q);
    let u = asin(p.ad.cos() * s.sin() - p.ad.sin() * s.cos() * d.cos());
    let mut lon = (LON - asin(s.cos() * d.sin() / u.cos()) / p.alpha).to_degrees();
    let mut lat = u;
    for _ in 0..15 {
        let v = p.e * lat.sin();
        lat = 2.
            * (((tan_half(u) / p.k) * ((1. + v) / (1. - v)).powf(p.alpha * p.e / 2.))
                .powf(1. / p.alpha)
                .atan()
                - Q);
    }
    lat = lat.to_degrees();
    // Refine from the Bessel estimate against the complete forward transformation.
    let h = 1e-6;
    for _ in 0..8 {
        let Point(a, b) = forward(Point(lon, lat));
        let (dx, dy) = (x - a, y - b);
        if dx.hypot(dy) < h {
            break;
        }
        let Point(c, d) = forward(Point(lon + h, lat));
        let Point(e, f) = forward(Point(lon, lat + h));
        let det = (c - a) * (f - b) - (e - a) * (d - b);
        if det.abs() < 1e-24 {
            break;
        }
        lon += h * (dx * (f - b) - dy * (e - a)) / det;
        lat += h * (dy * (c - a) - dx * (d - b)) / det;
    }
    Point(lon, lat)
}

/// CSV coordinates use six decimals. A GPS sample exactly halfway between
/// two printed values can land on either side after a metre-space round
/// trip. Snap only the round-off at a decimal midpoint (5e-13 degrees,
/// below 0.06 micrometres), without changing the actual geometry.
pub(super) fn coordinate(degrees: f64) -> String {
    let units = degrees * 1_000_000.;
    let half = units.floor() + 0.5;
    let rounded = if (units - half).abs() <= 5e-7 {
        half.round_ties_even() / 1_000_000.
    } else {
        degrees
    };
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
