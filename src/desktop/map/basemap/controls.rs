use super::*;

impl Desktop {
    pub(in crate::desktop::map) fn background_controls(&self, p: Palette, cx: &Cx) -> Div {
        let map = &self.map;
        let bar = row()
            .h(px(26.))
            .gap_1()
            .flex_shrink_0()
            .child(note("Freemap Slovensko", p).font_weight(FontWeight::SEMIBOLD))
            .when_some(
                self.plot().filter(|_| map.stage != Stage::Raw),
                |bar, plot| {
                    bar.child(div().mx_2().bg(p.line).h(px(14.)).w(px(1.)))
                        .child(note(plot.description(), p).truncate().text_color(p.ink))
                },
            )
            .child(spring());
        let tunnels = Button::new("map-tunnels")
            .small()
            .label("Tunely")
            .tooltip(if map.tunnels {
                "Skryť zvýraznenie tunelov a ich portálov"
            } else {
                "Zvýrazniť tunely a ich portály"
            })
            .on_click(cx.listener(|a, _, _, cx| {
                a.map.tunnels = !a.map.tunnels;
                cx.notify();
            }));
        let bar = bar.child(if map.tunnels {
            tunnels.icon(Glyph::Check).outline()
        } else {
            tunnels.ghost()
        });
        let names = Button::new("map-names")
            .small()
            .label("Názvy")
            .tooltip(if map.names {
                "Skryť názvy na mape"
            } else {
                "Zobraziť názvy na mape"
            })
            .on_click(cx.listener(|a, _, _, cx| {
                a.map.names = !a.map.names;
                cx.notify();
            }));
        let bar = bar.child(if map.names {
            names.icon(Glyph::Check).outline()
        } else {
            names.ghost()
        });
        bar.when(map.cut.is_none(), |bar| {
            let toggle = Button::new("map-style")
                .small()
                .label("Vzhľad")
                .tooltip("Upraviť tvar, veľkosť a farby značiek na mape a v PDF")
                .on_click(cx.listener(|a, _, w, cx| {
                    a.map.editing_style = !a.map.editing_style;
                    if a.map.editing_style {
                        a.sync_color(w, cx);
                    }
                    cx.notify()
                }));
            bar.child(if map.editing_style {
                toggle.primary()
            } else {
                toggle.outline()
            })
        })
    }

    pub(in crate::desktop::map) fn map_hint(&self, p: Palette) -> Div {
        note(
            if self.map.cut.as_ref().is_some_and(|c| c.starting()) && self.map.tunnels {
                "Vyberte dva body alebo kliknite na názov či zvýraznenú čiaru tunela."
            } else if self.map.cut.is_some() {
                "Časy sa zoradia automaticky. Kolieskom priblížite mapu, ťahaním ju posuniete."
            } else {
                "Kliknutím vyberte bod. Ďalšie kliknutie prepne prekryté body. Koliesko približuje, ťahanie posúva."
            },
            p,
        )
    }
}

pub(in crate::desktop::map) fn credit(p: Palette) -> Div {
    row()
        .bg(p.panel.opacity(0.96))
        .rounded(px(5.))
        .child(
            Button::new("map-freemap-credit")
                .ghost()
                .compact()
                .small()
                .label("© Freemap Slovakia")
                .tooltip(
                    "Vstavaná mapa Slovenska funguje bez internetu. Otvoriť zdroj údajov na webe.",
                )
                .on_click(|_, _, cx| cx.open_url("https://www.freemap.sk/?tip=exports")),
        )
        .child(
            Button::new("map-credit")
                .ghost()
                .compact()
                .small()
                .label("© OpenStreetMap contributors · ODbL")
                .tooltip("Otvoriť informácie o mapových údajoch a licencii na webe")
                .on_click(|_, _, cx| cx.open_url("https://www.openstreetmap.org/copyright")),
        )
}
