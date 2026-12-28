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

pub const WIDTH: f32 = 595.28;
pub const HEIGHT: f32 = 841.89;
pub const M: f32 = 38.;
pub const SPACE: f32 = WIDTH - 2. * M;
pub const BOTTOM: f32 = HEIGHT - 68.;
const SIGNATURE_Y: f32 = BOTTOM - 39.;
pub const INK: u32 = 0x14302d;
pub const GREEN: u32 = 0x066554;
pub const GRAY: u32 = 0x495f61;
pub const RULE: u32 = 0xc9d9d5;
pub const TINT: u32 = 0xe6f4ef;
pub const LIGHT: u32 = 0xf3f7f6;
pub const WHITE: u32 = 0xffffff;
pub const AMBER: u32 = 0x854108;

#[derive(Clone, Copy)]
pub struct Type(pub f32, pub bool, pub u32);
pub const BODY: Type = Type(10., false, INK);
pub const NOTE: Type = Type(9., false, GRAY);
pub const SMALL: Type = Type(8.5, true, GREEN);
pub const LABEL: Type = Type(10., true, INK);
pub const TITLE: Type = Type(16., true, INK);

enum Item {
    Box([f32; 4], u32, f32),
    Line(f32, f32, String, Type),
    Map { area: [f32; 4], legend: [f32; 4] },
}

pub struct Sheet {
    pub w: f32,
    pub h: f32,
    pub y: f32,
    items: Vec<Item>,
}

impl Sheet {
    fn new(landscape: bool) -> Self {
        let (w, h) = if landscape {
            (HEIGHT, WIDTH)
        } else {
            (WIDTH, HEIGHT)
        };
        Self {
            w,
            h,
            y: 78.,
            items: vec![],
        }
    }

