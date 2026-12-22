//! An independent local overlay. Preserve complete tunnel geometries when
//! clipping the display so a tile boundary is never mistaken for a portal.
use super::*;
use std::sync::LazyLock;

pub(super) type Labels = Vec<(Frame, &'static Tunnel)>;

#[derive(serde::Deserialize)]
pub(super) struct Tunnel {
    pub name: String,
    path: Vec<XY>,
    #[serde(skip)]
    extent: Extent,
}

static TUNNELS: LazyLock<Vec<Tunnel>> = LazyLock::new(|| {
    #[derive(serde::Deserialize)]
    struct Data {
        tunnels: Vec<Tunnel>,
    }
    let Data { mut tunnels } =
        serde_json::from_slice(include_bytes!("../../../assets/tunely.json"))
            .expect("validated tunnel layer");
    for tunnel in &mut tunnels {
        for &xy in &tunnel.path {
            tunnel.extent.add(xy);
        }
    }
    tunnels.sort_by(|a, b| b.extent.span().total_cmp(&a.extent.span()));
    tunnels
});

pub(super) fn visible(view: View) -> impl Iterator<Item = &'static Tunnel> {
    let area = view.extent();
    TUNNELS
        .iter()
        .take_while(move |t| t.extent.span() * view.scale >= 9.)
        .filter(move |t| t.extent.intersects(area))
}

