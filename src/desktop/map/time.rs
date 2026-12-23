//! Pick an exclusion on original, timestamped fixes. The map only supplies
//! the two instants. The normal interval editor and calculation own the cut.
use super::*;

mod overlay;
mod sidebar;
pub(super) use overlay::{Overlay, color};

struct ReturnView {
    stage: Stage,
    camera: Camera,
    inspect_raw: bool,
    raw: Option<Raw>,
}

// Visible row indices are valid only until the file/network filter changes.
// Keep distinct times at one GPS position for stops and repeated journeys.
struct Hits {
    times: Vec<(i64, usize)>,
    index: usize,
}

impl Hits {
    fn current(&self) -> (i64, usize) {
        self.times[self.index]
    }

    fn near(
        raw: &Raw,
        view: View,
        point: Screen,
        other: Option<i64>,
    ) -> Result<Option<Self>, &'static str> {
        let xy = view.world(point);
        let area = Extent { min: xy, max: xy }.pad(16. / view.scale);
        let mut nearest = 15_f32;
        let mut location = None;
        let mut times = Vec::new();
        raw.visit(area, |i, p| {
            let at = (p.east, p.north);
            let screen = view.screen(at);
            if !view.frame.contains(&screen) {
                return;
            }
            let distance = screen_distance(point, screen);
            if distance < nearest {
                nearest = distance;
                location = Some(at);
                times.clear();
            }
            if location == Some(at)
                && let Some(ms) = p.time
            {
                times.push((ms, i));
            }
        });
        if location.is_none() {
            return Ok(None);
        }
        if times.is_empty() {
            return Err(
                "Tento bod nemá platný čas. Vyberte iný bod alebo skontrolujte stĺpce Date a Time, prípadne UTC.",
            );
        }
        times.sort_unstable();
        times.dedup_by_key(|pair| pair.0);
        // Default to the nearest distinct pass. The arrows beside each
        // pin can still select any of the times, including the same instant.
        let index = other
            .and_then(|ms| {
                times
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (t, _))| (*t == ms, t.abs_diff(ms)))
                    .map(|(i, _)| i)
            })
            .unwrap_or(0);
        Ok(Some(Self { times, index }))
    }
}

#[derive(Default)]
pub(super) struct Selection {
    restore: Option<ReturnView>,
    replace: Option<usize>,
    ends: [Option<Hits>; 2],
    tunnel: Option<&'static str>,
    next: usize,
    problem: Option<&'static str>,
    count: usize,
}

impl Selection {
    pub fn starting(&self) -> bool {
        self.ends[0].is_none()
    }

    pub fn reset(&mut self) {
        self.tunnel = None;
        self.ends = [None, None];
        self.count = 0;
        self.next = 0;
        self.problem = None;
    }

    fn times(&self) -> Option<[i64; 2]> {
        Some([
            self.ends[0].as_ref()?.current().0,
            self.ends[1].as_ref()?.current().0,
        ])
    }

    pub fn focus(&self, raw: &Raw) -> Option<XY> {
        let hit = self.ends[self.next].as_ref().or(self.ends[0].as_ref())?;
        let (_, m) = raw.at(hit.current().1)?;
        Some((m.east, m.north))
    }

    fn update_bounds(&mut self, raw: &Raw) {
        let Some([a, b]) = self.times() else { return };
        // Count filtered rows only when a boundary changes. Several
        // samples can share one symbol, independently of the zoom level.
        self.count = raw.timed_rows(a.min(b), a.max(b));
        if a > b {
            self.ends.swap(0, 1);
            self.next = 1 - self.next;
        }
    }

    fn manual(&mut self) {
        if self.tunnel.take().is_some() {
            // Pin the opposite endpoint to the selected pass during manual edits.
            for hit in self.ends.iter_mut().flatten() {
                hit.times = vec![hit.current()];
                hit.index = 0;
            }
        }
    }

    fn suggest_pass(&mut self, raw: &Raw, tunnel: &'static tunnels::Tunnel) {
        let passes = tunnel.passes(raw);
        if passes.is_empty() {
            self.problem = Some(
                "Pri portáloch chýba dvojica susedných GPS bodov s časom z rovnakého súboru a siete. Vyberte oba body ručne.",
            );
            return;
        }
        self.ends = [0, 1].map(|side| {
            Some(Hits {
                times: passes.iter().map(|pass| pass[side]).collect(),
                index: 0,
            })
        });
        self.tunnel = Some(&tunnel.name);
        self.next = 1;
        self.problem = None;
        self.update_bounds(raw);
    }

    pub fn pick(
        &mut self,
        raw: &Raw,
        view: View,
        at: Screen,
        tunnel: Option<&'static tunnels::Tunnel>,
    ) {
        let other = self.ends[1 - self.next].as_ref().map(|h| h.current().0);
        match Hits::near(raw, view, at, other) {
            Ok(Some(h)) => {
                self.manual();
                self.problem = None;
                self.ends[self.next] = Some(h);
                self.update_bounds(raw);
                self.next = 1;
            }
            Ok(None) => {
                if let Some(tunnel) = tunnel {
                    self.suggest_pass(raw, tunnel);
                } else {
                    self.problem =
                        Some("Tu nie je bod merania. Kliknite na bod alebo si mapu priblížte.");
                }
            }
            Err(msg) => self.problem = Some(msg),
        }
    }

