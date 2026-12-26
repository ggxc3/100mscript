//! The checkboxes refer to the finished CSV headers, including calculated
//! fields. Re-saving is safe even if the original drive has been detached.
use super::*;
use engine::{CoverageExport, CsvHeader};
use gpui_kit::component::scroll::ScrollableElement;

#[derive(Default)]
pub(super) struct Selection {
    headers: [CsvHeader; 2],
    signals: Vec<String>,
    scope: CoverageExport,
    pub(super) suggested: Option<CoverageExport>,
    manual: bool,
    hidden: [HashSet<String>; 2],
    basic: [bool; 2],
    open: Option<usize>,
}
impl Selection {
    pub fn new(headers: [CsvHeader; 2], signals: &[String]) -> Self {
        Self {
            headers,
            signals: signals.to_vec(),
            ..Default::default()
        }
    }

    fn columns(&self, i: usize) -> &[String] {
        self.headers[i].columns(self.scope)
    }

    fn selected(&self, i: usize) -> usize {
        self.columns(i)
            .iter()
            .filter(|s| !self.hidden[i].contains(*s))
            .count()
    }

    pub fn valid(&self) -> bool {
        (0..2).all(|i| self.columns(i).is_empty() || self.selected(i) > 0)
    }

    pub fn apply(&self, c: &mut Config) {
        c.coverage_export = self.scope;
        let [a, b] = [0, 1].map(|i| {
            let cols = self.columns(i);
            (self.selected(i) < cols.len()).then(|| {
                cols.iter()
                    .filter(|s| !self.hidden[i].contains(*s))
                    .cloned()
                    .collect()
            })
        });
        if c.task() == Mode::Frequencies {
            c.output_columns.frequencies_5g = a;
            c.output_columns.frequencies_lte = b;
        } else {
            c.output_columns.zones = a;
            c.output_columns.stats = b;
        }
    }

    // A map view suggests a preset when opening Export. Keep an explicit
    // export choice for this calculation, even when exploring other layers.
    pub fn prepare_export(&mut self) {
        if !self.manual {
            self.change_scope(self.suggested.unwrap_or_default());
        }
    }

    pub fn save_label(&self) -> &'static str {
        match self.scope {
            CoverageExport::Operators => "Uložiť CSV po operátoroch",
            CoverageExport::AnyNetwork => "Uložiť CSV s najlepšou sieťou",
            CoverageExport::Both => "Uložiť obe hodnotenia",
        }
    }

    fn change_scope(&mut self, scope: CoverageExport) {
        if self.scope == scope {
            return;
        }
        self.scope = scope;
        for i in 0..2 {
            if self.basic[i] {
                self.quick(i, 1);
            }
        }
    }

    fn quick(&mut self, i: usize, action: usize) {
        let cols = self.columns(i);
        let essential = |name: &str| {
            let key = engine::token(&searchable(name));
            if i == 0 && !self.signals.is_empty() {
                if self.signals.iter().any(|k| k == name) {
                    return true;
                }
                if key.ends_with("rsrp") || key.ends_with("sinr") {
                    return false;
                }
            }
            if i == 1
                && self.scope == CoverageExport::AnyNetwork
                && matches!(key.as_str(), "mcc" | "mnc")
            {
                return false;
            }
            matches!(
                key.as_str(),
                "id" | "zona"
                    | "usek"
                    | "technology"
                    | "mcc"
                    | "mnc"
                    | "scope"
                    | "latitude"
                    | "longitude"
                    | "lat"
                    | "lon"
                    | "pocetobyv"
                    | "kodobec"
                    | "frequency"
                    | "pci"
                    | "gsmdbm"
                    | "generated"
                    | "frekvenciahz"
                    | "technologia"
                    | "zonalatitude"
                    | "zonalongitude"
                    | "useklatitude"
                    | "useklongitude"
                    | "networksmeasured"
                    | "operatorsedi"
                    | "operatorsedibw"
                    | "outside"
                    | "inside"
                    | "zones"
                    | "missing"
                    | "outsidepercent"
                    | "insidepercent"
                    | "residents"
                    | "residentsoutsidepercent"
                    | "residentsinsidepercent"
                    | "networksoutside"
                    | "networksinside"
            ) || name.starts_with("RSRP ")
                || key.ends_with("rsrp")
                || key.ends_with("sinr") && key != "usesinr"
        };
        let hide = cols
            .iter()
            .filter(|s| match action {
                0 => false,
                1 => !essential(s),
                _ => true,
            })
            .cloned()
            .collect();
        self.hidden[i] = hide;
        self.basic[i] = action == 1;
    }
}

