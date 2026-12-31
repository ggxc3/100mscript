use super::*;
use gpui_kit::{Role, TestSupportExt};

#[derive(Clone, Copy, PartialEq, Eq)]
enum MapChoice {
    Tables,
    Current,
    Off,
}

/// This form belongs to one completed result, like its editable CSV choices.
/// Paths, optional names and signature lines never migrate to another job.
pub(in crate::desktop) struct Form {
    pub path: Field,
    pub saved: Option<String>,
    organization: Field,
    reference: Field,
    author: Field,
    location: Field,
    measured: Field,
    maps: MapChoice,
    sources: bool,
    scope: CoverageExport,
}

fn protocol_field(kind: u8, value: &str) -> Result<String> {
    let mut bytes = vec![0; value.len() + 160];
    let n = blood::pdf_form(kind, value.as_bytes(), &mut bytes);
    bytes.truncate(n.unsigned_abs() as usize);
    let text = String::from_utf8(bytes)?;
    ensure!(n >= 0, "{text}");
    Ok(text)
}

impl Form {
    fn new(done: &Finished, w: &mut Window, cx: &mut Cx) -> Self {
        let c = done.config();
        let base = engine::outputs(c);
        let path = Path::new(&base[0]);
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let name = protocol_field(5, &stem).expect("PDF target name");
        let target = path.with_file_name(name);
        Self {
            path: field(&target.to_string_lossy(), "Cesta k súboru .pdf", w, cx),
            saved: None,
            organization: field("", "Organizácia alebo pracovisko", w, cx),
            reference: field("", "Evidenčné číslo", w, cx),
            author: field("", "Meno a priezvisko", w, cx),
            location: field(
                &c.coverage.municipality,
                "Obec, trasa alebo lokalita",
                w,
                cx,
            ),
            measured: field("", "Dátum alebo obdobie merania", w, cx),
            maps: MapChoice::Tables,
            sources: false,
            scope: CoverageExport::Both,
        }
    }

    fn info(&self, cx: &App) -> Result<Info> {
        Ok(Info {
            organization: protocol_field(0, &value(&self.organization, cx))?,
            author: protocol_field(1, &value(&self.author, cx))?,
            reference: protocol_field(2, &value(&self.reference, cx))?,
            location: protocol_field(3, &value(&self.location, cx))?,
            measured: protocol_field(4, &value(&self.measured, cx))?,
            issued: jiff::ZonedDateTime::now().strftime("%d.%m.%Y").to_string(),
            sources: self.sources,
            scope: self.scope,
        })
    }
}

impl Desktop {
    pub(in crate::desktop) fn include_map(&mut self) {
        if let Some(form) = self.pdf_form_mut()
            && form.maps == MapChoice::Off
        {
            form.maps = MapChoice::Tables;
        }
    }
    fn pdf_maps(&self, form: &Form, p: Palette) -> Option<map::PrintMaps> {
        match form.maps {
            MapChoice::Tables => self.protocol_maps(p, Some(form.scope)),
            MapChoice::Current => self.protocol_maps(p, None),
            MapChoice::Off => None,
        }
    }
    pub(in crate::desktop) fn pdf_button(&self, id: &'static str, cx: &Cx) -> Button {
        action(id, Glyph::FileOutput, "Protokol PDF")
            .outline()
            .disabled(self.locked())
            .tooltip("Uložiť výsledky a mapy jednotlivých sietí do PDF")
            .on_click(cx.listener(|a, _, w, cx| {
                if let Some(done) = &mut a.result {
                    if done.pdf.is_none() {
                        done.pdf = Some(Form::new(done, w, cx));
                    }
                    let form = done.pdf.as_ref().unwrap();
                    if form.maps == MapChoice::Tables {
                        let scope = form.scope;
                        a.default_pdf_layer(scope);
                    }
                    a.navigate(Page::Pdf, cx);
                }
            }))
    }

    fn pdf_form(&self) -> Option<&Form> {
        self.result.as_ref()?.pdf.as_ref()
    }
    fn pdf_form_mut(&mut self) -> Option<&mut Form> {
        self.result.as_mut()?.pdf.as_mut()
    }

