//! Offline, printable protocols. Reuse the desktop map renderer without
//! capturing any window chrome, other applications, or local file paths.
mod paper;
use super::*;
use engine::{CoverageExport, CoverageTotals};
use layout::*;
pub(super) use paper::{Fonts, fill, rounded, swatch};
mod form;
pub(super) use form::Form;
mod layout;
mod results;
mod sources;

#[derive(Default, Clone)]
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
    map: Option<map::Snapshot>,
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
        book.finish(self.map.as_ref(), progress, stop)
    }

    fn layout(&self) -> Result<Book<'_>> {
        let mut book = Book::new(&self.info)?;
        self.results(&mut book);
        if self.info.sources {
            self.sources(&mut book);
        }
        if let Some(view) = &self.map {
            book.map(view);
        }
        Ok(book)
    }
    fn segmented(&self) -> bool {
        self.config.zone_mode == "segments"
            && !matches!(self.config.task(), Mode::Area | Mode::Points)
    }
    fn unit(&self) -> &'static str {
        match self.config.task() {
            Mode::Points => "Stanovištia",
            _ if self.segmented() => "Úseky",
            _ => "Zóny",
        }
    }
    fn filters(&self) -> bool {
        self.config
            .filter_paths
            .as_ref()
            .is_some_and(|s| !s.is_empty())
    }
    fn title(&self) -> &'static str {
        match self.config.task() {
            Mode::Area => "Pokrytie obce alebo územia",
            Mode::Points => "Pokrytie stanovíšť",
            Mode::Coverage if self.segmented() => "Pokrytie trasy",
            Mode::Coverage => "Pokrytie v štvorcovej sieti",
            Mode::Zones => "Vyhodnotenie signálu podľa operátora",
            Mode::Frequencies => "Kontrola frekvencií LTE a 5G",
        }
    }
}