impl Desktop {
    fn edit_csv(&mut self, change: impl FnOnce(&mut Selection), cx: &mut Cx) {
        if let Some(done) = &mut self.result {
            change(&mut done.csv);
            self.collisions.clear();
            self.error = None;
            cx.notify();
        }
    }

    pub(super) fn csv_scope(&self, done: &Finished, p: Palette, cx: &Cx) -> Div {
        let mut buttons = row().gap_2().flex_wrap();
        for (i, (scope, name)) in [
            (CoverageExport::Operators, "Operátori samostatne"),
            (CoverageExport::AnyNetwork, "Najlepší operátor"),
            (CoverageExport::Both, "Obe možnosti"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = Button::new(("csv-scope", i))
                .label(name)
                .flex_1()
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.edit_csv(
                        |s| {
                            s.manual = scope != s.suggested.unwrap_or_default();
                            s.change_scope(scope);
                        },
                        cx,
                    )
                }));
            buttons = buttons.child(if done.csv.scope == scope {
                b.primary()
            } else {
                b.outline()
            });
        }
        let hint = match done.csv.scope {
            CoverageExport::Operators => {
                "Uložia sa všetci operátori v pôvodnom formáte. Každý má vlastné riadky v podrobnom CSV aj v súhrne."
            }
            CoverageExport::AnyNetwork => {
                if done.task() == Mode::Points {
                    "Za každé stanovište a technológiu sa uloží celý riadok jednej siete. Rozhoduje pokrytie vonku a vnútri, pri zhode sila signálu."
                } else if done.segmented() {
                    "Za každý úsek a technológiu sa uloží celý riadok jednej siete. Rozhoduje pokrytie vonku a vnútri, pri zhode sila signálu."
                } else {
                    "Za každú zónu a technológiu sa uloží celý riadok jednej siete. Rozhoduje pokrytie vonku a vnútri, pri zhode sila signálu."
                }
            }
            CoverageExport::Both => {
                "Najlepší riadok sa v súbore objaví aj medzi samostatnými operátormi. Rozlíšite ich podľa stĺpca Scope. Obyvateľov nesčítavajte dvakrát."
            }
        };
        let (rows, _) = done.summary.coverage_csv_counts(done.csv.scope);
        let mut origin = row().gap_2().flex_wrap();
        if done.csv.manual {
            origin = origin
                .child(note("Ručný výber zostane aj pri zmene mapy.", p))
                .child(
                    Button::new("csv-auto")
                        .small()
                        .ghost()
                        .label(if done.csv.suggested.is_some() {
                            "Použiť návrh podľa mapy"
                        } else {
                            "Obnoviť predvoľbu"
                        })
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.edit_csv(
                                |s| {
                                    s.manual = false;
                                    s.prepare_export();
                                },
                                cx,
                            )
                        })),
                );
        } else if let Some(scope) = done.csv.suggested {
            origin = origin.child(icon(Glyph::Map, 15., p.accent)).child(note(
                if scope == CoverageExport::AnyNetwork {
                    "Predvolené podľa mapy · Aspoň jedna sieť"
                } else {
                    "Predvolené podľa mapy · Zobrazená jedna sieť"
                },
                p,
            ));
        }
        panel(p)
            .p(px(if self.compact { 9. } else { 12. }))
            .gap(px(if self.compact { 6. } else { 8. }))
            .child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(label("Ako zoskupiť výsledky v oboch CSV?"))
                    .child(spring())
                    .child(tag(
                        format!("Riadky v podrobnom CSV · {}", count(rows)),
                        true,
                        p,
                    )),
            )
            .child(buttons)
            .child(note(hint, p))
            .when(done.csv.manual || done.csv.suggested.is_some(), |v| {
                v.child(origin)
            })
    }

    pub(super) fn csv_selection(&self, done: &Finished, i: usize, p: Palette, cx: &Cx) -> Div {
        let file = &done.csv;
        let columns = file.columns(i);
        if columns.is_empty() {
            return note("Súbor neobsahuje stĺpce ani výsledné riadky.", p);
        }
        let n = file.selected(i);
        let open = file.open == Some(i);
        let mut box_ = panel(p).p_3().gap_2().child(
            row()
                .gap_2()
                .child(icon(Glyph::TableProperties, 16., p.accent))
                .child(label(format!("Stĺpce v CSV · {n} z {}", columns.len())))
                .child(spring())
                .child(
                    Button::new(("csv-columns", i))
                        .small()
                        .outline()
                        .label(if open {
                            "Zavrieť výber"
                        } else {
                            "Vybrať stĺpce"
                        })
                        .on_click(cx.listener(move |a, _, w, cx| {
                            a.csv_search.update(cx, |v, cx| v.set_value("", w, cx));
                            a.edit_csv(|s| s.open = (!open).then_some(i), cx);
                        })),
                ),
        );
        if n == 0 {
            box_ = box_.child(
                note("Vyberte aspoň jeden stĺpec, aby sa dal súbor uložiť.", p).text_color(p.error),
            );
        } else if file.scope == CoverageExport::Both && file.hidden[i].contains("Scope") {
            box_ = box_.child(
                note(
                    "Ponechajte stĺpec Scope, aby ste rozlíšili najlepšiu sieť od samostatných riadkov operátorov.",
                    p,
                )
                .text_color(p.warn),
            );
        }
        if !open {
            return box_;
        }
        if i == 0 && !file.signals.is_empty() {
            box_ = box_.child(note(
                format!("Zvolené stĺpce signálu · {}", file.signals.join(", ")),
                p,
            ));
        }
        let mut actions = row().gap_1().flex_wrap();
        for (k, name) in ["Všetky", "Základné", "Žiadne"].into_iter().enumerate() {
            actions = actions.child(
                Button::new(("csv-quick", k))
                    .small()
                    .outline()
                    .label(name)
                    .on_click(cx.listener(move |a, _, _, cx| a.edit_csv(|s| s.quick(i, k), cx))),
            );
        }
        let filter = searchable(&value(&self.csv_search, cx));
        let mut list = col().gap_1();
        let mut ids = Vec::new();
        for (j, key) in columns.iter().enumerate() {
            if filter.is_empty() || searchable(&display_column(key, j)).contains(&filter) {
                ids.push(j);
            }
        }
        if ids.is_empty() {
            list = list.child(note("Nenašiel sa žiadny stĺpec. Skúste kratší názov.", p));
        }
        for chunk in ids.chunks(2) {
            let mut line = row().gap_2().flex_shrink_0();
            for &j in chunk {
                let key = columns[j].clone();
                let checked = !file.hidden[i].contains(&key);
                let name = display_column(&key, j);
                line = line.child(
                    div().flex_1().min_w_0().py_1().child(
                        Checkbox::new(("csv-field", j))
                            .label(name.clone())
                            .accessibility_label(name.clone())
                            .tooltip(name)
                            .checked(checked)
                            .on_change(cx.listener(move |a, b: &bool, _, cx| {
                                a.edit_csv(
                                    |s| {
                                        s.basic[i] = false;
                                        if *b {
                                            s.hidden[i].remove(&key);
                                        } else {
                                            s.hidden[i].insert(key.clone());
                                        }
                                    },
                                    cx,
                                )
                            })),
                    ),
                );
            }
            list = list.child(line);
        }
        box_.child(note(
            "Do CSV sa uložia iba zaškrtnuté stĺpce s pôvodnými názvami. Výpočet a mapa ostanú rovnaké.",
            p,
        ))
        .child(
            row()
                .gap_2()
                .child(
                    div().min_w_0().flex_1().child(
                        Input::new(&self.csv_search)
                            .id("csv-search")
                            .aria_label("Nájsť stĺpec"),
                    ),
                )
                .child(actions),
        )
        .child(
            div()
                .id(("csv-list", i))
                .max_h(px(246.))
                .child(list)
                .overflow_y_scrollbar(),
        )
    }
}

