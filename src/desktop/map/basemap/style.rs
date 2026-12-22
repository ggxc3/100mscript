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
    land_count: usize,
    labels: Vec<Label>,
}

fn color(dark: bool, day: u32, night: u32) -> Hsla {
    rgb(if dark { night } else { day }).into()
}

pub(super) fn land_color(kind: Kind, dark: bool) -> u32 {
    let (day, night) = match kind {
        Urban => (0xedece7, 0x273238),
        Wood => (0xbcdcbf, 0x214335),
        Lake => (0xa6d7ef, 0x1d4665),
        _ => unreachable!("not an overview land type"),
    };
    if dark { night } else { day }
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
            land_count: 0,
            labels: Vec::new(),
        };
        for f in features {
            if !clip.intersects(f.extent) || (f.kind == Rail && scale < 0.003) {
                continue;
            }
            let point = match f.kind {
                City => Some((0, 0.)),
                Town => Some((1, 0.003)),
                Village => Some((2, 0.021)),
                Suburb => Some((3, 0.06)),
                District => Some((4, 0.17)),
                Peak => Some((5, 0.032)),
                Saddle => Some((6, 0.08)),
                Church | Viewpoint => Some((7, 0.25)),
                Locality => Some((7, 0.30)),
                Landmark => Some((8, 0.38)),
                Halt | Tower | Spring => Some((9, 0.50)),
                Transit => Some((10, 0.65)),
                Address => Some((12, 2.2)),
                Tree => Some((13, 1.6)),
                _ => None,
            };
            if let Some((rank, threshold)) = point {
                if scale >= threshold {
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
            (Urban, rgb(land_color(Urban, p.dark)).into()),
            (Industry, ink(0xe4e1e9, 0x343342)),
            (Meadow, ink(0xdfeccf, 0x2a4034)),
            (Wood, rgb(land_color(Wood, p.dark)).into()),
            (Orchard, ink(0xc4dda6, 0x365335)),
            (Park, ink(0xc9e7bc, 0x2f5138)),
            (Cemetery, ink(0xbbcebd, 0x3e5645)),
            (Wetland, ink(0xafd6ce, 0x234b49)),
            (Rock, ink(0xd9d6cb, 0x434646)),
            (Parking, ink(0xe2dfd8, 0x35444b)),
            (Sport, ink(0xafdbbe, 0x396451)),
            (Lake, rgb(land_color(Lake, p.dark)).into()),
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
        d.land_count = d.shapes.len();
        // Widths approximate the physical size of streets at residential
        // zoom while keeping the main network legible at country scale.
        let street = (scale * 4.8).clamp(1.05, 14.);
        let route = (scale * 7.5).clamp(1.35, 18.);
        let road_edge = ink(0xc6c8c0, 0x1c252c);
        let road_face = ink(0xfffffe, 0x586673);
        let water = ink(0x8bc9e9, 0x396b90);
        for (kind, width, face, case) in [
            (Contour10, 0.65, ink(0x967649, 0xccad7c).opacity(0.27), None),
            (Contour50, 0.8, ink(0x967649, 0xccad7c).opacity(0.39), None),
            (
                Contour100,
                1.05,
                ink(0x886839, 0xe7be86).opacity(0.48),
                None,
            ),
            (Protected, 1.4, ink(0x4d965e, 0x8dd397).opacity(0.66), None),
            (
                Municipality,
                0.9,
                ink(0x92899b, 0xbfb1cc).opacity(0.70),
                None,
            ),
            (County, 1.2, ink(0x9a829c, 0xb59dbd), None),
            (Stream, (scale * 1.6).clamp(1., 4.), water, None),
            (River, (scale * 8.).clamp(1.4, 11.), water, None),
            (Border, 1.8, ink(0x96899d, 0x968ba1), None),
            (Power, 0.9, ink(0x7d8277, 0xa2ada0).opacity(0.60), None),
            (SkiLift, 1.4, ink(0x766f79, 0xc3bbc5), None),
            (
                Bridge,
                (street + 2.5).min(9.),
                ink(0x9f9e98, 0x879293),
                None,
            ),
            (
                Cycleway,
                (scale * 2.1).clamp(1.0, 3.6),
                ink(0x67a8a0, 0x76beb5),
                None,
            ),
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
            (
                Tunnel,
                (scale * 2.4).clamp(1.4, 3.5),
                ink(0x847787, 0xc8b4cf),
                None,
            ),
            (Bike, 1.6, ink(0x6880ac, 0x91b3da), None),
            (HikeRed, 1.65, ink(0xd6544d, 0xf18a7e), None),
            (HikeBlue, 1.65, ink(0x4278bb, 0x80b6f3), None),
            (HikeGreen, 1.65, ink(0x38855d, 0x67bf89), None),
            (HikeYellow, 1.65, ink(0xe1ad27, 0xf2cb60), None),
        ] {
            let layer = &layers[kind as usize];
            if layer.is_empty() {
                continue;
            }
            let line = |w| {
                if scale < 0.012 {
                    PathBuilder::stroke(px(w))
                } else {
                    stroke(w)
                }
            };
            let mut surface = line(width);
            let mut edge = case.map(|c| (line(width + if scale < 0.08 { 0.8 } else { 1.8 }), c));
            let dash = match kind {
                Footway | Track if scale > 0.42 => Some((4., 3.5)),
                Protected | Municipality | County => Some((8., 4.)),
                Bike => Some((2., 4.)),
                HikeRed | HikeBlue | HikeGreen | HikeYellow | Tunnel => Some((6., 3.)),
                _ => None,
            };
            if let Some((line, gap)) = dash {
                surface = surface.dash_array(&[px(line), px(gap)]);
            }
            if kind == Rail && scale >= 0.15 {
                edge = Some((stroke(width + 1.2), face));
                surface = stroke((width - 0.8).max(0.8)).dash_array(&[px(6.), px(5.)]);
            }
            for f in layer {
                let show_name = !f.name.is_empty()
                    && match kind {
                        Road | Main | Motorway | River => scale >= 0.016,
                        Contour100 => scale >= 0.105 && f.extent.span() * view.scale > 120.,
                        Contour10 | Contour50 | Power | Protected | County | Municipality
                        | Border => false,
                        _ => scale >= 0.27,
                    };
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
                        Contour100 => 11,
                        _ => 9,
                    };
                    d.labels.push(Label {
                        rank,
                        at,
                        name: if kind == Contour100 {
                            format!("{} m", f.name).into()
                        } else {
                            f.name.clone()
                        },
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

    pub fn paint(&self, relief: &relief::Shading, p: Palette, w: &mut Window) {
        let frame = self.view.frame;
        w.paint_quad(fill(frame, color(p.dark, 0xf6f5ee, 0x202c2e)));
        let (land, lines) = self.shapes.split_at(self.land_count);
        for (path, ink) in land {
            w.paint_path(path.clone(), *ink);
        }
        relief.paint(self.view, w);
        for (path, ink) in lines {
            w.paint_path(path.clone(), *ink);
        }
    }

    pub fn paint_labels(
        &self,
        symbols: &Symbols,
        reserved: impl Iterator<Item = Frame>,
        p: Palette,
        w: &mut Window,
        cx: &mut App,
    ) {
        let frame = self.view.frame;
        // The compass and interactive tunnel labels take priority over the
        // background map, even in places densely covered by contour lines.
        let mut taken = vec![Bounds::new(
            point(frame.right() - px(50.), frame.top()),
            size(px(50.), px(38.)),
        )];
        taken.extend(reserved);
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
            if !frame.contains(at) || (!name.is_empty() && seen.contains(name)) {
                continue;
            }
            let place = *rank < 5;
            let poi = matches!(
                kind,
                Landmark | Transit | Peak | Saddle | Tower | Halt | Viewpoint | Church | Spring
            );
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
                Landmark | Church | Tower => color(p.dark, 0x784c7c, 0xecc5f1),
                Transit | Halt => color(p.dark, 0x305a93, 0xb6d8ff),
                River | Stream | Spring => color(p.dark, 0x176089, 0xa7daf7),
                Peak | Saddle | Contour100 => color(p.dark, 0x77532e, 0xe8c490),
                Viewpoint | Tree => color(p.dark, 0x386749, 0x9cdba4),
                _ if place => p.ink,
                _ => color(p.dark, 0x525e5b, 0xd1dadf),
            };
            let ink = style.color;
            if name.is_empty() {
                let box_ = Bounds::new(*at, size(px(1.), px(1.))).dilate(px(7.));
                if !taken.iter().any(|b| b.intersects(&box_)) && !symbols.intersects(box_) {
                    dot(
                        w,
                        *at,
                        if *kind == Tree { 2.4 } else { 3.3 },
                        ink.opacity(0.7),
                        *kind != Transit,
                    );
                    taken.push(box_);
                }
                continue;
            }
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
                    11.. => 10.,
                    _ => 11.5,
                }),
                &[run],
                None,
            );
            let x = at.x - line.width * 0.5;
            let mut positions = [
                if place || *kind == Address { -9. } else { -22. },
                10.,
                -38.,
            ]
            .into_iter();
            let Some((y, bounds)) = positions.find_map(|dy| {
                if *kind == Address && dy != -9. {
                    return None;
                }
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
