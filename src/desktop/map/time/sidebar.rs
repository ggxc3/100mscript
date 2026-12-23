use super::*;

fn duration(ms: u64) -> String {
    let seconds = ms / 1_000;
    let fraction = if ms.is_multiple_of(1000) {
        String::new()
    } else {
        format!(",{:03}", ms % 1000)
    };
    let rest = format!("{}{fraction} s", seconds % 60);
    match seconds {
        0..60 => rest,
        60..3600 => format!("{} min {rest}", seconds / 60),
        _ => format!("{} h {} min {rest}", seconds / 3600, seconds / 60 % 60),
    }
}

impl Desktop {
    fn refresh_time_pick(&mut self, w: &mut Window, cx: &mut Cx) {
        let Some(mut cut) = self.map.cut.take() else {
            return;
        };
        cut.reset();
        if let Some(before) = &mut cut.restore {
            before.raw = None;
            if before.stage == Stage::Both {
                before.stage = Stage::Results;
                before.inspect_raw = false;
            }
        }
        self.reload(true, w, cx);
        self.map.cut = Some(cut);
    }

    fn endpoint(&self, cut: &Selection, i: usize, raw: &Raw, p: Palette, cx: &Cx) -> Div {
        let name = ["A · Začiatok", "B · Koniec"][i];
        let active = cut.next == i;
        let mut header = row()
            .gap_1()
            .child(label(name).font_weight(FontWeight::SEMIBOLD))
            .child(spring());
        let card = panel(p)
            .gap_1()
            .px_3()
            .py_2()
            .when(active, |v| v.border_color(p.accent).bg(p.tinted));
        let Some(hit) = cut.ends[i].as_ref() else {
            return card.child(header).child(note(
                if active {
                    "Kliknite na modrý bod na mape."
                } else {
                    "Najprv vyberte začiatok."
                },
                p,
            ));
        };
        let (ms, row_id) = hit.current();
        let Some((source, fix)) = raw.at(row_id) else {
            return card.child(header);
        };
        let stamp = interval_fields(ms)
            .map_or_else(|_| "Neplatný čas".into(), |[d, t]| format!("{d}  ·  {t}"));
        let file = raw.files[source].name.clone();
        let xy = (fix.east, fix.north);
        header = header
            .child(
                tool(("cut-locate", i), Glyph::LocateFixed, "Vycentrovať bod")
                    .small()
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.map.camera.center = xy;
                        a.map.camera.moved = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new(("cut-edit", i))
                    .small()
                    .outline()
                    .label("Zmeniť")
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(cut) = &mut a.map.cut {
                            cut.manual();
                            cut.next = i;
                            cut.problem = None;
                            cx.notify();
                        }
                    })),
            );
        let mut card = card.child(header).child(label(stamp)).child(
            row()
                .gap_1()
                .child(note(file, p).truncate().text_ellipsis_middle())
                .child(note(format!("· riadok {}", fix.row), p).flex_shrink_0()),
        );
        if hit.times.len() > 1 && (i == 0 || cut.tunnel.is_none()) {
            let arrow = |delta: isize, glyph, hint: &'static str| {
                tool(
                    (if delta < 0 { "cut-prev" } else { "cut-next" }, i),
                    glyph,
                    hint,
                )
                .small()
                .disabled(if delta < 0 {
                    hit.index == 0
                } else {
                    hit.index + 1 == hit.times.len()
                })
                .on_click(cx.listener(move |a, _, _, cx| {
                    if let (Some(cut), Some(raw)) = (&mut a.map.cut, &a.map.raw) {
                        cut.next = if cut.ends[1].is_some() { i } else { 1 };
                        cut.step(raw, delta);
                        cx.notify();
                    }
                }))
            };
            card = card.child(
                row()
                    .gap_1()
                    .child(note(
                        format!(
                            "{} · {} z {}",
                            if cut.tunnel.is_some() {
                                "Prejazd"
                            } else {
                                "Čas na mieste"
                            },
                            hit.index + 1,
                            hit.times.len()
                        ),
                        p,
                    ))
                    .child(spring())
                    .child(arrow(-1, Glyph::ChevronLeft, "Skorší čas na tomto mieste"))
                    .child(arrow(
                        1,
                        Glyph::ChevronRight,
                        "Neskorší čas na tomto mieste",
                    )),
            );
        }
        card
    }

    pub(in crate::desktop::map) fn time_picker_panel(
        &self,
        cut: &Selection,
        p: Palette,
        cx: &Cx,
    ) -> Div {
        let title = match cut.replace {
            Some(i) => format!("Upraviť interval {}", i + 1),
            None => "Vynechať časť merania".into(),
        };
        let mut side = col().gap_2().flex_shrink_0().child(
            row()
                .gap_1()
                .child(
                    label(title)
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(spring())
                .child(
                    tool(
                        "cut-refresh",
                        Glyph::RefreshCw,
                        "Obnoviť merania a začať výber znova",
                    )
                    .small()
                    .disabled(self.loading || self.map.reader.is_some())
                    .on_click(cx.listener(|a, _, w, cx| a.refresh_time_pick(w, cx))),
                ),
        );
        if self.loading || self.map.reader.is_some() {
            return side.child(note("Načítavam polohu a čas z meraní…", p));
        }
        let Some(raw) = &self.map.raw else {
            return side.child(
                note(
                    self.map
                        .failure
                        .as_deref()
                        .unwrap_or("Nepodarilo sa načítať merania. Skontrolujte vstupné súbory.")
                        .to_owned(),
                    p,
                )
                .text_color(p.error),
            );
        };
        if raw.visible.timed == 0 {
            let why = if raw.visible.len == 0 {
                "Nie sú tu žiadne body s GPS. Skontrolujte súbor, sieť a stĺpce Latitude a Longitude."
            } else {
                "Body majú polohu, ale chýba im čas. CSV musí obsahovať dátum a čas v stĺpcoch Date a Time alebo čas v UTC."
            };
            return side
                .child(note(why, p).text_color(p.error))
                .child(self.raw_filters(raw, p, cx));
        }
        if let Some(error) = cut.problem {
            side = side.child(note(error, p).text_color(p.error));
        }
        if let Some(name) = cut.tunnel {
            side = side.child(
                col().gap_1().p_2().rounded(px(7.)).bg(p.amber)
                    .child(label(name).id("cut-tunnel").aria_label(name).test_support())
                    .child(note("Návrh podľa GPS pri portáloch. Skontrolujte prejazd a oba časy pred potvrdením.",p).text_color(p.warn))
            );
        }
        for i in 0..2 {
            side = side.child(self.endpoint(cut, i, raw, p, cx));
        }
        if let Some([a, b]) = cut.times() {
            let count = format!("{} z {}", cut.count, raw.visible.len);
            side = side
                .child(
                    row()
                        .gap_1()
                        .child(label("GPS záznamy vo výreze"))
                        .child(spring())
                        .child(
                            div()
                                .id("cut-count")
                                .role(Role::Group)
                                .aria_label(count.clone())
                                .child(label(count).text_color(color(p)))
                                .test_support(),
                        ),
                )
                .child(
                    row()
                        .gap_2()
                        .child(label("Trvanie"))
                        .child(spring())
                        .child(label(if a == b {
                            "Jeden časový okamih".into()
                        } else {
                            duration(a.abs_diff(b))
                        })),
                );
        }
        side = side.child(note(self.cut_effect(), p));
        if self.pause_intervals && !self.timings.is_empty() {
            side = side
                .child(note("Potvrdením sa znova zapnú aj uložené výrezy.", p).text_color(p.warn));
        }
        if raw.visible.timed < raw.visible.len {
            let extra = if self.task.is_coverage() && !self.cut_segments() {
                "Pri časovom výreze sa vynechajú aj merania bez času."
            } else {
                "Sivé body nemajú čas. Ako hranicu výrezu použite bod s časom."
            };
            side = side.child(note(extra, p).text_color(p.warn));
        }
        side.child(rule(p))
            .child(label("Zobrazenie na mape"))
            .child(self.raw_filters(raw, p, cx))
    }
}