    fn pdf_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let Some(form) = self.pdf_form() else { return };
        let path = value(&form.path, cx);
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_parent(w)
            .set_file_name(filename(&path))
            .add_filter("Protokol PDF", &["pdf"]);
        if let Some(dir) = Path::new(&path).parent().filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir)
        }
        self.busy_dialog = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let file = dialog.save_file().await;
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                if let Some(file) = file
                    && let Some(form) = app.pdf_form()
                {
                    let mut path = file.path().to_owned();
                    if path.extension().is_none() {
                        path.set_extension("pdf");
                    }
                    form.path.update(cx, |v, cx| {
                        v.set_value(path.to_string_lossy().into_owned(), w, cx)
                    });
                    app.change(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::desktop) fn save_pdf(&mut self, replace: bool, cx: &mut Cx) {
        if self.page != Page::Pdf || self.locked() {
            return;
        }
        let Some(done) = self.result.as_ref() else {
            return;
        };
        let Some(form) = done.pdf.as_ref() else {
            return;
        };
        let dest = value(&form.path, cx);
        let info = match form.info(cx) {
            Ok(info) => info,
            Err(e) => {
                self.fail(e);
                cx.notify();
                return;
            }
        };
        let report = Report {
            info,
            config: done.config().clone(),
            summary: done.summary.clone(),
            maps: self.pdf_maps(form, Palette::new(cx)),
        };
        let draft = done.draft.clone();
        let mut protected = self.protected_inputs(cx);
        protected.extend(done.saved.iter().cloned());
        let approved = std::mem::take(&mut self.collisions);
        self.work(
            Operation::Save,
            "Pripravujem protokol PDF",
            move |progress, stop| {
                let exists = draft.check_pdf(&dest, &protected)?;
                if exists && (!replace || approved != [dest.as_str()]) {
                    return Ok((dest, true));
                }
                let data = report.build(progress, stop)?;
                progress(engine::Activity::Phase("Ukladám protokol PDF", 97));
                draft.save_pdf(&dest, &data, &approved, &protected, stop)?;
                Ok((dest, false))
            },
            |app, (path, collision), _, cx| {
                if collision {
                    app.collisions = vec![path];
                    app.focus_page = true;
                    cx.notify();
                    return;
                }
                if let Some(form) = app.pdf_form_mut() {
                    form.saved = Some(path)
                }
                app.navigate(Page::Results, cx);
                app.flash("Protokol PDF je uložený.", cx);
            },
            cx,
        )
    }
    pub(in crate::desktop) fn pdf_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let Some(form) = self.pdf_form() else {
            return col();
        };
        let mut v = col().gap_4().child(intro(
            "Protokol PDF",
            "PDF obsahuje výsledky za celý výpočet a miesto na podpis. Každá mapa má vlastnú stranu s legendou.",
            p,
        ));
        if let Some(path) = self.collisions.first() {
            v=v.child(notice(format!("Tento súbor už existuje. Skontrolujte cestu a potvrďte prepísanie alebo ju zmeňte.\n{path}"),true,p));
        }
        if !self.current_result(cx) {
            v=v.child(notice("Protokol vychádza z posledného dokončeného výpočtu. Novšie zmeny vstupov v ňom nie sú zahrnuté.",true,p));
        }
        v = v.child(
            col().gap_2().child(label("Kam uložiť PDF")).child(
                row()
                    .gap_2()
                    .child(
                        div().min_w_0().flex_1().child(
                            Input::new(&form.path)
                                .id("pdf-path")
                                .aria_label("Kam uložiť PDF"),
                        ),
                    )
                    .child(
                        action("pdf-browse", Glyph::FolderOpen, "Vybrať súbor")
                            .outline()
                            .on_click(cx.listener(|a, _, w, cx| a.pdf_dialog(w, cx))),
                    ),
            ),
        );
        let mut options = panel(p).p_4().gap_3();
        if self
            .result
            .as_ref()
            .is_some_and(|r| !r.summary.overall_coverage.is_empty())
        {
            let mut list = row().gap_2().flex_wrap();
            for (i, (scope, name)) in [
                (CoverageExport::Both, "Oboje"),
                (CoverageExport::AnyNetwork, "Aspoň jedna sieť"),
                (CoverageExport::Operators, "Operátori"),
            ]
            .into_iter()
            .enumerate()
            {
                let b = Button::new(("pdf-scope", i))
                    .label(name)
                    .small()
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(f) = a.pdf_form_mut() {
                            f.scope = scope;
                        }
                        if a.pdf_form().is_some_and(|f| f.maps == MapChoice::Tables) {
                            a.default_pdf_layer(scope);
                        }
                        a.change(cx)
                    }));
                list = list.child(if scope == form.scope {
                    b.primary()
                } else {
                    b.outline()
                });
            }
            options = options
                .child(
                    row()
                        .gap_3()
                        .flex_wrap()
                        .child(label("Tabuľky pokrytia"))
                        .child(spring())
                        .child(list),
                )
                .child(rule(p));
        }
        if let Some(done) = self.result.as_ref().filter(|d| d.map.is_some()) {
            let coverage = !done.summary.overall_coverage.is_empty();
            let mut list = row().gap_2().flex_wrap();
            for (id, choice, name) in [
                (
                    "pdf-all-maps",
                    MapChoice::Tables,
                    if coverage {
                        "Podľa tabuliek"
                    } else {
                        "Všetky siete"
                    },
                ),
                ("pdf-current-map", MapChoice::Current, "Iba aktuálna mapa"),
                ("pdf-map", MapChoice::Off, "Bez máp"),
            ] {
                let button = Button::new(id).label(name).small().on_click(cx.listener(
                    move |a, _, _, cx| {
                        if let Some(f) = a.pdf_form_mut() {
                            f.maps = choice;
                        }
                        a.change(cx)
                    },
                ));
                list = list.child(if form.maps == choice {
                    button.primary()
                } else {
                    button.outline()
                });
            }
            options = options.child(
                row()
                    .gap_3()
                    .flex_wrap()
                    .child(label("Mapová príloha"))
                    .child(spring())
                    .child(list),
            );
            if let Some(maps) = self.pdf_maps(form, p) {
                let summary = maps.summary();
                let hint = if form.maps == MapChoice::Current {
                    maps.page(0).counts()
                } else if coverage && form.scope == CoverageExport::AnyNetwork {
                    "Za každú technológiu sa vloží spoločná mapa pokrytia.".into()
                } else if coverage && form.scope == CoverageExport::Both {
                    "Pre každú technológiu sa vložia mapy operátorov aj spoločná mapa.".into()
                } else {
                    "Každý operátor má pre každú technológiu samostatnú mapu.".into()
                };
                let layer = col()
                    .min_w_0()
                    .flex_1()
                    .gap_1()
                    .child(
                        label(summary.clone())
                            .id("pdf-map-count")
                            .role(Role::Group)
                            .aria_label(summary)
                            .test_support(),
                    )
                    .child(note(hint, p));
                let edit = self
                    .jump("pdf-edit-map", Glyph::Map, "Upraviť mapu", Page::Map, cx)
                    .outline()
                    .tooltip("Zmeniť výrez, priblíženie a vzhľad značiek pre všetky mapy v PDF");
                options = options.child(row().gap_3().child(layer).child(edit));
            }
        } else {
            options = options.child(note("Vo výsledkoch chýbajú body na mape. PDF bude obsahovať tabuľky a miesto na podpis.",p));
        }
        options = options.child(rule(p)).child(
            row()
                .gap_2()
                .child(
                    Switch::new("pdf-sources")
                        .checked(form.sources)
                        .color(p.accent)
                        .accessibility_label("Uviesť názvy súborov")
                        .on_change(cx.listener(|a, on: &bool, _, cx| {
                            if let Some(f) = a.pdf_form_mut() {
                                f.sources = *on
                            }
                            a.change(cx)
                        })),
                )
                .child(label("Uviesť názvy vstupných súborov bez ciest")),
        );
        let editor = |title: &'static str, f: &Field| {
            col()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(label(title))
                .child(Input::new(f).id(title).aria_label(title))
        };
        v.child(options).child(
            col()
                .gap_2()
                .child(section("Údaje do protokolu"))
                .child(note(
                    "Všetky polia sú voliteľné. Dátum vyhotovenia doplníme automaticky.",
                    p,
                ))
                .child(
                    row()
                        .gap_3()
                        .child(editor("Miesto merania", &form.location))
                        .child(editor("Termín merania", &form.measured)),
                )
                .child(
                    row()
                        .gap_3()
                        .child(editor("Organizácia", &form.organization))
                        .child(editor("Číslo protokolu", &form.reference)),
                )
                .child(editor("Vyhotovil / vyhotovila", &form.author)),
        )
    }
    pub(in crate::desktop) fn saved_pdf(&self, path: &str, p: Palette, cx: &Cx) -> Div {
        let file = path.to_owned();
        row()
            .gap_2()
            .p_3()
            .rounded(px(9.))
            .bg(p.tinted)
            .child(icon(Glyph::CircleCheck, 17., p.accent))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(label("Uložený protokol PDF"))
                    .child(note(file.clone(), p).truncate().text_ellipsis_middle()),
            )
            .child(
                Button::new("pdf-open")
                    .small()
                    .outline()
                    .label("Otvoriť PDF")
                    .on_click(move |_, _, cx| cx.open_with_system(Path::new(&file))),
            )
            .child(self.copy_button("pdf-copy", path.to_owned(), cx))
            .child(self.folder_button("pdf-folder", path.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_fields_validate_normalized_characters_and_supply_pdf_paths() {
        assert_eq!(
            protocol_field(0, " \n Prvý  \t úsek ").unwrap(),
            "Prvý úsek"
        );
        assert_eq!(protocol_field(2, &"ž".repeat(36)).unwrap(), "ž".repeat(36));
        let err = protocol_field(2, &"ž".repeat(37)).unwrap_err();
        assert!(err.to_string().contains("Číslo protokolu") && err.to_string().contains("36"));
        assert_eq!(
            protocol_field(5, "Cesta pri Mýte_zones").unwrap(),
            "Cesta pri Mýte_protokol.pdf"
        );
    }
}
