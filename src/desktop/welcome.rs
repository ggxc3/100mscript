use super::*;
use gpui_kit::img;
use render::SCENES;

impl Desktop {
    pub(super) fn welcome(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let small = self.compact;
        let blue = Hsla::from(rgb(if p.dark { 0x93c6ff } else { 0x225d99 }));
        let blue_bg = Hsla::from(rgb(if p.dark { 0x203349 } else { 0xedf5fe }));
        let gap = if small { 12. } else { 18. };
        let row_height = if small { 69. } else { 86. };
        let mut page = col().gap(px(gap)).child(intro(
            "Čo chcete vytvoriť?",
            "Vyberte si výstup. V ďalšom kroku uvidíte presný zoznam potrebných súborov.",
            p,
        ));
        page = self.offer_preset(page, cx);
        let group = |glyph, title, caption, ink, tint| {
            panel(p).flex_1().min_w_0().overflow_hidden().child(
                row()
                    .gap_3()
                    .bg(tint)
                    .p(px(if small { 14. } else { 18. }))
                    .child(icon(glyph, 26., ink))
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(
                                heading(title)
                                    .text_size(px(if small { 19. } else { 21. }))
                                    .text_color(ink),
                            )
                            .child(note(caption, p)),
                    ),
            )
        };
        let entry = |id, title: &'static str, sub: &'static str, art: Div, ink, height: f32| {
            Button::new(id)
                .ghost()
                .compact()
                .p_0()
                .w_full()
                .h(px(height))
                .rounded(px(9.))
                .accessibility_label(format!("{title} · {sub}"))
                .child(
                    row()
                        .gap(px(if small { 9. } else { 13. }))
                        .size_full()
                        .px(px(if small { 8. } else { 12. }))
                        .child(art)
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .gap(px(2.))
                                .child(
                                    label(title)
                                        .text_size(px(if small { 15. } else { 16.5 }))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink),
                                )
                                .child(
                                    note(sub, p)
                                        .text_size(px(if small { 12.5 } else { 13.5 }))
                                        .line_height(px(17.)),
                                ),
                        )
                        .child(icon(Glyph::ChevronRight, 17., ink)),
                )
        };
        let mut zones = col().p_1();
        for (i, (mode, desc, bg)) in [
            (Mode::Area, "Mriežka 100 m a obyvatelia", 0xe9f7ef),
            (Mode::Coverage, "Úseky jazdy alebo štvorce", 0xebf4fb),
            (Mode::Points, "Signál v okolí každého miesta", 0xfff5e5),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                zones = zones.child(rule(p));
            }
            let art = row()
                .rounded(px(9.))
                .justify_center()
                .bg(rgb(bg))
                .w(px(if small { 67. } else { 92. }))
                .h(px(if small { 45. } else { 58. }))
                .flex_shrink_0()
                .child(img(SCENES[i].clone()).size_full());
            zones = zones.child(
                entry(
                    ("coverage-mode", mode as usize - 2),
                    task_label(mode),
                    desc,
                    art,
                    p.accent,
                    row_height,
                )
                .on_click(cx.listener(move |a, _, w, cx| a.choose(mode, w, cx))),
            );
        }
        let zones = group(
            Glyph::Map,
            "Zóny a merania",
            "Mapa a dva súbory CSV",
            p.accent,
            p.tinted,
        )
        .child(zones);

        let mut reports = col().p_1();
        for (i, (flow, desc, glyph)) in [
            (
                Flow::AreaReport,
                "Pokrytie zón a obyvateľov",
                Glyph::Grid2x2,
            ),
            (
                Flow::StationReport,
                "Jeden riadok za každé miesto",
                Glyph::MapPin,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                reports = reports.child(rule(p));
            }
            let art = row()
                .size(px(if small { 40. } else { 48. }))
                .justify_center()
                .rounded(px(10.))
                .bg(blue_bg)
                .flex_shrink_0()
                .child(icon(glyph, 22., blue));
            reports = reports.child(
                entry(
                    ("protocol", i),
                    flow.label(flow.default_task()),
                    desc,
                    art,
                    blue,
                    row_height,
                )
                .on_click(cx.listener(move |a, _, w, cx| a.choose_report(flow, w, cx))),
            );
        }
        let reports = group(
            Glyph::FileSpreadsheet,
            "Protokoly",
            "Vyplnená kópia šablóny XLSX",
            blue,
            blue_bg,
        )
        .child(reports)
        .child(rule(p))
        .child(
            row()
                .flex_1()
                .gap_2()
                .px_4()
                .py_2()
                .child(icon(Glyph::Info, 17., blue))
                .child(
                    note(
                        "Stačia pôvodné merania a podklady. Zóny nemusíte vytvárať vopred.",
                        p,
                    )
                    .flex_1(),
                ),
        );

        let columns = row()
            .items_stretch()
            .gap(px(gap))
            .child(zones)
            .child(reports);
        let mut tools = row().items_stretch().gap(px(gap));
        for (mode, sub, glyph) in [
            (Mode::Frequencies, "Kontrola frekvencií v Hz", Glyph::Radio),
            (
                Mode::Zones,
                "Pôvodný výpočet a formát CSV",
                Glyph::TableProperties,
            ),
        ] {
            let art = row()
                .size(px(37.))
                .rounded(px(10.))
                .bg(p.faint)
                .justify_center()
                .flex_shrink_0()
                .child(icon(glyph, 19., p.accent));
            tools = tools.child(
                panel(p).flex_1().min_w_0().p_1().child(
                    entry(
                        ("mode", mode as usize),
                        task_label(mode),
                        sub,
                        art,
                        p.accent,
                        if small { 57. } else { 67. },
                    )
                    .on_click(cx.listener(move |a, _, w, cx| a.choose(mode, w, cx))),
                ),
            );
        }
        page = page.child(columns).child(tools);
        if self.any_unsaved() {
            page = page.child(self.pending_links(cx));
        }
        page
    }

    pub(super) fn pending_links(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut line = row().gap_2().flex_wrap().child(note("Čaká na uloženie", p));
        for flow in [Flow::Measurements, Flow::AreaReport, Flow::StationReport] {
            if let Some(done) = self
                .workspaces()
                .find(|state| state.flow == flow && state.unsaved())
                .and_then(|state| state.result.as_ref())
            {
                line = line.child(
                    action(
                        ("resume", flow as usize),
                        Glyph::FileOutput,
                        flow.label(done.task()),
                    )
                    .outline()
                    .on_click(cx.listener(move |a, _, w, cx| {
                        a.activate(flow, w, cx);
                        a.closing = false;
                        a.navigate(Page::Results, cx)
                    })),
                );
            }
        }
        line
    }
}
