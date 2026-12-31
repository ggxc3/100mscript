//! A4 layout, measured in typographic points. Pages are composed before
//! serialization so headers can be repeated and every page numbered.
use super::*;
use krilla::{
    Document,
    destination::XyzDestination,
    geom::Point,
    metadata::Metadata,
    outline::{Outline, OutlineNode},
    page::PageSettings,
    surface::Surface,
};

#[derive(Clone, Copy)]
struct Type(f32, bool, u32);
enum Item {
    Box([f32; 4], u32, f32),
    Line(f32, f32, String, Type),
    Map { area: [f32; 4], legend: [f32; 4] },
}

pub(super) struct Sheet {
    pub w: f32,
    pub h: f32,
    items: Vec<Item>,
}

impl Sheet {
    fn render(
        &self,
        fonts: &Fonts,
        surface: &mut Surface,
        map: Option<&map::Snapshot>,
        atlas: &mut map::PrintAtlas,
    ) -> Result<()> {
        for element in &self.items {
            match element {
                Item::Box([x, y, w, h], color, r) => {
                    if let Some(path) = rounded(*x, *y, *w, *h, *r) {
                        fill(surface, rgb(*color).into());
                        surface.draw_path(&path);
                    }
                }
                Item::Line(x, y, s, Type(size, bold, color)) => {
                    fonts.text(surface, (*x, *y), s, *size, *bold, rgb(*color).into())
                }
                Item::Map { area, legend } => {
                    let view = map.context("Mapa už nie je k dispozícii.")?;
                    view.draw_pdf(surface, fonts, *area, atlas)?;
                    view.print_legend(surface, fonts, *legend);
                }
            }
        }
        Ok(())
    }
}

/// Decode the paint stream. A size probe is implicit in the first
/// attempt. Reports with unusually long labels or many repeated headers
/// can retry with the exact capacities returned by the planner.
pub(super) fn compose(
    capacity: usize,
    bytes: usize,
    mut build: impl FnMut(&mut blood::PdfSize, &mut [blood::PdfPaint], &mut [u8]),
) -> Result<Vec<Sheet>> {
    let mut points = vec![blood::PdfPaint::default(); capacity];
    let mut text = vec![0; bytes];
    let mut size = blood::PdfSize::default();
    build(&mut size, &mut points, &mut text);
    let count = usize::try_from(size.count)?;
    let len = usize::try_from(size.bytes)?;
    if count > points.len() || len > text.len() {
        points.resize(count, Default::default());
        text.resize(len, 0);
        build(&mut size, &mut points, &mut text);
    }
    ensure!(
        size.count as usize == count && size.bytes as usize == len,
        "Neúplný plán PDF."
    );
    let mut pages = Vec::new();
    let mut pos = 0;
    for op in &points[..count] {
        let n = usize::try_from(op.page)?;
        if op.kind == 1 {
            ensure!(n == pages.len() + 1, "Neplatné poradie strán PDF.");
            pages.push(Sheet {
                w: op.w,
                h: op.h,
                items: vec![],
            });
            continue;
        }
        let sheet = pages
            .get_mut(n.wrapping_sub(1))
            .context("Chýba strana PDF.")?;
        let area = [op.x, op.y, op.w, op.h];
        let item = match op.kind {
            2 => Item::Box(area, op.color, op.a),
            3 => {
                let end = usize::try_from(op.end)?;
                let value = std::str::from_utf8(text.get(pos..end).context("Chýba text PDF.")?)?;
                pos = end;
                Item::Line(
                    op.x,
                    op.y,
                    value.to_owned(),
                    Type(op.w, op.bold != 0, op.color),
                )
            }
            4 => Item::Map {
                area,
                legend: [op.x, op.a, op.w, op.b],
            },
            _ => return Err(anyhow::anyhow!("Neznámy príkaz PDF.")),
        };
        sheet.items.push(item);
    }
    ensure!(!pages.is_empty() && pos == len, "Neúplný plán PDF.");
    Ok(pages)
}

pub(super) struct Book<'a> {
    pub fonts: Fonts,
    pub info: &'a Info,
    pub request: blood::PdfRequest,
    pub pages: Vec<Sheet>,
}