    pub fn area(&mut self, box_: [f32; 4], ink: u32, r: f32) {
        self.items.push(Item::Box(box_, ink, r))
    }
    pub fn line(&mut self, x: f32, y: f32, width: f32, color: u32) {
        self.area([x, y, width, 0.65], color, 0.)
    }
    pub fn text(&mut self, x: f32, baseline: f32, value: impl Into<String>, style: Type) {
        let s = value.into();
        if !s.is_empty() {
            self.items.push(Item::Line(x, baseline, s, style))
        }
    }
    pub fn fit(&mut self, fonts: &Fonts, at: (f32, f32), value: &str, mut style: Type, limit: f32) {
        let w = fonts.width(value, style.0, style.1);
        if w > limit {
            style.0 *= limit / w;
        }
        self.text(at.0, at.1, value, style);
    }
    pub fn right(&mut self, fonts: &Fonts, right: f32, y: f32, value: &str, style: Type) {
        self.text(
            right - fonts.width(value, style.0, style.1),
            y,
            value,
            style,
        );
    }
    pub fn footer(&mut self, fonts: &Fonts, i: usize, pages: usize, reference: &str) {
        let edge = self.h - 46.;
        self.line(M, edge, self.w - 2. * M, RULE);
        self.text(
            M,
            edge + 18.,
            format!("100mscript  ·  {}", env!("CARGO_PKG_VERSION")),
            NOTE,
        );
        if !reference.is_empty() {
            self.fit(
                fonts,
                (M + 137., edge + 18.),
                reference,
                NOTE,
                self.w - 2. * M - 234.,
            );
        }
        self.right(
            fonts,
            self.w - M,
            edge + 18.,
            &format!("Strana {i} z {pages}"),
            Type(9., true, GRAY),
        );
    }
    pub fn heading(&mut self, caption: &str) {
        self.text(M, self.y + 13., caption, TITLE);
        self.y += 26.;
    }
    pub fn paragraph(&mut self, fonts: &Fonts, value: &str, style: Type) {
        for line in wrap(fonts, value, style, SPACE) {
            self.text(M, self.y + style.0, line, style);
            self.y += style.0 + 4.;
        }
        self.y += 6.;
    }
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

/// Wrap at spaces first. Very long file names and identifiers may have no
/// spaces. Split these on character boundaries so the full value survives.
pub fn wrap(fonts: &Fonts, text: &str, Type(size, bold, _): Type, width: f32) -> Vec<String> {
    let mut lines = vec![];
    let mut current = String::new();
    let space = fonts.width(" ", size, bold);
    let mut used = 0.;
    for word in text.split_ascii_whitespace() {
        let advance = fonts.width(word, size, bold);
        if !current.is_empty() && used + space + advance > width {
            lines.push(std::mem::take(&mut current));
            used = 0.;
        }
        if !current.is_empty() {
            current.push(' ');
            used += space;
        }
        if advance <= width {
            current.push_str(word);
            used += advance;
            continue;
        }
        for c in word.chars() {
            let w = fonts.width(&c.to_string(), size, bold);
            if used + w > width && !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                used = 0.;
            }
            current.push(c);
            used += w;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

pub struct Book<'a> {
    pub fonts: Fonts,
    pub info: &'a Info,
    pub pages: Vec<Sheet>,
}

impl<'a> Book<'a> {
    pub fn new(info: &'a Info) -> Result<Self> {
        Ok(Self {
            fonts: Fonts::new()?,
            info,
            pages: Vec::new(),
        })
    }
    pub fn start(&mut self, section: &str, landscape: bool) {
        let mut s = Sheet::new(landscape);
        let width = s.w - 2. * M;
        // A small signal motif, deliberately separate from any official seal.
        for (i, h) in [5., 10., 15., 20.].into_iter().enumerate() {
            s.area([M + 6. * i as f32, 49. - h, 4., h], GREEN, 1.);
        }
        let source = if self.info.organization.is_empty() {
            "Merania mobilných sietí"
        } else {
            &self.info.organization
        };
        let section_width = self.fonts.width(section, 9., true);
        s.fit(
            &self.fonts,
            (M + 34., 44.),
            source,
            Type(11.5, true, INK),
            width - section_width - 54.,
        );
        s.right(&self.fonts, s.w - M, 44., section, Type(9., true, GREEN));
        s.line(M, 60., width, RULE);
        self.pages.push(s);
    }
    pub fn current(&mut self) -> &mut Sheet {
        self.pages.last_mut().expect("started page")
    }
    pub fn reserve(&mut self, height: f32, label: &str) -> bool {
        // Keep the signature with the report identity, even when a long
        // table flows across several pages. Never append a signature-only page.
        let edge = if self.pages.len() == 1 {
            SIGNATURE_Y - 40.
        } else {
            BOTTOM
        };
        if self.current().y + height > edge {
            self.start(label, false);
            true
        } else {
            false
        }
    }
    pub fn signature(&mut self) {
        let s = &mut self.pages[0];
        let y = SIGNATURE_Y;
        s.fit(&self.fonts, (M, y - 8.), &self.info.author, LABEL, 221.);
        s.line(M, y, 226., GRAY);
        s.line(WIDTH - M - 226., y, 226., GRAY);
        s.text(M, y + 16., "Vyhotovil / vyhotovila", NOTE);
        s.text(WIDTH - M - 226., y + 16., "Podpis", NOTE);
    }
    fn map(&mut self, view: &map::Snapshot, number: usize, total: usize) {
        // Choose the layout that maximises the printed width at the original aspect ratio.
        let wide = view.aspect() * (WIDTH - 105. - 10. - 43. - 93.) > SPACE;
        self.start(&format!("MAPOVÁ PRÍLOHA   {number} / {total}"), wide);
        let fonts = &self.fonts;
        let s = self.pages.last_mut().unwrap();
        let width = s.w - 2. * M;
        let (y, gap, lh) = if wide {
            (105., 10., 43.)
        } else {
            (140., 16., 54.)
        };
        let height = (width / view.aspect()).min(s.h - y - gap - lh - 93.);
        s.text(M, 92., view.title(), Type(20., true, INK));
        if wide {
            let edge = s.w - M;
            let name = view.description();
            let size = ((width - 300.) / fonts.width(&name, 1., true)).min(13.);
            s.right(fonts, edge, 91., &name, Type(size, true, GREEN));
        } else {
            s.fit(
                fonts,
                (M, 118.),
                &view.description(),
                Type(12., true, GREEN),
                width,
            );
        }
        let mut top = y + height + gap;
        let detail = !wide && top + lh + 160. < s.h;
        if detail {
            s.text(
                M,
                top + 14.,
                "Body v zobrazenom výreze",
                Type(13., true, INK),
            );
            top += 26.;
        }
        s.items.push(Item::Map {
            area: [M, y, width, height],
            legend: [M, top, width, lh],
        });
        s.fit(
            fonts,
            (M, top + lh + 16.),
            &view.counts(),
            Type(9., true, INK),
            width,
        );
        if detail {
            s.y = top + lh + 28.;
            s.paragraph(fonts,"Počty v legende platia pre viditeľnú časť mapy. Pri prekrytí značiek sa jednotlivé body počítajú samostatne.",NOTE);
        }
        s.text(M,s.h-62.,"© Freemap Slovakia   ·   © OpenStreetMap contributors   ·   ODbL 1.0   ·   www.openstreetmap.org/copyright",Type(8.2,false,GRAY));
    }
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
            let view = index.checked_sub(sheets).and_then(|i| {
                let view = maps?.page(i);
                self.map(&view, i + 1, map_count);
                outline.push_child(bookmark(index, view.description()));
                Some(view)
            });
            let s = &mut self.pages[index];
            s.footer(&self.fonts, index + 1, total, &self.info.reference);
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

/// The first column carries the row identity, other columns are numeric.
/// Newlines give totals a second line without widening the sheet.
pub struct Table {
    pub title: String,
    pub headers: Vec<&'static str>,
    pub first: f32,
    pub rows: Vec<(Vec<String>, bool)>,
}

impl Table {
    pub fn new(title: impl Into<String>, first: f32, headers: &[&'static str]) -> Self {
        Self {
            title: title.into(),
            headers: headers.to_vec(),
            first,
            rows: Vec::new(),
        }
    }
    pub fn add(&mut self, cells: Vec<String>, accent: bool) {
        debug_assert_eq!(cells.len(), self.headers.len());
        self.rows.push((cells, accent));
    }
    fn height<S: AsRef<str>>(cells: &[S]) -> f32 {
        if cells.iter().any(|s| s.as_ref().contains('\n')) {
            35.
        } else {
            24.
        }
    }
    fn draw_row<S: AsRef<str>>(
        &self,
        book: &mut Book,
        cells: &[S],
        bg: u32,
        accent: bool,
        header: bool,
    ) {
        let s = book.pages.last_mut().unwrap();
        let h = Self::height(cells);
        s.area([M, s.y, SPACE, h], bg, 0.);
        let cw = (SPACE - self.first) / (self.headers.len() - 1) as f32;
        for (i, cell) in cells.iter().enumerate() {
            let width = if i == 0 { self.first } else { cw };
            let x = if i == 0 {
                M
            } else {
                M + self.first + cw * (i - 1) as f32
            };
            let text = cell.as_ref();
            let baseline = if text.contains('\n') {
                s.y + 13.5
            } else {
                s.y + h / 2. + 3.3
            };
            for (j, part) in text.lines().enumerate() {
                let mut style = if header {
                    Type(8.5, true, WHITE)
                } else if j > 0 {
                    Type(8.4, false, if accent { GREEN } else { GRAY })
                } else if accent {
                    Type(9.8, true, GREEN)
                } else {
                    Type(9.6, i == 0, INK)
                };
                let len = book.fonts.width(part, style.0, style.1);
                let pad = if i == 0 { 9. } else { 6. };
                if len > width - 2. * pad {
                    style.0 *= (width - 2. * pad) / len;
                }
                let at = if i == 0 {
                    x + pad
                } else {
                    x + width - pad - book.fonts.width(part, style.0, style.1)
                };
                s.text(at, baseline + j as f32 * 11.5, part, style);
            }
        }
        s.y += h;
    }
    fn head(&self, book: &mut Book, continued: bool) {
        let title = if continued {
            format!("{}  ·  pokračovanie", self.title)
        } else {
            self.title.clone()
        };
        book.current().heading(&title);
        self.draw_row(book, &self.headers, INK, false, true);
    }
    pub fn draw(self, book: &mut Book) {
        if self.rows.is_empty() {
            return;
        }
        let height = 26. + Self::height(&self.headers);
        let all = height
            + self
                .rows
                .iter()
                .map(|(cells, _)| Self::height(cells))
                .sum::<f32>();
        book.reserve(
            if all <= 420. { all } else { height + 85. },
            "VÝSLEDKY MERANÍ",
        );
        self.head(book, false);
        for (i, (cells, accent)) in self.rows.iter().enumerate() {
            if book.reserve(Self::height(cells), "VÝSLEDKY MERANÍ") {
                self.head(book, true)
            }
            self.draw_row(
                book,
                cells,
                if *accent {
                    TINT
                } else if i % 2 == 0 {
                    WHITE
                } else {
                    LIGHT
                },
                *accent,
                false,
            );
        }
        let s = book.current();
        s.line(M, s.y, SPACE, RULE);
        s.y += 23.;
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
            assert!(book.pages[0].y <= SIGNATURE_Y - 40.);
        }
    }

    #[test]
    fn long_tables_keep_all_station_rows_with_repeated_headings_above_the_footer() {
        let info = Info {
            organization: "Ústav skúšobných meraní".repeat(3),
            ..Default::default()
        };
        let mut book = Book::new(&info).unwrap();
        book.start("PROTOKOL", false);
        let mut table = Table::new(
            "Hodnoty v protokole stanovíšť",
            113.,
            &[
                "Sieť",
                "Stanovište",
                "Výkon\ndBm",
                "SINR\ndB",
                "Frekvencia\nMHz",
                "NR",
            ],
        );
        for station in 1..=107 {
            table.add(
                vec![
                    "Telekom\n231/2".into(),
                    format!("ID-{station}"),
                    "−108,75".into(),
                    "9,12".into(),
                    "2130".into(),
                    "Áno".into(),
                ],
                false,
            );
        }
        table.draw(&mut book);
        assert!(book.pages.len() >= 5);
        let mut ids = Vec::new();
        for (page, sheet) in book.pages.iter().enumerate() {
            let mut headers = 0;
            let mut continued = false;
            for item in &sheet.items {
                if let Item::Line(x, y, s, ty) = item {
                    assert!(
                        *x >= M - 0.01 && *x + book.fonts.width(s, ty.0, ty.1) <= WIDTH - M + 0.01,
                        "{page}: {s}"
                    );
                    assert!(*y < BOTTOM, "{page}: {s}");
                    headers += usize::from(s == "Stanovište");
                    continued |= s.contains("pokračovanie");
                    if let Some(id) = s.strip_prefix("ID-") {
                        ids.push(id.parse::<usize>().unwrap());
                    }
                }
            }
            assert_eq!(headers, 1);
            assert_eq!(continued, page > 0);
        }
        assert_eq!(ids, (1..=107).collect::<Vec<_>>());
    }
}
