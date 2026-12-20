//! Segment ranges and time cuts prepared on the result layer.
use super::*;

impl Desktop {
    pub(super) fn route_actions(&self, done: &Finished, plot: &Plot, p: Palette, cx: &Cx) -> Div {
        if self.task != Mode::Coverage
            || self.zone != 0
            || !self.same_import(done, cx)
            || !self
                .sources
                .iter()
                .map(|s| &s.path)
                .eq(&done.config().input_file_paths)
            || done.route != self.route_inputs(cx)
        {
            return note("Pre výber rozsahu znovu spracuj aktuálnu trasu.", p);
        }
        let id = plot.current().cell.0;
        let mut actions = row().gap_2().flex_wrap();
        for (i, title) in ["Od úseku", "Po úsek"].into_iter().enumerate() {
            let text = self.coverage.span[i]
                .map(|n| format!("{title} {n}"))
                .unwrap_or_else(|| title.into());
            actions = actions.child(
                Button::new(("range", i))
                    .small()
                    .outline()
                    .label(text)
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, _, cx| {
                        let mut span = a.coverage.span;
                        span[i] = Some(id as u64);
                        if let [Some(first), Some(last)] = span
                            && first > last
                        {
                            span[1 - i] = None;
                        }
                        a.coverage.span = span;
                        a.change(cx);
                    })),
            );
        }
        actions = actions.child(
            Button::new("map-range-reset")
                .small()
                .ghost()
                .label("Celá trasa")
                .disabled(self.locked())
                .on_click(cx.listener(|a, _, _, cx| {
                    a.coverage.clear_span();
                    a.change(cx);
                })),
        );
        let mut box_ = panel(p)
            .gap_2()
            .p_3()
            .child(label("Rozsah ďalšieho výpočtu"))
            .child(actions);
        if let Some(times) = done.summary.segment_times.get(&id) {
            for (&source, &(from, to)) in times {
                let start = self.coverage.cut_start;
                let label_text = match start {
                    None => "Začať výrez",
                    Some((s, _, _)) if s == source || self.coverage.contiguous => "Ukončiť výrez",
                    _ => "Iný prejazd",
                };
                let Ok([date, time]) = local_fields(from) else {
                    continue;
                };
                let title = format!(
                    "{} · {date} {time}",
                    filename(&done.config().input_file_paths[source])
                );
                box_ = box_.child(
                    row()
                        .gap_2()
                        .child(note(title, p).flex_1().truncate().text_ellipsis_middle())
                        .child(
                            Button::new(("map-cut", source))
                                .small()
                                .outline()
                                .label(label_text)
                                .disabled(
                                    self.locked()
                                        || start.is_some_and(|(s, _, _)| {
                                            s != source && !self.coverage.contiguous
                                        }),
                                )
                                .on_click(cx.listener(move |a, _, w, cx| {
                                    if let Some((source_id, x, y)) = a.coverage.cut_start {
                                        if source_id != source && !a.coverage.contiguous {
                                            return;
                                        }
                                        match (local_fields(from.min(x)), local_fields(to.max(y))) {
                                            (Ok([d0, t0]), Ok([d1, t1])) => {
                                                a.coverage.cut_start = None;
                                                a.add_interval(w, cx);
                                                let interval = a.timings.last().unwrap();
                                                for (f, v) in
                                                    interval.fields.iter().zip([d0, t0, d1, t1])
                                                {
                                                    f.update(cx, |field, cx| {
                                                        field.set_value(v, w, cx)
                                                    });
                                                }
                                                a.navigate(Page::Time, cx);
                                                a.flash(
                                                    "Skontrolujte časy a potvrďte interval.",
                                                    cx,
                                                );
                                            }
                                            _ => a.fail("Čas sa nedá previesť na miestny dátum."),
                                        }
                                    } else {
                                        a.coverage.cut_start = Some((source, from, to));
                                        a.change(cx);
                                    }
                                })),
                        ),
                );
            }
        } else {
            box_ = box_.child(note(
                "Tento úsek nemá časovú značku. Výrez začni alebo ukonči na meranom úseku.",
                p,
            ));
        }
        if let Some((_, start, _)) = self.coverage.cut_start
            && let Ok([date, time]) = local_fields(start)
        {
            box_ = box_.child(
                row()
                    .gap_2()
                    .child(note(format!("Začiatok výrezu · {date} {time}"), p))
                    .child(spring())
                    .child(
                        Button::new("discard-cut")
                            .small()
                            .ghost()
                            .label("Zrušiť výber")
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.coverage.cut_start = None;
                                a.change(cx);
                            })),
                    ),
            );
        }
        box_
    }
}
