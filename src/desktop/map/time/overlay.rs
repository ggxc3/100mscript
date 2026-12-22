use super::*;

pub(in crate::desktop::map) fn color(p: Palette) -> Hsla {
    rgb(if p.dark { 0xffb062 } else { 0xc55312 }).into()
}

pub(in crate::desktop::map) struct Overlay {
    pins: [Option<XY>; 2],
    times: Option<[i64; 2]>,
}

impl Selection {
    pub fn overlay(&self, raw: &Raw) -> Overlay {
        let pins = self.ends.each_ref().map(|end| {
            let (_, fix) = raw.at(end.as_ref()?.current().1)?;
            Some((fix.east, fix.north))
        });
        Overlay {
            pins,
            times: self.times(),
        }
    }
}

impl Overlay {
    // Place A and B on opposite sides if they share a location. Reserve
    // both badges for label layout, even when panning close to an edge.
    pub fn markers(&self, view: View) -> [Option<(Screen, Screen)>; 2] {
        let pins = self.pins.map(|pos| {
            pos.map(|xy| view.screen(xy))
                .filter(|pt| view.frame.contains(pt))
        });
        let mut previous = None;
        std::array::from_fn(|i| {
            let at = pins[i]?;
            let center = [
                (0., -27.),
                (0., 27.),
                (27., 0.),
                (-27., 0.),
                (-21., -21.),
                (21., 21.),
            ]
            .into_iter()
            .map(|(x, y)| at + point(px(x), px(y)))
            .find(|center| {
                let frame = view.frame;
                center.x >= frame.left() + px(15.)
                    && center.x <= frame.right() - px(15.)
                    && center.y >= frame.top() + px(15.)
                    && center.y <= frame.bottom() - px(38.)
                    && (center.x < frame.right() - px(56.) || center.y > frame.top() + px(46.))
                    && previous.is_none_or(|other| screen_distance(*center, other) > 30.)
                    && pins[1 - i].is_none_or(|other| screen_distance(*center, other) > 22.)
            })
            .unwrap_or_else(|| {
                let dx = if i == 0 { -16. } else { 16. };
                point(
                    (at.x + px(dx))
                        .max(view.frame.left() + px(15.))
                        .min(view.frame.right() - px(15.)),
                    (at.y - px(27.)).max(view.frame.top() + px(15.)),
                )
            });
            previous = Some(center);
            Some((at, center))
        })
    }

    pub fn paint(&self, raw: &Raw, view: View, p: Palette, w: &mut Window, cx: &mut App) {
        // Paint selected times last, including on dense or repeated tracks.
        let mut seen = HashSet::new();
        let mut timed = Vec::new();
        let mut highlighted = Vec::new();
        let blue = Outcome::Measured.color(p);
        let orange = color(p);
        raw.visit(view.extent(), |_, fix| {
            let at = view.screen((fix.east, fix.north));
            let inside = self
                .times
                .zip(fix.time)
                .is_some_and(|([a, b], t)| (a..=b).contains(&t));
            if raw.visible.len > 2500
                && !seen.insert((
                    (f32::from(at.x) / 3.) as i32,
                    (f32::from(at.y) / 3.) as i32,
                    inside,
                    fix.time.is_some(),
                ))
            {
                return;
            }
            if inside {
                highlighted.push(at);
            } else if fix.time.is_some() {
                timed.push(at);
            } else {
                dot(w, at, 3.8, p.subtle, true);
                dot(w, at, 2., p.bg, true);
            }
        });
        // A missing timestamp must never conceal a selectable fix.
        for at in timed {
            dot(w, at, 5., p.bg, true);
            dot(w, at, 4., blue, true);
        }
        for at in highlighted {
            dot(w, at, 6., p.bg, true);
            dot(w, at, 5., orange, true);
        }
        for (i, pin) in self.markers(view).into_iter().enumerate() {
            let Some((at, center)) = pin else { continue };
            let mut stem = PathBuilder::stroke(px(2.5));
            stem.move_to(at);
            stem.line_to(center);
            if let Ok(path) = stem.build() {
                w.paint_path(path, p.ink);
            }
            for (r, ink) in [(8., p.ink), (6., p.bg), (4., orange)] {
                dot(w, at, r, ink, true);
            }
            dot(w, center, 14., p.bg, true);
            dot(w, center, 12.5, p.ink, true);
            let mut style = w.text_style();
            style.font_weight = FontWeight::BOLD;
            style.color = p.bg;
            let line =
                w.text_system()
                    .shape_line(["A", "B"][i].into(), px(14.), &[style.to_run(1)], None);
            let _ = line.paint(
                point(center.x - line.width * 0.5, center.y - px(9.)),
                px(18.),
                gpui_kit::TextAlign::Left,
                None,
                w,
                cx,
            );
        }
    }
}
