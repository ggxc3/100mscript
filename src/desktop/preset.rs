//! A single opt-in shortcut for the next measurement. Store only the
//! explicitly listed parameters, never a Config with paths, source columns,
//! time cuts, custom rules, municipality or job data.
use super::*;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preset {
    #[serde(default)]
    flow: Flow,
    #[serde(default)]
    db: bool,
    task: Mode,
    technology: Technology,
    zone: usize,
    size_m: f64,
    radius_m: f64,
    power: f64,
    quality: Option<f64>,
    antenna: f64,
    building: f64,
    bandwidth: [f64; 2],
}

impl Preset {
    fn new(c: &Config) -> Self {
        let o = &c.coverage;
        Self {
            flow: Flow::from_config(c),
            db: o.db,
            task: c.task(),
            technology: o.technology,
            zone: match c.zone_mode.as_str() {
                "center" => 1,
                "original" => 2,
                _ => 0,
            },
            size_m: c.zone_size_m,
            radius_m: o.radius_m,
            power: c.rsrp_threshold,
            quality: (!c.task().is_coverage() || o.use_sinr).then_some(c.sinr_threshold),
            antenna: o.antenna_db,
            building: o.building_db,
            bandwidth: [c.frequency_lte_bv_mhz, c.frequency_5g_bv_mhz],
        }
    }

    fn caption(&self) -> String {
        let name = self.flow.label(self.task);
        if self.task == Mode::Frequencies {
            return format!(
                "{name} · BW LTE {} MHz a 5G {} MHz",
                decimal(self.bandwidth[0]),
                decimal(self.bandwidth[1])
            );
        }
        let mut text = name.to_string();
        if self.db {
            text.push_str(" DB");
        }
        if self.task.is_coverage() {
            text.push_str(&format!(" · {}", self.technology.label()));
        }
        text.push_str(&format!(" · {} dBm", decimal(self.power)));
        if let Some(q) = self.quality {
            text.push_str(&format!(" · {} dB", decimal(q)));
        } else if self.technology != Technology::Gsm {
            text.push_str(" · bez kontroly SINR");
        }
        text
    }

    fn apply(&self, app: &mut Desktop, w: &mut Window, cx: &mut Cx) {
        app.activate(self.flow, w, cx);
        let mut set = |f: &Field, n: f64| {
            f.update(cx, |v, cx| {
                v.set_value(n.to_string().replace('.', ","), w, cx)
            });
        };
        if !matches!(self.task, Mode::Area | Mode::Points) {
            app.zone = self.zone;
            set(&app.form.size, self.size_m);
        }
        match self.task {
            Mode::Frequencies => {
                for (field, n) in app.form.bandwidth.iter().zip(self.bandwidth) {
                    set(field, n);
                }
            }
            Mode::Zones => {
                set(&app.form.rsrp, self.power);
                if let Some(q) = self.quality {
                    set(&app.form.sinr, q);
                }
            }
            _ => {
                let f = &mut app.coverage;
                f.db = self.db;
                f.technology = self.technology;
                f.manual_tech = true;
                f.use_sinr = self.quality.is_some() || self.technology == Technology::Gsm;
                set(&f.power[self.technology as usize], self.power);
                if let Some(q) = self.quality {
                    set(&f.quality[self.technology as usize], q);
                }
                set(&f.antenna, self.antenna);
                set(&f.building, self.building);
                if self.task == Mode::Points {
                    set(&f.radius, self.radius_m);
                }
            }
        }
        if self.flow == Flow::Measurements {
            app.choose(self.task, w, cx);
        } else {
            app.choose_report(self.flow, w, cx);
        }
        app.flash(
            "Parametre sú načítané. Pri nových meraniach overte stĺpce a filtre.",
            cx,
        );
    }
}

#[derive(Default)]
pub(super) struct Store {
    path: Option<PathBuf>,
    saved: Option<Preset>,
}

