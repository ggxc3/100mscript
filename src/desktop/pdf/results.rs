//! Borrow the completed job in a compact, target-independent representation.
//! The planner owns the report rules, layout and Slovak captions. No CSV or
//! workbook is opened again to print a report.
use super::*;
use blood::{PdfFile, PdfKey, PdfLegacy, PdfMap, PdfRequest, PdfStation, Totals};

#[derive(Default)]
pub(super) struct Plan {
    data: String,
    ends: Vec<u64>,
    keys: Vec<PdfKey>,
    totals: Vec<Totals>,
    stations: Vec<PdfStation>,
    stats: Vec<PdfLegacy>,
    pub(super) files: Vec<PdfFile>,
}
impl Plan {
    pub(super) fn push(&mut self, text: &str) -> u64 {
        let key = self.ends.len();
        self.data.push_str(text);
        self.ends.push(self.data.len() as u64);
        key as u64
    }

    fn new(info: &Info, code: &str) -> Self {
        let mut plan = Plan::default();
        for field in [
            info.organization.as_str(),
            &info.author,
            &info.reference,
            &info.location,
            &info.measured,
            &info.issued,
            env!("CARGO_PKG_VERSION"),
            code,
        ] {
            plan.push(field);
        }
        plan
    }

    fn total(&mut self, kind: u8, mcc: u16, mnc: u16, code: &str, t: &engine::CoverageTotals) {
        let technology = self.push(&t.technology);
        let code = self.push(code);
        self.keys.push(PdfKey {
            kind,
            technology,
            code,
            mcc,
            mnc,
        });
        self.totals.push(t.into());
    }

    fn results(&mut self, s: &Summary) {
        for stat in &s.coverage_stats {
            self.total(0, stat.mcc, stat.mnc, "", &stat.totals);
        }
        for t in &s.overall_coverage {
            self.total(1, 0, 0, "", t);
        }
        for town in &s.municipal_coverage {
            self.total(2, 0, 0, &town.code, &town.totals);
        }
        for row in &s.workbook_rows {
            if let engine::WorkbookRow::Station {
                station,
                network,
                measured,
                power,
                quality,
                mhz,
                nr,
                ..
            } = row
            {
                self.stations.push(PdfStation {
                    station: *station as u64,
                    power: *power,
                    quality: quality.unwrap_or(f64::NAN),
                    mhz: *mhz,
                    mcc: network.0,
                    mnc: network.1,
                    measured: (*measured).into(),
                    nr: nr.map_or(2, u8::from),
                });
            }
        }
        for stat in &s.operator_stats {
            let first = self.push(&stat.mcc);
            let second = self.push(&stat.mnc);
            self.stats.push(PdfLegacy {
                first,
                second,
                good: stat.good as u64,
                other: stat.bad as u64,
                ..Default::default()
            });
        }
        for stat in &s.frequency_stats {
            let first = self.push(&stat.technology);
            self.stats.push(PdfLegacy {
                first,
                rows: stat.rows as u64,
                good: stat.matching as u64,
                other: stat.matching_bw as u64,
                frequency: 1,
                ..Default::default()
            });
        }
    }

    pub(super) fn map(book: &Book<'_>, view: &map::Snapshot, m: PdfMap) -> Result<Sheet> {
        let mut plan = Self::new(book.info, "");
        plan.push(view.title());
        plan.push(&view.description());
        plan.push(&view.counts());
        let widths = book.fonts.glyphs(&plan.data);
        let mut pages = compose(32, plan.data.len() + 1024, |size, points, bytes| {
            blood::pdf_map(
                &book.request,
                &m,
                plan.data.as_bytes(),
                &plan.ends,
                &widths,
                size,
                points,
                bytes,
            );
        })?;
        pages.pop().context("Chýba mapová príloha.")
    }
}

impl Report {
    pub(super) fn layout(&self) -> Result<Book<'_>> {
        let fonts = Fonts::new()?;
        let config = &self.config;
        let s = &self.summary;
        let info = &self.info;
        let request = PdfRequest {
            zones: s.exported_zones as u64,
            operators: s.unique_operators as u64,
            rows: s.exported_rows as u64,
            maps: self.maps.as_ref().map_or(0, map::PrintMaps::len) as u64,
            em: fonts.em(),
            mode: match config.task() {
                Mode::Zones => 0,
                Mode::Frequencies => 1,
                Mode::Coverage => 2,
                Mode::Area => 3,
                Mode::Points => 4,
            },
            segments: (config.zone_mode == "segments").into(),
            tech: match config.coverage.technology {
                engine::Technology::Gsm => 0,
                engine::Technology::Lte => 1,
                engine::Technology::Sa => 2,
                engine::Technology::Nsa => 3,
            },
            scope: match info.scope {
                CoverageExport::Operators => 0,
                CoverageExport::AnyNetwork => 1,
                CoverageExport::Both => 2,
            },
            sources: info.sources.into(),
            filters: config
                .filter_paths
                .as_ref()
                .is_some_and(|p| !p.is_empty())
                .into(),
            mobile: config.mobile_mode_enabled.into(),
            stream: (config.sqc_technology == SqcStream::Nr).into(),
        };
        let mut plan = Plan::new(info, &config.coverage.municipality_code);
        plan.results(s);
        if info.sources {
            plan.source_paths(config);
        }
        let widths = fonts.glyphs(&plan.data);
        let rows = plan.keys.len() + plan.stats.len() + plan.stations.len();
        let pages = compose(
            96 + rows * 14,
            2048 + plan.data.len() + rows * 180,
            |size, points, bytes| {
                blood::pdf_plan(
                    &request,
                    plan.data.as_bytes(),
                    &plan.ends,
                    &widths,
                    &plan.keys,
                    &plan.totals,
                    &plan.stations,
                    &plan.stats,
                    &plan.files,
                    size,
                    points,
                    bytes,
                );
            },
        )?;
        Ok(Book {
            info,
            request,
            fonts,
            pages,
        })
    }
}