    pub fn step(&mut self, raw: &Raw, delta: isize) {
        if self.starting() {
            return;
        }
        let which = if self.ends[1].is_none() { 0 } else { self.next };
        for (i, end) in self.ends.iter_mut().enumerate() {
            if (self.tunnel.is_some() || i == which)
                && let Some(hit) = end
            {
                hit.index = hit
                    .index
                    .saturating_add_signed(delta)
                    .min(hit.times.len() - 1);
            }
        }
        self.problem = None;
        self.update_bounds(raw);
    }

    pub fn instruction(&self) -> &'static str {
        if self.tunnel.is_some() {
            return "Skontrolujte návrh výrezu";
        }
        match (self.next, self.times().is_some()) {
            (0, false) => "1. Kliknite na začiatok výrezu",
            (_, false) => "2. Kliknite na koniec výrezu",
            (0, true) => "Kliknutím zmeníte začiatok",
            _ => "Kliknutím zmeníte koniec",
        }
    }

    pub fn ready(&self) -> bool {
        self.times().is_some() && self.problem.is_none()
    }
}

impl Desktop {
    pub(in crate::desktop) fn pick_time_on_map(&mut self, replace: Option<usize>, cx: &mut Cx) {
        if self.locked() || self.loading || self.sources.is_empty() || self.map.cut.is_some() {
            return;
        }
        let restore = if self.page == Page::Map {
            Some(ReturnView {
                stage: self.map.stage,
                camera: self.map.camera,
                inspect_raw: self.map.inspect_raw,
                raw: self.map.raw.clone(),
            })
        } else {
            self.navigate(Page::Map, cx);
            None
        };
        self.map.cut = Some(Selection {
            restore,
            replace,
            ..Default::default()
        });
        self.map.stage = Stage::Raw;
        self.map.inspect_raw = true;
        self.map.drag = None;
        self.focus_page = true;
        self.load_map_inputs(cx);
        if !self.map.camera.moved && self.map.raw.is_some() {
            self.fit_map();
        }
        cx.notify();
    }

    pub(super) fn cancel_time_pick(&mut self, cx: &mut Cx) -> bool {
        let Some(before) = self.map.cut.take().and_then(|v| v.restore) else {
            return false;
        };
        self.map.stage = before.stage;
        self.map.inspect_raw = before.inspect_raw;
        self.map.camera = before.camera;
        self.map.drag = None;
        if let Some(raw) = before.raw {
            self.map.raw = Some(raw);
        }
        cx.notify();
        true
    }

    pub(super) fn use_time_pick(&mut self, w: &mut Window, cx: &mut Cx) {
        let inputs = self.map_inputs(cx);
        let loading = self.loading;
        let Some(cut) = self.map.cut.as_mut().filter(|c| c.ready()) else {
            return;
        };
        let replace = cut.replace;
        let Some([start, end]) = cut.times() else {
            return;
        };
        let version = self.map.raw.as_ref().and_then(|r| r.csv_version.as_ref());
        if loading
            || self.map.inputs.as_ref() != Some(&inputs)
            || version.is_none()
            || version != inputs.csv_version().as_ref()
        {
            cut.reset();
            cut.problem = Some(
                "Meranie sa zmenilo alebo je nedostupné. Obnovte merania a vyberte body znova.",
            );
            cx.notify();
            return;
        }
        let (Ok([a, b]), Ok([c, d])) = (interval_fields(start), interval_fields(end)) else {
            cut.problem = Some("Čas bodu je mimo platného rozsahu. Vyberte iný bod.");
            cx.notify();
            return;
        };
        let window = TimeWindow {
            start: format!("{a} {b}"),
            end: format!("{c} {d}"),
        };
        if window.validate().is_err() {
            cut.problem =
                Some("Nepodarilo sa overiť dátumy merania. Skontrolujte dátum a čas v meraní.");
            cx.notify();
            return;
        }
        let existing = replace.or_else(|| {
            self.timings
                .iter()
                .position(|t| t.applied(cx) == Some(&window))
        });
        self.fill_picked_interval(existing, [a, b, c, d], Some(window), w, cx);
    }

    /// The segment tool prepares a draft for review. The point picker
    /// already has an explicit confirmation button on the map.
    pub(super) fn fill_picked_interval(
        &mut self,
        existing: Option<usize>,
        fields: [String; 4],
        approved: Option<TimeWindow>,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        let index = existing.unwrap_or_else(|| {
            self.add_interval(w, cx);
            self.timings.len() - 1
        });
        let Some(interval) = self.timings.get_mut(index) else {
            return;
        };
        for (f, v) in interval.fields.iter().zip(fields) {
            f.update(cx, |input, cx| input.set_value(v, w, cx));
        }
        let confirmed = approved.is_some();
        interval.confirmed = approved;
        self.pause_intervals = false;
        self.coverage.cut_start = None;
        self.change(cx);
        self.navigate(Page::Time, cx);
        self.flash(
            if confirmed {
                "Výrez je aktívny. Prejaví sa pri ďalšom výpočte."
            } else {
                "Skontrolujte časy a potvrďte interval."
            },
            cx,
        );
    }
}
