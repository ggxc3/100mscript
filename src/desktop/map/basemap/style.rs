//! Paint the reference layer below the survey. Text is laid out separately
//! so the selected measurement always has room, even on a dense city block.
use super::*;
use gpui_kit::{FillOptions, FillRule, LineCap, LineJoin, PathStyle, StrokeOptions};

struct Label {
    rank: u8,
    at: Screen,
    name: Box<str>,
    kind: Kind,
}

pub(super) struct Drawing {
    pub view: View,
    pub dark: bool,
    shapes: Vec<(gpui_kit::Path, Hsla)>,
    labels: Vec<Label>,
}

fn color(dark: bool, day: u32, night: u32) -> Hsla {
    rgb(if dark { night } else { day }).into()
}

fn stroke(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

impl Drawing {
    pub fn build<'a>(view: View, features: impl Iterator<Item = &'a Feature>, p: Palette) -> Self {
        let scale = view.scale as f32;
        let clip = view.extent().pad(12. / view.scale);
        let mut layers: [Vec<&Feature>; KINDS.len()] = std::array::from_fn(|_| Vec::new());
        let mut d = Self {
            view,
            dark: p.dark,
            shapes: Vec::new(),
            labels: Vec::new(),
        };
        for f in features {
            if !clip.intersects(f.extent) {
                continue;
            }
            let point = match f.kind {
                City => Some((0, 0.)),
                Town => Some((1, 0.003)),
                Village => Some((2, 0.021)),
                Suburb => Some((3, 0.06)),
                District => Some((4, 0.17)),
                Landmark => Some((7, 0.38)),
                Transit => Some((10, 0.85)),
                _ => None,
            };
            if let Some((rank, threshold)) = point {
                if scale >= threshold && !f.name.is_empty() {
                    d.labels.push(Label {
                        rank,
                        at: view.screen(f.path[0]),
                        name: f.name.clone(),
                        kind: f.kind,
                    });
                }
            } else {
                layers[f.kind as usize].push(f);
            }
        }
        let ink = |day, night| color(p.dark, day, night);
        for (kind, fill) in [
            (Field, ink(0xf2edd8, 0x29302a)),
            (Urban, ink(0xedece7, 0x273238)),
            (Industry, ink(0xe4e1e9, 0x343342)),
            (Meadow, ink(0xdfeccf, 0x2a4034)),
            (Wood, ink(0xbcdcbf, 0x214335)),
            (Park, ink(0xc9e7bc, 0x2f5138)),
            (Sport, ink(0xafdbbe, 0x396451)),
            (Lake, ink(0xa6d7ef, 0x1d4665)),
            (Building, ink(0xdad1c4, 0x45535e)),
        ] {
            let layer = &layers[kind as usize];
            if layer.is_empty() {
                continue;
            }
            // Exterior rings and holes have opposite winding. Overlapping
            // land cover of the same kind must not punch transparent holes.
            let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
                fill_rule: FillRule::NonZero,
            }));
            let mut outline = (kind == Building && scale >= 0.65).then(|| stroke(0.85));
            for f in layer {
                if f.extent.span() * view.scale < 1.0 {
                    continue;
                }
                if polygon(&mut path, &f.path, view)
                    && let Some(o) = &mut outline
                {
                    polygon(o, &f.path, view);
                }
            }
            d.add(path, fill);
            if let Some(outline) = outline {
                d.add(outline, ink(0xbfb5aa, 0x607079));
            }
        }
        // Widths approximate the physical size of streets at residential
        // zoom while keeping the main network legible at country scale.
        let street = (scale * 4.8).clamp(1.05, 14.);
        let route = (scale * 7.5).clamp(1.35, 18.);
        let road_edge = ink(0xc6c8c0, 0x1c252c);
        let road_face = ink(0xfffffe, 0x586673);
        let water = ink(0x8bc9e9, 0x396b90);
        for (kind, width, face, case) in [
            (Stream, (scale * 1.6).clamp(1., 4.), water, None),
            (River, (scale * 8.).clamp(1.4, 11.), water, None),
            (Border, 1.8, ink(0x96899d, 0x968ba1), None),
            (
                Track,
                (scale * 2.).clamp(0.8, 3.),
                ink(0xc2b599, 0x827459),
                None,
            ),
            (
                Footway,
                (scale * 1.35).clamp(1., 3.),
                ink(0xc6aa8a, 0x8d7964),
                None,
            ),
            (
                Service,
                (scale * 3.).clamp(1.2, 8.),
                road_face,
                Some(road_edge),
            ),
            (Street, street, road_face, Some(road_edge)),
            (Local, street + 0.6, road_face, Some(road_edge)),
            (
                Rail,
                (scale * 1.4).clamp(1.4, 4.),
                ink(0x938e9a, 0xa39cb3),
                None,
            ),
            (
                Road,
                route,
                ink(0xfff9df, 0x706c5d),
                Some(ink(0xe2cd9e, 0x4e4b45)),
            ),
            (
                Main,
                route + 0.55,
                ink(0xffe6aa, 0x977446),
                Some(ink(0xdbb379, 0x624725)),
            ),
            (
                Motorway,
                route + 1.25,
                ink(0xffc28e, 0xab644a),
                Some(ink(0xe59463, 0x703b29)),
            ),
        ] {
            let layer = &layers[kind as usize];
            if layer.is_empty() {
                continue;
            }
            let mut surface = stroke(width);
            let mut edge = case.map(|c| (stroke(width + if scale < 0.08 { 0.8 } else { 1.8 }), c));
            if scale > 0.42 && matches!(kind, Footway | Track) {
                surface = surface.dash_array(&[px(4.), px(3.5)]);
            }
            if kind == Rail && scale >= 0.15 {
                edge = Some((stroke(width + 1.2), face));
                surface = stroke((width - 0.8).max(0.8)).dash_array(&[px(6.), px(5.)]);
            }
            for f in layer {
                let show_name = !f.name.is_empty()
                    && (scale >= 0.27
                        || (matches!(kind, Road | Main | Motorway | River) && scale >= 0.016));
                let mut best = None;
                let mut distance = f32::INFINITY;
                let mut last = None;
                for pair in f.path.windows(2) {
                    let Some((a, b)) = segment(clip, pair[0], pair[1]) else {
                        continue;
                    };
                    let start = view.screen(a);
                    let end = view.screen(b);
                    if last != Some(start) {
                        surface.move_to(start);
                        if let Some((path, _)) = &mut edge {
                            path.move_to(start)
                        }
                    }
                    surface.line_to(end);
                    if let Some((path, _)) = &mut edge {
                        path.line_to(end)
                    }
                    last = Some(end);
                    if show_name {
                        let mid = point((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
                        let dist = screen_distance(mid, view.frame.center());
                        if dist < distance {
                            best = Some(mid);
                            distance = dist;
                        }
                    }
                }
                if let Some(at) = best {
                    let rank = match kind {
                        Main | Motorway | River => 5,
                        Road | Local => 6,
                        Street => 8,
                        _ => 9,
                    };
                    d.labels.push(Label {
                        rank,
                        at,
                        name: f.name.clone(),
                        kind,
                    });
                }
            }
            if let Some((path, c)) = edge {
                d.add(path, c);
                d.add(
                    surface,
                    if kind == Rail {
                        ink(0xfffefa, 0x433e51)
                    } else {
                        face
                    },
                );
            } else {
                d.add(surface, face);
            }
        }
        let center = view.frame.center();
        d.labels.sort_by(|a, b| {
            a.rank.cmp(&b.rank).then_with(|| {
                screen_distance(a.at, center).total_cmp(&screen_distance(b.at, center))
            })
        });
        d
    }

    fn add(&mut self, builder: PathBuilder, ink: Hsla) {
        if let Ok(path) = builder.build() {
            self.shapes.push((path, ink));
        }
    }

    pub fn paint(&self, symbols: Option<&Symbols>, p: Palette, w: &mut Window, cx: &mut App) {
        let frame = self.view.frame;
        w.paint_quad(fill(frame, color(p.dark, 0xf6f5ee, 0x202c2e)));
        for (path, ink) in &self.shapes {
            w.paint_path(path.clone(), *ink);
        }
        let Some(symbols) = symbols else { return };
        // Reserve the compass. Distribute local landmarks among street
        // names instead of filling the entire viewport with POIs.
        let mut taken = vec![Bounds::new(
            point(frame.right() - px(50.), frame.top()),
            size(px(50.), px(38.)),
        )];
        let budget = ((f32::from(frame.size.width) * f32::from(frame.size.height) / 15000.)
            as usize)
            .clamp(8, 70);
        let mut landmarks = 0;
        let mut seen = HashSet::new();
        for Label {
            rank,
            at,
            name,
            kind,
        } in &self.labels
        {
            if seen.len() >= budget {
                break;
            }
            if name.is_empty() || seen.contains(name) || !frame.contains(at) {
                continue;
            }
            let place = *rank < 5;
            let poi = matches!(kind, Landmark | Transit);
            if poi
                && (landmarks >= budget / 4
                    || (self.view.scale < 1.4 && name.chars().count() > 26)
                    || taken.iter().any(|b| b.contains(at))
                    || symbols.intersects(Bounds::new(*at, size(px(1.), px(1.))).dilate(px(11.))))
            {
                continue;
            }
            let mut style = w.text_style();
            style.color = match kind {
                Landmark => color(p.dark, 0x784c7c, 0xecc5f1),
                Transit => color(p.dark, 0x305a93, 0xb6d8ff),
                River | Stream => color(p.dark, 0x176089, 0xa7daf7),
                _ if place => p.ink,
                _ => color(p.dark, 0x525e5b, 0xd1dadf),
            };
            let ink = style.color;
            style.font_weight = if place {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            };
            let run = style.to_run(name.len());
            let line = w.text_system().shape_line(
                name.to_string().into(),
                px(match rank {
                    0 => 15.,
                    1 => 14.,
                    2..=4 => 12.5,
                    _ => 11.5,
                }),
                &[run],
                None,
            );
            let x = at.x - line.width * 0.5;
            let mut positions = [if place { -9. } else { -22. }, 10., -38.].into_iter();
            let Some((y, bounds)) = positions.find_map(|dy| {
                let y = at.y + px(dy);
                let bounds = Bounds::new(
                    point(x - px(4.), y - px(1.)),
                    size(line.width + px(8.), px(19.)),
                );
                (bounds.left() >= frame.left() + px(6.)
                    && bounds.right() <= frame.right() - px(6.)
                    && bounds.top() >= frame.top() + px(9.)
                    && bounds.bottom() <= frame.bottom() - px(27.)
                    && !taken.iter().any(|b| b.intersects(&bounds))
                    && !symbols.intersects(bounds.dilate(px(12.))))
                .then_some((y, bounds))
            }) else {
                continue;
            };
            seen.insert(name);
            taken.push(bounds.dilate(px(if poi { 21. } else { 14. })));
            if poi {
                landmarks += 1;
                dot(w, *at, 4.2, p.bg, true);
                dot(w, *at, 2.9, ink, true);
            }
            w.paint_quad(
                fill(bounds, p.bg.opacity(if place || poi { 0.86 } else { 0.72 }))
                    .corner_radii(px(4.)),
            );
            let _ = line.paint(point(x, y), px(17.), gpui_kit::TextAlign::Left, None, w, cx);
        }
    }
}
