//! Offline, printable protocols. Reuse the desktop map renderer without
//! capturing any window chrome, other applications, or local file paths.
mod paper;
use super::*;
use engine::{CoverageExport, blood};
use layout::*;
#[cfg(not(target_os = "wasi"))]
pub(super) use paper::swatch;
pub(super) use paper::{Fonts, fill, rounded};
use results::Plan;
#[cfg(not(target_os = "wasi"))]
mod form;
#[cfg(not(target_os = "wasi"))]
pub(super) use form::Form;
mod layout;
mod results;
mod sources;

#[derive(Default, Clone)]
#[cfg_attr(target_os = "wasi", derive(serde::Deserialize), serde(default))]
struct Info {
    organization: String,
    author: String,
    reference: String,
    location: String,
    measured: String,
    issued: String,
    sources: bool,
    scope: CoverageExport,
}

struct Report {
    info: Info,
    config: Config,
    summary: Summary,
    maps: Option<map::PrintMaps>,
}

#[cfg(target_os = "wasi")]
pub(crate) fn from_browser(
    config: &Config,
    summary: &Summary,
    opts: &serde_json::Value,
    progress: &engine::ActivityListener,
) -> Result<Vec<u8>> {
    let maps: map::PrintMaps = serde_json::from_value(opts["maps"].clone())?;
    Report {
        info: serde_json::from_value(opts["info"].clone())?,
        config: config.clone(),
        summary: summary.clone(),
        maps: (maps.len() > 0).then_some(maps),
    }
    .build(progress, &Default::default())
}

impl Report {
    fn build(
        &self,
        progress: &engine::ActivityListener,
        stop: &engine::Cancellation,
    ) -> Result<Vec<u8>> {
        ensure!(!stop.is_cancelled(), "Spracovanie bolo zrušené.");
        progress(engine::Activity::Phase("Pripravujem výsledky pre PDF", 5));
        let book = self.layout()?;
        book.finish(self.maps.as_ref(), progress, stop)
    }
}