pub(super) fn hit(view: View, pt: Screen) -> Option<&'static Tunnel> {
    let xy = view.world(pt);
    let mut distance = 8. / view.scale;
    let mut found = None;
    for tunnel in visible(view) {
        for pair in tunnel.path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let f = (((xy.0 - a.0) * dx + (xy.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            let d = (xy.0 - a.0 - f * dx).hypot(xy.1 - a.1 - f * dy);
            if d < distance {
                distance = d;
                found = Some(tunnel);
            }
        }
    }
    found
}

// Keep road numbers and place names off the highlighted line. Clip first
// so the work at very high magnifications depends on the visible portion.
pub(super) fn reserve(view: View, symbols: &mut basemap::Symbols) {
    for tunnel in visible(view) {
        for pair in tunnel.path.windows(2) {
            if let Some((a, b)) = segment(view.extent(), pair[0], pair[1]) {
                let (a, b) = (view.screen(a), view.screen(b));
                let steps = (screen_distance(a, b) / 9.).ceil().max(1.) as usize;
                for i in 0..=steps {
                    symbols.mark(a + (b - a) * (i as f32 / steps as f32));
                }
            }
        }
    }
}

pub(super) fn paint(
    view: View,
    symbols: Option<&basemap::Symbols>,
    p: Palette,
    w: &mut Window,
    cx: &mut App,
) -> Labels {
    let ink = Hsla::from(rgb(if p.dark { 0xc3b2ff } else { 0x513690 }));
    let clip = view.extent().pad(7. / view.scale);
    let mut labels: Vec<(Screen, &Tunnel)> = Vec::new();
    for tunnel in visible(view) {
        let mut edge = PathBuilder::stroke(px(5.));
        let mut stroke = PathBuilder::stroke(px(2.6)).dash_array(&[px(7.), px(4.)]);
        let mut last = None;
        let mut best = None;
        let mut distance = f32::INFINITY;
        for pair in tunnel.path.windows(2) {
            let Some((a, b)) = segment(clip, pair[0], pair[1]) else {
                continue;
            };
            let (a, b) = (view.screen(a), view.screen(b));
            for path in [&mut edge, &mut stroke] {
                if last != Some(a) {
                    path.move_to(a);
                }
                path.line_to(b);
            }
            last = Some(b);
            let mid = point((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
            let d = screen_distance(mid, view.frame.center());
            if d < distance {
                best = Some(mid);
                distance = d;
            }
        }
        let Some(at) = best else { continue };
        if let Ok(path) = edge.build() {
            w.paint_path(path, p.bg.opacity(0.94));
        }
        if let Ok(path) = stroke.build() {
            w.paint_path(path, ink);
        }
        for xy in [tunnel.path[0], tunnel.path[tunnel.path.len() - 1]] {
            let at = view.screen(xy);
            if view.frame.contains(&at) {
                dot(w, at, 4.7, p.bg, false);
                dot(w, at, 3.4, ink, false);
            }
        }
        if symbols.is_some()
            && tunnel.extent.span() * view.scale >= 48.
            && !labels.iter().any(|(_, other)| tunnel.same_tunnel(other))
        {
            labels.push((at, tunnel));
        }
    }
    let mut taken = Labels::new();
    let Some(symbols) = symbols else { return taken };
    for (at, tunnel) in labels {
        let name = &tunnel.name;
        let mut style = w.text_style();
        style.font_weight = FontWeight::SEMIBOLD;
        style.color = ink;
        let line = w.text_system().shape_line(
            name.clone().into(),
            px(12.),
            &[style.to_run(name.len())],
            None,
        );
        let left = at.x - line.width * 0.5;
        for (x, offset) in [
            (left, -32.),
            (left, 15.),
            (left, -56.),
            (left, 39.),
            (at.x + px(31.), -9.),
            (at.x - line.width - px(31.), -9.),
            (left, -78.),
            (left, 61.),
        ] {
            let y = at.y + px(offset);
            let rect = Bounds::new(
                point(x - px(6.), y - px(1.)),
                size(line.width + px(12.), px(19.)),
            );
            if rect.left() < view.frame.left() + px(6.)
                || rect.right() > view.frame.right() - px(6.)
                || rect.top() < view.frame.top() + px(34.)
                || rect.bottom() > view.frame.bottom() - px(32.)
                || symbols.intersects(rect.dilate(px(9.)))
                || taken.iter().any(|(b, _)| b.intersects(&rect))
            {
                continue;
            }
            taken.push((rect.dilate(px(4.)), tunnel));
            w.paint_quad(fill(rect, p.bg.opacity(0.96)).corner_radii(px(5.)));
            let _ = line.paint(point(x, y), px(17.), gpui_kit::TextAlign::Left, None, w, cx);
            break;
        }
    }
    taken
}

// A display aid only. Never infer a missing GPS fix or a time from speed.
// Two original neighbouring fixes have to bracket opposite portals.
impl Tunnel {
    // Search radius for a suggestion, not a coverage/filter threshold.
    const NEAR: f64 = 250.;

    fn same_tunnel(&self, other: &Self) -> bool {
        if self.name != other.name {
            return false;
        }
        // Parallel bores often run in opposite directions and their mouths
        // are offset. Match both ends, never the common name alone.
        let tolerance = Self::NEAR.min(self.extent.span().min(other.extent.span()) / 2.);
        let near = |a: XY, b: XY| (a.0 - b.0).hypot(a.1 - b.1) <= tolerance;
        let (a, b) = (self.path[0], self.path[self.path.len() - 1]);
        let (c, d) = (other.path[0], other.path[other.path.len() - 1]);
        (near(a, c) && near(b, d)) || (near(a, d) && near(b, c))
    }

    pub fn passes(&self, raw: &Raw) -> Vec<[(i64, usize); 2]> {
        let mut passes = vec![];
        for tube in TUNNELS.iter().filter(|t| self.same_tunnel(t)) {
            tube.collect_passes(raw, &mut passes);
        }
        passes.sort_unstable();
        passes.dedup_by_key(|[a, b]| (a.0, b.0));
        passes
    }

    fn collect_passes(&self, raw: &Raw, passes: &mut Vec<[(i64, usize); 2]>) {
        let mut previous = HashMap::new();
        let last = self.path.len() - 1;
        let portals = [
            (self.path[0], self.path[1]),
            (self.path[last], self.path[last - 1]),
        ];
        raw.visit(self.extent.pad(Self::NEAR), |i, p| {
            let Some(ms) = p.time else { return };
            let Some(side) = portals.iter().position(|&(door, inside)| {
                let (dx, dy) = (p.east - door.0, p.north - door.1);
                let axis = (inside.0 - door.0, inside.1 - door.1);
                // Allow a metre for coordinate rounding right at the portal.
                dx.hypot(dy) <= Self::NEAR && dx * axis.0 + dy * axis.1 <= axis.0.hypot(axis.1)
            }) else {
                return;
            };
            let Some((source, _)) = raw.at(i) else { return };
            let Some((other, t, j)) = previous.insert((source, p.network), (side, ms, i)) else {
                return;
            };
            if side == other || ms <= t {
                return;
            }
            // Even a GPS record outside the portal search must break a pair.
            // Other networks can be interleaved in the same CSV.
            if (j + 1..i).any(|k| raw.at(k).is_some_and(|(_, fix)| fix.network == p.network)) {
                return;
            }
            passes.push([(t, j), (ms, i)]);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_archive_has_valid_portals_and_keeps_unrelated_names_separate() {
        assert!(TUNNELS.len() > 200);
        for tube in TUNNELS.iter() {
            assert!(!tube.name.trim().is_empty());
            assert!(tube.extent.intersects(Extent::SK));
            assert!(tube.path.len() >= 2 && tube.path.first() != tube.path.last());
            assert!(tube.path.windows(2).all(|p| p[0] != p[1]));
            assert!(tube.same_tunnel(tube));
        }
        let anonymous: Vec<_> = TUNNELS
            .iter()
            .filter(|t| t.name == "Cestný tunel")
            .collect();
        let first = anonymous[0];
        assert!(anonymous.iter().any(|other| !first.same_tunnel(other)));
    }
}
