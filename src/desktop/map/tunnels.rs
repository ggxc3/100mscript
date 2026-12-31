//! An independent local overlay. Preserve complete tunnel geometries when
//! clipping the display so a tile boundary is never mistaken for a portal.
use super::*;
use std::sync::LazyLock;

pub(super) type Labels = Vec<(Frame, &'static Tunnel)>;

pub(super) struct Tunnel {
    pub name: String,
    path: Vec<blood::MapXY>,
    extent: Extent,
}
fn xy(p: blood::MapXY) -> XY {
    (p.x, p.y)
}

static TUNNELS: LazyLock<Vec<Tunnel>> = LazyLock::new(|| {
    #[derive(serde::Deserialize)]
    struct Data {
        tunnels: Vec<ArchivePath>,
    }
    #[derive(serde::Deserialize)]
    struct ArchivePath {
        name: String,
        path: Vec<XY>,
    }
    let data: Data = serde_json::from_slice(include_bytes!("../../../assets/tunely.json"))
        .expect("validated tunnel layer");
    let mut tunnels: Vec<_> = data
        .tunnels
        .into_iter()
        .filter_map(|t| {
            let path: Vec<_> = t
                .path
                .into_iter()
                .map(|(x, y)| blood::MapXY { x, y })
                .collect();
            let mut area = Extent::default().metric();
            (blood::map_tunnel_bounds(&path, &mut area) != 0).then(|| Tunnel {
                name: t.name,
                path,
                extent: area.into(),
            })
        })
        .collect();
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
        if blood::map_tunnel_hit(&tunnel.path, xy.0, xy.1, &mut distance) != 0 {
            found = Some(tunnel);
        }
    }
    found
}

// Keep road numbers and place names off the highlighted line. Clip first
// so the work at very high magnifications depends on the visible portion.
pub(super) fn reserve(view: View, symbols: &mut basemap::Symbols) {
    for tunnel in visible(view) {
        for pair in tunnel.path.windows(2) {
            if let Some((a, b)) = segment(view.extent(), xy(pair[0]), xy(pair[1])) {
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
    w: &mut Painter,
    ink: Hsla,
) -> Labels {
    let clip = view.extent().pad(7. / view.scale);
    let mut labels: Vec<(Screen, &Tunnel)> = Vec::new();
    for tunnel in visible(view) {
        let mut edge = w.medium().stroke(5., false);
        let mut stroke = w.medium().stroke(2.6, false).dashed(7., 4.);
        let mut last = None;
        let mut best = None;
        let mut distance = f32::INFINITY;
        for pair in tunnel.path.windows(2) {
            let Some((a, b)) = segment(clip, xy(pair[0]), xy(pair[1])) else {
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
        if let Some(path) = edge.build() {
            w.paint_path(path, p.bg.opacity(0.94));
        }
        if let Some(path) = stroke.build() {
            w.paint_path(path, ink);
        }
        for portal in [tunnel.path[0], tunnel.path[tunnel.path.len() - 1]] {
            let at = view.screen(xy(portal));
            if view.frame.contains(&at) {
                w.dot(at, 4.7, p.bg, false);
                w.dot(at, 3.4, ink, false);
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
        let line = w.label(name, 12., true, ink);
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
            w.rect(rect, p.bg.opacity(0.96), 5.);
            w.text(point(x, y), 17., &line);
            break;
        }
    }
    taken
}

// A display aid only. Never infer a missing GPS fix or a time from speed.
// Two original neighbouring fixes have to bracket opposite portals.
impl Tunnel {
    fn same_tunnel(&self, other: &Self) -> bool {
        blood::map_same_tunnel(
            self.name.as_bytes(),
            other.name.as_bytes(),
            &self.path,
            &other.path,
            self.extent.span().min(other.extent.span()),
        ) != 0
    }

    pub fn passes(&self, raw: &Raw) -> Vec<[(i64, usize); 2]> {
        let mut pairs = Vec::new();
        for tube in TUNNELS.iter().filter(|t| self.same_tunnel(t)) {
            tube.collect_passes(raw, &mut pairs);
        }
        let n = blood::map_unique_passes(&mut pairs) as usize;
        pairs[..n]
            .iter()
            .map(|p| [(p.start, p.a as usize), (p.end, p.b as usize)])
            .collect()
    }
    fn collect_passes(&self, raw: &Raw, pairs: &mut Vec<blood::MapPass>) {
        let mut area = self.extent.metric();
        blood::map_tunnel_search(&mut area);
        let mut points = Vec::new();
        raw.visit(area.into(), |i, p| {
            if let Some(time) = p.time
                && let Some((source, _)) = raw.at(i)
            {
                points.push(blood::MapPortal {
                    x: p.east,
                    y: p.north,
                    time,
                    source: source as u64,
                    row: i as u64,
                    network: measurements::network_id(p.network),
                });
            }
        });
        let start = pairs.len();
        pairs.resize(start + points.len(), Default::default());
        let n = blood::map_passes(&points, &self.path, &mut pairs[start..]) as usize;
        pairs.truncate(start + n);
        // The small candidate list only covered the two portals. Check the
        // intervening rows against the entire track in bounded batches.
        let mut nets = [0u64; 256];
        for pair in &mut pairs[start..] {
            let mut rows = (pair.a as usize + 1..pair.b as usize)
                .filter_map(|i| raw.at(i).map(|(_, p)| measurements::network_id(p.network)));
            loop {
                let mut n = 0;
                for network in rows.by_ref().take(nets.len()) {
                    nets[n] = network;
                    n += 1;
                }
                if n == 0 {
                    break;
                }
                pair.interrupted = blood::map_pass_interrupted(&nets[..n], pair.network);
                if pair.interrupted != 0 || n < nets.len() {
                    break;
                }
            }
        }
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
