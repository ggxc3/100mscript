use super::*;

impl Desktop {
    pub(in crate::desktop::map) fn background_controls(&self, p: Palette, cx: &Cx) -> Div {
        let map = &self.map;
        let online = map.base.online();
        // Loading and retry messages must not resize the viewport and
        // trigger another request when the current request completes.
        let mut bar = row()
            .h(px(26.))
            .gap_1()
            .flex_shrink_0()
            .child(note("Podklad", p).mr_1().font_weight(FontWeight::MEDIUM));
        let offline = matches!(map.base, Base::Offline);
        for (id, name, hint, active) in [
            (
                "map-freemap",
                "Freemap",
                "Online mapa s reliéfom, cestami a tunelmi",
                online.is_some(),
            ),
            (
                "map-offline",
                "Offline",
                "Vstavaná mapa Slovenska bez internetu",
                offline,
            ),
            (
                "map-base",
                "Bez mapy",
                "Zobraziť údaje bez mapového podkladu",
                matches!(map.base, Base::Hidden),
            ),
        ] {
            let item = Button::new(id)
                .small()
                .label(name)
                .tooltip(hint)
                .on_click(cx.listener(move |a, _, _, cx| {
                    let map = &mut a.map;
                    if id == "map-freemap" {
                        if map.base.online().is_none() {
                            map.freemap_prompt = !map.freemap_prompt;
                        }
                    } else {
                        map.freemap_prompt = false;
                        map.base = if id == "map-offline" {
                            Base::Offline
                        } else {
                            Base::Hidden
                        };
                    }
                    cx.notify();
                }));
            bar = bar.child(if active { item.primary() } else { item.ghost() });
        }
        if let Some(layer) = online {
            if layer.error.is_some() {
                bar = bar.child(tag("Zobrazená offline mapa", false, p).text_color(p.warn));
            } else if layer.picture.as_ref().map(|pic| pic.target) != layer.target
                || layer.target.is_none()
            {
                bar = bar.child(tag("Načítavam…", false, p));
            }
        }
        bar = bar.child(spring());
        if !matches!(map.base, Base::Hidden) {
            let tunnels = Button::new("map-tunnels")
                .small()
                .label("Tunely")
                .tooltip(if map.tunnels {
                    "Skryť zvýraznenie tunelov a ich portálov"
                } else {
                    "Zvýrazniť tunely a ich portály fialovou farbou"
                })
                .on_click(cx.listener(|a, _, _, cx| {
                    a.map.tunnels = !a.map.tunnels;
                    cx.notify();
                }));
            bar = bar.child(if map.tunnels {
                tunnels.icon(Glyph::Check).outline()
            } else {
                tunnels.ghost()
            });
        }
        if offline {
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
            bar = bar.child(if map.names {
                names.icon(Glyph::Check).outline()
            } else {
                names.ghost()
            });
        }
        let mut controls = col().gap_2().flex_shrink_0().child(bar);
        if map.freemap_prompt {
            controls = controls.child(
                panel(p).gap_1().p_3().bg(p.faint)
                .child(label("Freemap Outdoor · online mapa").font_weight(FontWeight::SEMIBOLD))
                .child(note("Freemap uvidí prezeranú oblasť mapy. Súbory, body meraní a výsledky zostanú v počítači.", p))
                .child(note("Pred použitím v aplikácii Freemap žiada vývojára o kontakt na freemap@freemap.sk.", p))
                .child(row().gap_2().child(
                    Button::new("freemap-terms").small().ghost().label("Podmienky Freemap")
                        .on_click(|_, _, cx| cx.open_url("https://www.freemap.sk/?tip=exports"))
                ).child(spring()).child(
                    Button::new("freemap-cancel").small().ghost().label("Zrušiť")
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.map.freemap_prompt = false;
                            cx.notify();
                        }))
                ).child(
                    action("freemap-enable", Glyph::Earth, "Zapnúť Freemap").small().primary()
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.map.freemap_prompt = false;
                            a.map.base = Base::Freemap(Layer::default());
                            cx.notify();
                        }))
                ))
            );
        }
        controls
    }

    pub(in crate::desktop::map) fn map_hint(&self, p: Palette, cx: &Cx) -> Div {
        if let Some(error) = self
            .map
            .base
            .online()
            .and_then(|layer| layer.error.as_ref())
        {
            return row()
                .gap_2()
                .flex_shrink_0()
                .child(note(error.clone(), p).text_color(p.warn))
                .child(spring())
                .child(
                    action("freemap-retry", Glyph::RefreshCw, "Skúsiť znova")
                        .small()
                        .outline()
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.map.base = Base::Freemap(Layer::default());
                            cx.notify();
                        })),
                );
        }
        note(
            if self.map.cut.as_ref().is_some_and(|c| c.starting())
                && self.map.tunnels
                && !matches!(self.map.base, Base::Hidden)
            {
                "Vyberte dva body alebo kliknite na názov či fialovú čiaru tunela."
            } else if self.map.cut.is_some() {
                "Časy sa zoradia automaticky. Kolieskom priblížite mapu, ťahaním ju posuniete."
            } else {
                "Kliknutím vyberte bod. Ďalšie kliknutie prepne prekryté body. Koliesko približuje, ťahanie posúva."
            },
            p,
        )
    }
}