impl Store {
    pub(super) fn local() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let base = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            std::env::home_dir().map(|p| p.join("Library/Application Support"))
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::home_dir().map(|p| p.join(".config")))
        };
        base.filter(|p| p.is_absolute())
            .map(|p| Self::load(p.join("100mscript/parametre-v1.json")))
            .unwrap_or_default()
    }

    pub(super) fn load(path: PathBuf) -> Self {
        let saved = fs::metadata(&path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= 4096)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|bytes| serde_json::from_slice::<Preset>(&bytes).ok())
            .filter(|s| {
                (s.flow == Flow::Measurements
                    || (s.flow.default_task() == s.task && s.technology != Technology::Gsm))
                    && s.zone < 3
                    && s.size_m > 0.
                    && (s.task != Mode::Points || s.radius_m > 0.)
                    && s.bandwidth.iter().all(|n| *n >= 0.)
            });
        Self {
            path: Some(path),
            saved,
        }
    }

    fn update(&mut self, next: Option<Preset>) -> Result<()> {
        let path = self.path.as_ref().context("Chýba priečinok používateľa.")?;
        if let Some(preset) = &next {
            let folder = path.parent().context("Chýba priečinok nastavení.")?;
            fs::create_dir_all(folder)?;
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            serde_json::to_writer(&mut file, preset)?;
            file.persist(path)?;
        } else if let Err(e) = fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(e.into());
        }
        self.saved = next;
        Ok(())
    }
}

impl Desktop {
    fn remember(&mut self, next: Option<Preset>, cx: &mut Cx) {
        let message = if next.is_some() {
            "Parametre nájdete na úvodnej obrazovke aj po zatvorení."
        } else {
            "Zapamätané parametre sú odstránené."
        };
        match self.preset.update(next) {
            Ok(()) => self.flash(message, cx),
            Err(e) => {
                self.fail(format!(
                    "Parametre sa nepodarilo zmeniť. {e:#} Výsledky ostali nezmenené."
                ));
                cx.notify();
            }
        }
    }

    pub(super) fn offer_preset(&self, page: Div, cx: &Cx) -> Div {
        let Some(preset) = self.preset.saved.clone() else {
            return page;
        };
        if self.workspaces().any(|a| {
            !a.sources.is_empty()
                || !a.coverage.protected(cx).is_empty()
                || a.checked.is_some()
                || a.result.is_some()
        }) {
            return page;
        }
        let p = Palette::new(cx);
        page.child(
            row()
                .gap_2()
                .rounded(px(11.))
                .bg(p.tinted)
                .p_3()
                .child(
                    col()
                        .flex_1()
                        .gap_1()
                        .child(note("Zapamätané parametre", p))
                        .child(label(preset.caption())),
                )
                .child(
                    action("preset-apply", Glyph::RotateCcw, "Použiť parametre")
                        .outline()
                        .on_click(cx.listener(move |a, _, w, cx| preset.apply(a, w, cx))),
                )
                .child(
                    tool("preset-clear", Glyph::Trash, "Zabudnúť parametre")
                        .on_click(cx.listener(|a, _, _, cx| a.remember(None, cx))),
                ),
        )
    }

    pub(super) fn preset_control(&self, c: &Config, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let preset = Preset::new(c);
        let active = self.preset.saved.as_ref() == Some(&preset);
        let label_text = if active {
            "Zabudnúť parametre"
        } else if self.preset.saved.is_some() {
            "Nahradiť zapamätané parametre"
        } else {
            "Zapamätať parametre"
        };
        let details = match c.task() {
            Mode::Frequencies => "Typ zón, veľkosť a obe šírky pásma.",
            Mode::Zones => "Typ zón, veľkosť a prahy signálu.",
            Mode::Area if preset.flow == Flow::AreaReport => {
                "Typ protokolu, technológia, hlavné prahy a obe korekcie."
            }
            Mode::Area => "Technológia, hlavné prahy a obe korekcie.",
            Mode::Coverage => "Technológia, hlavné prahy, korekcie, typ a veľkosť zón.",
            Mode::Points => "Technológia, hlavné prahy, korekcie a polomer.",
        };
        row()
            .gap_3()
            .child(
                col()
                    .flex_1()
                    .gap_1()
                    .child(label("Pri ďalšom spustení"))
                    .child(note(
                        format!("{details} Merania, cesty, stĺpce a filtre sa neukladajú."),
                        p,
                    )),
            )
            .child(
                action(
                    "preset-save",
                    if active {
                        Glyph::Trash
                    } else {
                        Glyph::RotateCcw
                    },
                    label_text,
                )
                .outline()
                .on_click(
                    cx.listener(move |a, _, _, cx| {
                        a.remember((!active).then(|| preset.clone()), cx)
                    }),
                ),
            )
    }
}