impl Book<'_> {
    pub fn finish(
        mut self,
        maps: Option<&map::PrintMaps>,
        progress: &engine::ActivityListener,
        stop: &engine::Cancellation,
    ) -> Result<Vec<u8>> {
        let mut doc = Document::new();
        let mut meta = Metadata::new()
            .title("Protokol o vyhodnotení meraní".into())
            .language("sk-SK".into())
            .creator("100mscript".into());
        if !self.info.author.is_empty() {
            meta = meta.authors(vec![self.info.author.clone()]);
        }
        doc.set_metadata(meta);
        let sheets = self.pages.len();
        let map_count = maps.map_or(0, map::PrintMaps::len);
        let total = sheets + map_count;
        let mut atlas = map::PrintAtlas::default();
        let bookmark =
            |page, name| OutlineNode::new(name, XyzDestination::new(page, Point::from_xy(0., 0.)));
        let mut outline = Outline::new();
        outline.push_child(bookmark(0, "Výsledky meraní".into()));
        for index in 0..total {
            ensure!(!stop.is_cancelled(), "Spracovanie bolo zrušené.");
            progress(engine::Activity::Phase(
                if index >= sheets {
                    "Kreslím mapu do PDF"
                } else {
                    "Pripravujem strany PDF"
                },
                12 + 70 * index / total,
            ));
            // Compose the title, visible counts, drawing and legend from the
            // same snapshot. Drop the raw subset before preparing the next map.
            let view = if let Some(i) = index.checked_sub(sheets) {
                let view = maps.context("Mapa už nie je k dispozícii.")?.page(i);
                let params = blood::PdfMap {
                    aspect: view.aspect(),
                    index: (i + 1) as u64,
                    page: (index + 1) as u64,
                    total: total as u64,
                };
                self.pages.push(Plan::map(&self, &view, params)?);
                outline.push_child(bookmark(index, view.description()));
                Some(view)
            } else {
                None
            };
            let s = &self.pages[index];
            let settings =
                PageSettings::from_wh(s.w, s.h).context("Neplatný formát strany protokolu.")?;
            let mut page = doc.start_page_with(settings);
            s.render(&self.fonts, &mut page.surface(), view.as_ref(), &mut atlas)?;
        }
        if map_count > 0 {
            doc.set_outline(outline);
        }
        ensure!(!stop.is_cancelled(), "Spracovanie bolo zrušené.");
        progress(engine::Activity::Phase(
            "Vkladám písmo a dokončujem PDF",
            88,
        ));
        doc.finish()
            .map_err(|e| anyhow::anyhow!("Vytvorenie protokolu PDF zlyhalo. {e:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_protocol_keeps_signature_and_only_requested_source_names() {
        let mut report = Report {
            info: Info {
                author: "Testovací autor".into(),
                ..Info::default()
            },
            config: Config {
                file_path: "/private/measurements/trasa.sqc".into(),
                filter_paths: Some(vec![r"C:\private\test.txt".into()]),
                ..Config::default()
            },
            summary: Summary::default(),
            maps: None,
        };
        for sources in [false, true] {
            report.info.sources = sources;
            let book = report.layout().unwrap();
            assert_eq!(book.pages.len(), 1);
            let text = book.pages[0]
                .items
                .iter()
                .filter_map(|s| match s {
                    Item::Line(_, _, value, _) => Some(value.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            assert!(text.contains("Podpis") && text.contains("Testovací autor"));
            assert!(!text.contains("Podmienky vyhodnotenia"));
            assert!(!text.contains("PODKLADY A POSTUP"));
            assert!(!text.contains("private"));
            assert_eq!(text.contains("trasa.sqc"), sources);
            assert_eq!(text.contains("test.txt"), sources);
            // The first page always carries its signature and footer.
            assert!(text.contains("Strana 1 z 1"));
        }
    }

    #[test]
    fn long_tables_keep_all_station_rows_with_repeated_headings_above_the_footer() {
        let mut report = Report {
            info: Info {
                organization: "Ústav skúšobných meraní".repeat(3),
                ..Default::default()
            },
            config: Config {
                mode: Some(Mode::Points),
                ..Default::default()
            },
            summary: Summary {
                exported_rows: 107,
                ..Default::default()
            },
            maps: None,
        };
        for station in 1..=107 {
            report
                .summary
                .workbook_rows
                .push(engine::WorkbookRow::Station {
                    row: station as u32,
                    station,
                    network: (231, 2),
                    measured: true,
                    power: -108.75,
                    quality: Some(9.12),
                    mhz: 2130.,
                    nr: Some(true),
                });
        }
        let book = report.layout().unwrap();
        assert!(book.pages.len() >= 5);
        let mut ids = Vec::new();
        for (page, sheet) in book.pages.iter().enumerate() {
            let mut headers = 0;
            let mut continued = false;
            for item in &sheet.items {
                if let Item::Line(x, y, s, ty) = item {
                    assert!(
                        *x >= 38.0 - 0.01
                            && *x + book.fonts.width(s, ty.0, ty.1) <= sheet.w - 38.0 + 0.01,
                        "{page}: {s}"
                    );
                    headers += usize::from(s == "Stanovište");
                    continued |= s.contains("pokračovanie");
                    if let Ok(id) = s.parse::<usize>()
                        && id <= 107
                    {
                        assert!(
                            *y < sheet.h - if page == 0 { 147.0 } else { 68.0 },
                            "{page}: {s}"
                        );
                        ids.push(id);
                    }
                }
            }
            assert_eq!(headers, 1);
            assert_eq!(continued, page > 0);
        }
        assert_eq!(ids, (1..=107).collect::<Vec<_>>());
    }
    fn text(report: &Report) -> String {
        let book = report.layout().unwrap();
        book.pages
            .iter()
            .flat_map(|sheet| {
                sheet.items.iter().filter_map(|item| match item {
                    Item::Line(_, _, value, _) => Some(value.as_str()),
                    _ => None,
                })
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn coverage_scope_controls_highlights_networks_and_municipalities_independently() {
        let mut report = Report {
            config: Config {
                mode: Some(Mode::Area),
                ..Default::default()
            },
            summary: Summary::default(),
            info: Info::default(),
            maps: None,
        };
        let totals = engine::CoverageTotals {
            technology: "LTE".into(),
            zones: 3,
            outside: 2,
            inside: 1,
            outside_percent: 66.67,
            inside_percent: 33.33,
            residents: 1200,
            residents_outside: 900,
            residents_inside: 600,
            residents_outside_percent: Some(75.),
            residents_inside_percent: Some(50.),
            ..Default::default()
        };
        report.summary.coverage_stats.push(engine::CoverageStats {
            mcc: 231,
            mnc: 3,
            totals: totals.clone(),
        });
        report.summary.overall_coverage.push(totals.clone());
        for code in ["0010", "0020"] {
            report
                .summary
                .municipal_coverage
                .push(engine::MunicipalCoverage {
                    code: code.into(),
                    totals: totals.clone(),
                });
        }
        for scope in [
            CoverageExport::Operators,
            CoverageExport::AnyNetwork,
            CoverageExport::Both,
        ] {
            report.info.scope = scope;
            let output = text(&report);
            assert_eq!(output.contains("4ka"), scope != CoverageExport::AnyNetwork);
            assert_eq!(
                output.contains("SPOLOČNÉ POKRYTIE"),
                scope != CoverageExport::Operators
            );
            assert_eq!(output.contains("0020"), scope != CoverageExport::Operators);
            assert!(output.contains("75,00 %") && output.contains("900 z 1\u{a0}200"));
            assert!(!output.contains("Kód obce 0010"));
        }
        report.summary.municipal_coverage.pop();
        let output = text(&report);
        assert!(output.contains("Kód obce 0010"));
        assert!(!output.contains("aspoň jedna sieť podľa obce"));
        let pdf = report.build(&|_| {}, &Default::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn disabled_filters_never_print_matches_or_percentages_as_if_validated() {
        let mut report = Report {
            config: Config {
                mode: Some(Mode::Frequencies),
                filter_paths: Some(vec![]),
                ..Default::default()
            },
            summary: Summary {
                frequency_stats: vec![engine::FrequencyStats {
                    technology: "5g".into(),
                    rows: 15,
                    matching: 15,
                    matching_bw: 15,
                }],
                exported_rows: 15,
                ..Default::default()
            },
            info: Info::default(),
            maps: None,
        };
        let output = text(&report);
        assert!(!output.contains("100,00 %") && output.contains("Kontrola filtrov bola vypnutá"));
        report.config.filter_paths = Some(vec!["pravidlá.txt".into()]);
        let output = text(&report);
        assert!(output.contains("100,00 %") && output.contains("Zhoda s BW vyžaduje"));
    }

    #[test]
    fn long_unicode_source_names_wrap_without_exposing_paths_or_inactive_files() {
        let report = Report {
            info: Info {
                sources: true,
                ..Default::default()
            },
            config: Config {
                file_path: "/private/inactive.csv".into(),
                input_file_paths: (0..120)
                    .map(|i| format!(r"C:\private\{}{:03}.csv", "ĎalšíÚsek".repeat(12), i))
                    .collect(),
                ..Default::default()
            },
            summary: Summary::default(),
            maps: None,
        };
        let output = text(&report);
        assert!(!output.contains("private") && !output.contains("inactive"));
        assert_eq!(
            output.replace('\n', "").matches("ĎalšíÚsek").count(),
            120 * 12
        );
        assert!(output.contains("POUŽITÉ SÚBORY"));
    }
}