// Preserve the exact CSV heading as the identifier. Helper text exists
// only in the picker and is also searchable without Slovak diacritics.
fn display_column(name: &str, index: usize) -> String {
    if name.is_empty() {
        return format!("Stĺpec č. {}", index + 1);
    }
    let help = match engine::token(&searchable(name)).as_str() {
        "id" => "číslo miesta",
        "zona" => "označenie zóny",
        "usek" => "číslo úseku",
        "zonalatitude" | "useklatitude" => "zemepisná šírka stredu",
        "zonalongitude" | "useklongitude" => "zemepisná dĺžka stredu",
        "riadkyvzone" => "počet riadkov v zóne",
        "frekvencievzone" => "frekvencie v zóne",
        "ostatnepci" => "ďalšie bunky na frekvencii",
        "technology" | "technologia" => "technológia siete",
        "mcc" => "kód krajiny",
        "mnc" => "kód operátora",
        "scope" => "druh výsledku",
        "xsjtsk" | "ysjtsk" => "súradnica pre QGIS",
        "latitude" | "lat" => "zemepisná šírka",
        "longitude" | "lon" | "lng" => "zemepisná dĺžka",
        "pci" => "identifikátor bunky",
        "frequency" => "frekvencia",
        "frekvenciahz" => "frekvencia v Hz",
        "channel" | "nrarfcn" | "earfcn" | "arfcn" => "číslo kanála",
        k if k.ends_with("rsrp") => "výkon signálu",
        k if k.ends_with("sinr") && k != "usesinr" => "kvalita signálu",
        "5gnr" => "indikácia NR",
        "samples" | "pocetmerani" => "počet meraní",
        "generated" => "bez vlastného merania",
        "outside" => "pokryté vonku",
        "inside" => "pokryté vnútri",
        "lteoutside" => "potvrdenie LTE vonku",
        "lteinside" => "potvrdenie LTE vnútri",
        "nrfromlteoutside" => "indikácia NR vonku",
        "nrfromlteinside" => "indikácia NR vnútri",
        "date" => "dátum",
        "time" => "čas",
        "source" | "zdrojovysubor" => "zdrojový súbor",
        "row" | "originalexcelrow" => "pôvodný riadok",
        "powercolumn" => "zdroj výkonu",
        "sinrcolumn" => "zdroj kvality",
        "powerthreshold" => "prah výkonu",
        "sinrthreshold" => "prah kvality",
        "antennadb" => "korekcia antény",
        "buildingdb" => "útlm budovy",
        "usesinr" => "kontrola kvality",
        "pocetobyv" | "residents" => "počet obyvateľov",
        "kodobec" => "kód obce",
        "networksmeasured" => "merané siete",
        "networksoutside" => "vyhovujúce siete vonku",
        "networksinside" => "vyhovujúce siete vnútri",
        "zones" => "hodnotené miesta",
        "missing" => "bez merania",
        "outsideuncovered" => "nepokryté vonku",
        "insideuncovered" => "nepokryté vnútri",
        "outsidepercent" => "pokrytie vonku v %",
        "insidepercent" => "pokrytie vnútri v %",
        "residentsoutside" => "obyvatelia pokrytí vonku",
        "residentsinside" => "obyvatelia pokrytí vnútri",
        "residentsoutsideuncovered" => "nepokrytí vonku",
        "residentsinsideuncovered" => "nepokrytí vnútri",
        "residentsoutsidepercent" => "obyvatelia vonku v %",
        "residentsinsidepercent" => "obyvatelia vnútri v %",
        "operatorsedi" => "zhoda stredu pásma",
        "operatorsedibw" => "zhoda celého pásma",
        "route" => "číslo trasy",
        "routesegment" => "úsek na trase",
        _ => return name.to_owned(),
    };
    format!("{name}  ·  {help}")
}

fn searchable(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'ä' => 'a',
            'č' => 'c',
            'ď' => 'd',
            'é' => 'e',
            'í' => 'i',
            'ľ' | 'ĺ' => 'l',
            'ň' => 'n',
            'ó' | 'ô' => 'o',
            'ŕ' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            other => other,
        })
        .collect()
}
