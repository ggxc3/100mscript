//! First-sheet template conventions of Zóny App. Calculate from this job's
//! measured data, then write once to a temporary file in the output folder.
use super::*;
use aggregate::{INDICATION, MISSING_POWER, MISSING_QUALITY};
use umya_spreadsheet::{Cell, Worksheet};
mod template;

type Address = (u32, u32);
struct Form<'a> {
    sheet: &'a mut Worksheet,
    fields: BTreeMap<(u32, u32), String>, // row, column for deterministic scanning
    merged: Vec<(Address, Address)>,
    changed: HashSet<Address>,
}
fn normalize(s: &str) -> String {
    s.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != ':')
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .replace('×', "x")
}
fn title_contains(raw: &str, name: &str) -> bool {
    // Older templates sometimes add a section number or a descriptive
    // suffix. Match complete words so "LTE" cannot be found in "filter".
    let words = |s: &str| {
        s.to_lowercase()
            .replace('×', "x")
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let key = words(name);
    !key.is_empty() && words(raw).windows(key.len()).any(|w| w == key)
}
impl<'a> Form<'a> {
    fn new(sheet: &'a mut Worksheet) -> Self {
        let fields = sheet
            .cells()
            .into_iter()
            .filter_map(|cell| {
                let value = cell.value();
                (!value.trim().is_empty()).then(|| {
                    let pos = cell.coordinate();
                    ((pos.row_num(), pos.col_num()), value.trim().to_owned())
                })
            })
            .collect();
        let merged = sheet
            .merge_cells()
            .iter()
            .filter_map(|m| {
                Some((
                    (
                        m.coordinate_start_col()?.num(),
                        m.coordinate_start_row()?.num(),
                    ),
                    (m.coordinate_end_col()?.num(), m.coordinate_end_row()?.num()),
                ))
            })
            .collect();
        Self {
            sheet,
            fields,
            merged,
            changed: HashSet::new(),
        }
    }
    fn label(&self, name: &str, start: u32, end: u32) -> Result<Address> {
        let key = &normalize(name);
        let matches = |exact| {
            self.fields
                .range((start, 0)..(end, 0))
                .filter(move |(_, v)| {
                    if exact {
                        normalize(v) == *key
                    } else {
                        title_contains(v, name)
                    }
                })
                .map(|(&(y, x), _)| (x, y))
        };
        let mut positions = matches(true).peekable();
        if positions.peek().is_none() && name != "Dátum" {
            positions = matches(false).peekable();
        }
        let pos = positions
            .next()
            .with_context(|| format!("V šablóne chýba označenie „{name}“."))?;
        ensure!(
            positions.next().is_none(),
            "V šablóne je viac označení „{name}“."
        );
        Ok(pos)
    }
    fn reserve(&mut self, pos: Address) -> Result<()> {
        let (x, y) = pos;
        ensure!(
            (1..=16_384).contains(&x) && (1..=1_048_576).contains(&y),
            "Údaje presahujú veľkosť hárka."
        );
        ensure!(
            self.changed.insert(pos),
            "Prekrývajúce sa tabuľky v šablóne pri riadku {y}, stĺpci {x}."
        );
        ensure!(
            !self.merged.iter().any(|&(first, (last, bottom))| {
                pos != first && (first.0..=last).contains(&x) && (first.1..=bottom).contains(&y)
            }),
            "Cieľ je vnútri zlúčenej bunky na riadku {y}, stĺpci {x}."
        );
        ensure!(
            !self.sheet.cell(pos).is_some_and(Cell::is_formula),
            "Výsledok by prepísal vzorec na riadku {y}, stĺpci {x}."
        );
        Ok(())
    }
    fn cell(&mut self, pos: Address) -> Result<&mut Cell> {
        self.reserve(pos)?;
        Ok(self.sheet.cell_mut(pos))
    }
    fn next_column(&self, pos: Address) -> Address {
        let last = self
            .merged
            .iter()
            .find(|m| m.0 == pos)
            .map_or(pos.0, |m| m.1.0);
        (last + 1, pos.1)
    }
    fn beside(&mut self, pos: Address, value: &str) -> Result<()> {
        self.cell(self.next_column(pos))?.set_value_string(value);
        Ok(())
    }
    fn number(&mut self, pos: Address, v: Option<f64>) -> Result<()> {
        let cell = self.cell(pos)?;
        if let Some(v) = v {
            cell.set_value_number(v);
        } else {
            cell.set_blank();
        }
        Ok(())
    }
    fn field(&mut self, key: &str, value: &str) -> Result<()> {
        let p = self.label(key, 1, u32::MAX)?;
        self.beside(p, value)
    }
    // Both layouts have the same section titles and network IDs. Only
    // reject a conflicting layout if its column headings identify it.
    // Templates without column headings still use the chosen layout.
    fn check_area_headings(&self, x: u32, y: u32, first_row: u32, db: bool) -> Result<()> {
        let headings = self
            .fields
            .range((y, x + 1)..(first_row, 0))
            .filter(|((_, col), _)| (x + 1..=x + 8).contains(col))
            .map(|(_, field)| normalize(field))
            .collect::<Vec<_>>();
        let contains = |term: &str| headings.iter().any(|h| h.contains(term));
        let exterior = contains("vonku")
            || contains("vonkajšieprostredie")
            || contains("exteriér")
            || contains("exterier");
        let uncovered = contains("nepokryt") || contains("bezpokrytia");
        ensure!(
            !db || !exterior,
            "Šablóna obsahuje stĺpce pre exteriér. Vypni Protokol DB alebo vyber šablónu DB."
        );
        ensure!(
            db || !uncovered || exterior,
            "Šablóna uvádza nepokrytie vnútri. Zapni Protokol DB alebo vyber bežnú šablónu."
        );
        Ok(())
    }
}

fn missing_operators(
    name: &str,
    expected: impl Iterator<Item = Network>,
    seen: &HashSet<Network>,
    warnings: &mut Vec<String>,
) {
    let absent = expected
        .filter(|op| !seen.contains(op))
        .map(|(x, y)| format!("{x}/{y}"))
        .collect::<Vec<_>>();
    if !absent.is_empty() {
        warnings.push(format!(
            "V šablóne {name} chýbajú siete {}. Ich výsledky sa do zošita nezapíšu.",
            absent.join(", ")
        ));
    }
}

fn as_code(raw: &str) -> Option<u16> {
    radio::integer(number(raw)?).filter(|n| *n <= 999)
}
struct StationLayout {
    first: u32,
    header: u32,
    operators: BTreeMap<Network, u32>,
}

fn station_layout(form: &Form, nsa: bool) -> Result<StationLayout> {
    let (first, header) = form.label("Dátum", 1, u32::MAX)?;
    ensure!(
        header > 1,
        "Nad hlavičkou Dátum musí byť riadok s MCC a MNC."
    );
    let width = if nsa { 4 } else { 3 };
    let mut operators = BTreeMap::new();
    let mut previous = None;
    for (&(y, x), raw) in form.fields.range((header - 1, first + 4)..(header, 0)) {
        if previous.is_some_and(|col| x == col + 1) {
            // MNC can have three digits too.
            continue;
        }
        let Some(mcc) = as_code(raw).filter(|n| *n >= 100) else {
            continue;
        };
        let mnc = form
            .fields
            .get(&(y, x + 1))
            .and_then(|v| as_code(v))
            .context("V šablóne stanovišťa chýba MNC vedľa MCC.")?;
        if !nsa && let Some(title) = form.fields.get(&(header, x + 3)) {
            ensure!(
                !title_contains(title, "NR"),
                "Šablóna obsahuje stĺpec NR pre NSA. Pre LTE alebo 5G SA vyber šablónu s tromi stĺpcami na sieť."
            );
        }
        ensure!(
            previous.is_none_or(|col| x >= col + width),
            "Prekrývajúce sa skupiny operátorov. Pre tento režim treba {width} stĺpce na sieť."
        );
        previous = Some(x);
        ensure!(
            operators.insert((mcc, mnc), x).is_none(),
            "Duplicitná sieť {mcc}/{mnc} v šablóne."
        );
    }
    ensure!(
        !operators.is_empty(),
        "V riadku nad Dátumom chýbajú dvojice MCC a MNC."
    );
    Ok(StationLayout {
        first,
        header,
        operators,
    })
}

fn station_form(
    form: &mut Form,
    survey: &Survey,
    preview: &mut Vec<WorkbookRow>,
    warnings: &mut Vec<String>,
    stop: &Cancellation,
) -> Result<()> {
    let nsa = survey.profile.tech == Technology::Nsa;
    let StationLayout {
        first,
        header,
        operators,
    } = station_layout(form, nsa)?;
    ensure!(
        operators.keys().all(|op| survey.operators.contains(op)),
        "Bodová šablóna obsahuje sieť mimo vyhodnotených operátorov."
    );
    missing_operators(
        "stanovíšť",
        survey.operators.iter().copied(),
        &operators.keys().copied().collect(),
        warnings,
    );
    let mut missing_time = 0;
    for (i, (&zone, site)) in survey.sites.iter().enumerate() {
        if i.is_multiple_of(256) {
            stop.check()?;
        }
        let y = header + 1 + i as u32;
        let stamp = site.first.as_ref().context("Chýba meranie stanovišťa.")?;
        if stamp.date.is_empty() || stamp.time.is_empty() {
            missing_time += 1;
        }
        form.cell((first, y))?.set_value_string(&stamp.date);
        form.cell((first + 1, y))?.set_value_string(&stamp.time);
        form.number((first + 2, y), Some(site.gps.1))?;
        form.number((first + 3, y), Some(site.gps.0))?;
        for (&op, &x) in &operators {
            let w = survey.winners.get(&(zone, op));
            let power = w.map_or(MISSING_POWER, |v| v.power);
            let quality = w.map_or(Some(MISSING_QUALITY), |v| v.quality);
            form.number((x, y), Some(power))?;
            form.number((x + 1, y), quality)?;
            let mhz = if let Some(v) = w {
                v.hz.context("V meraní stanovišťa chýba frekvencia v Hz.")? / 1_000_000.
            } else {
                0.
            };
            form.number((x + 2, y), Some(mhz))?;
            let nr = nsa.then(|| w.is_some_and(|v| v.nr));
            if let Some(nr) = nr {
                form.cell((x + 3, y))?
                    .set_value_string(if nr { "yes" } else { "no" });
            }
            // Keep the on-screen sample bounded even on long field trips.
            if i < 5 {
                preview.push(WorkbookRow::Station {
                    row: y,
                    station: i + 1,
                    network: op,
                    measured: w.is_some(),
                    power,
                    quality,
                    mhz,
                    nr,
                });
            }
        }
    }
    if missing_time > 0 {
        warnings.push(format!(
            "V protokole ostáva prázdny dátum alebo čas pre {missing_time} stanovíšť."
        ));
    }
    Ok(())
}
const TOTAL: &str = "Celkový počet zón 100x100m/obyvateľov";
struct AreaTable {
    tech: &'static str,
    x: u32,
    total: Address,
    rows: Vec<(u32, Network)>,
}

fn area_layout(form: &Form, opt: &CoverageOptions) -> Result<Vec<AreaTable>> {
    let mut tables = Vec::new();
    let nr = if opt.technology == Technology::Lte {
        INDICATION
    } else {
        opt.technology.label()
    };
    let mut sections = Vec::new();
    for (key, tech) in [("GSM", "GSM"), ("LTE", "LTE"), ("5G NR", nr)] {
        let (x, y) = form.label(key, 1, u32::MAX)?;
        sections.push((y, x, tech));
    }
    sections.sort_unstable();
    for (i, &(y, x, tech)) in sections.iter().enumerate() {
        let end = sections.get(i + 1).map_or(u32::MAX, |s| s.0);
        ensure!(end > y, "Tabuľky protokolu sa prekrývajú.");
        // The v7 form puts the total beside the section heading (E14:H14,
        // E22:H22, E30:H30). Other forms put it below the network rows.
        // Include this heading but never borrow the following section's total.
        let total = form
            .label(TOTAL, y, end)
            .with_context(|| format!("Tabuľka {tech} od riadka {y}"))?;
        let rows = form
            .fields
            .range((y + 1, 0)..(end, 0))
            .filter_map(|(&(row, col), raw)| {
                if col != x {
                    return None;
                }
                let mut fields = raw
                    .split(|ch: char| ch.is_whitespace() || ch == '/')
                    .filter(|v| !v.is_empty());
                Some((row, (as_code(fields.next()?)?, as_code(fields.next()?)?)))
            })
            .collect::<Vec<_>>();
        ensure!(
            !rows.is_empty(),
            "V tabuľke {tech} chýbajú riadky s MCC a MNC."
        );
        let mut seen = HashSet::new();
        for &(row, op) in &rows {
            ensure!(
                seen.insert(op),
                "Duplicitná sieť {}/{} v tabuľke {tech} na riadku {row}.",
                op.0,
                op.1
            );
        }
        form.check_area_headings(x, y, rows[0].0, opt.db)?;
        tables.push(AreaTable {
            tech,
            x,
            total,
            rows,
        });
    }
    Ok(tables)
}

fn area_form(
    form: &mut Form,
    c: &Config,
    surveys: &[&Survey],
    data: &[CoverageStats],
    preview: &mut Vec<WorkbookRow>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let opt = &c.coverage;
    form.field("Meraná obec", opt.municipality.trim())?;
    if opt.municipality.trim().is_empty() {
        warnings.push("V protokole chýba názov meranej obce.".into());
    }
    let date = [Technology::Gsm, Technology::Lte, opt.technology]
        .into_iter()
        .filter_map(|tech| surveys.iter().find(|s| s.profile.tech == tech))
        .filter_map(|s| {
            s.sites
                .values()
                .filter_map(|site| site.first.as_ref())
                .filter(|v| !v.date.is_empty())
                .min_by_key(|v| (v.source, v.row))
        })
        .map(|v| v.date.as_str())
        .next()
        .unwrap_or("Neznámy dátum");
    if date == "Neznámy dátum" {
        warnings.push("V meraniach chýba dátum pre protokol obce.".into());
    }
    form.field("Dátum merania", date)?;
    form.field(
        "Korekcia výšky antény (dB)",
        &format!("{} dB", opt.antenna_db),
    )?;
    form.field(
        "Korekcia vnútorného prostredia (dB)",
        &format!("{} dB", opt.building_db),
    )?;
    for AreaTable {
        tech,
        x,
        total,
        rows,
    } in area_layout(form, opt)?
    {
        let stats: BTreeMap<_, _> = data
            .iter()
            .filter(|s| s.technology == tech)
            .map(|s| ((s.mcc, s.mnc), s))
            .collect();
        let first = stats
            .values()
            .next()
            .context("Chýbajú výsledky pre tabuľku.")?;
        form.beside(total, &format!("{}/{}", first.zones, first.residents))?;
        let seen = rows.iter().map(|&(_, op)| op).collect();
        for (row, op) in rows {
            let s = stats.get(&op).with_context(|| {
                format!(
                    "Sieť {}/{} z tabuľky {tech} chýba vo výsledkoch.",
                    op.0, op.1
                )
            })?;
            let ratio = |n: u64, d: u64| if d > 0 { n as f64 / d as f64 } else { 0. };
            let values = if opt.db {
                vec![
                    ratio((s.zones - s.inside) as u64, s.zones as u64),
                    s.inside as f64,
                    (s.zones - s.inside) as f64,
                    ratio(s.residents - s.residents_inside, s.residents),
                    s.residents_inside as f64,
                    (s.residents - s.residents_inside) as f64,
                ]
            } else {
                vec![
                    ratio(s.outside as u64, s.zones as u64),
                    s.outside as f64,
                    ratio(s.inside as u64, s.zones as u64),
                    s.inside as f64,
                    ratio(s.residents_outside, s.residents),
                    s.residents_outside as f64,
                    ratio(s.residents_inside, s.residents),
                    s.residents_inside as f64,
                ]
            };
            for (offset, value) in values.into_iter().enumerate() {
                form.number((x + 1 + offset as u32, row), Some(value))?;
            }
            preview.push(WorkbookRow::Area {
                row,
                stats: (**s).clone(),
            });
        }
        missing_operators(tech, stats.keys().copied(), &seen, warnings);
    }
    if opt.technology == Technology::Lte {
        warnings.push(
            "Tabuľka 5G NR vychádza z príznaku NR a prahov LTE. Priame 5G sa nemeralo.".into(),
        );
    }
    Ok(())
}
/// Check the same first-sheet layout and destination cells as the writer.
/// No worksheet cells are created and no export is staged during review.
pub(super) fn check(c: &Config, stations: usize, stop: &Cancellation) -> Result<()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut book = template::open(&c.coverage.template_path, stop)
            .context("Nedá sa načítať šablóna XLSX.")?;
        stop.check()?;
        let mut form = Form::new(book.sheet_mut(0).context("V šablóne chýba prvý hárok.")?);
        check_layout(
            &mut form,
            &c.coverage,
            (c.task() == Mode::Points).then_some(stations),
            stop,
        )
    }))
    .map_err(|_| {
        anyhow::anyhow!(
            "Šablónu XLSX sa nepodarilo prečítať. Skontrolujte, či ju viete otvoriť v Exceli."
        )
    })?
}

fn check_layout(
    form: &mut Form,
    opt: &CoverageOptions,
    stations: Option<usize>,
    stop: &Cancellation,
) -> Result<()> {
    let area = form.label("Meraná obec", 1, u32::MAX).is_ok();
    let points = form.label("Dátum", 1, u32::MAX).is_ok();
    if let Some(count) = stations {
        if area && !points {
            bail!(
                "Vybrali ste šablónu obce. Pre stanovištia vyberte XLSX s hlavičkou Dátum a kódmi MCC a MNC v riadku nad ňou."
            );
        }
        let nsa = opt.technology == Technology::Nsa;
        let layout = station_layout(form, nsa)?;
        for i in 0..count {
            if i.is_multiple_of(256) {
                stop.check()?;
            }
            let y = layout.header + 1 + i as u32;
            for x in layout.first..layout.first + 4 {
                form.reserve((x, y))?;
            }
            for &x in layout.operators.values() {
                for j in 0..if nsa { 4 } else { 3 } {
                    form.reserve((x + j, y))?;
                }
            }
        }
    } else {
        if points && !area {
            bail!(
                "Vybrali ste šablónu stanovíšť. Pre obec vyberte XLSX s tabuľkami GSM, LTE a 5G NR."
            );
        }
        for label in [
            "Meraná obec",
            "Dátum merania",
            "Korekcia výšky antény (dB)",
            "Korekcia vnútorného prostredia (dB)",
        ] {
            let at = form.label(label, 1, u32::MAX)?;
            form.reserve(form.next_column(at))?;
        }
        for table in area_layout(form, opt)? {
            stop.check()?;
            form.reserve(form.next_column(table.total))?;
            for (row, _) in table.rows {
                for j in 1..=if opt.db { 6 } else { 8 } {
                    form.reserve((table.x + j, row))?;
                }
            }
        }
    }
    stop.check()
}

pub(super) fn write(
    c: &Config,
    surveys: &[&Survey],
    out: &mut Summary,
    file: &mut tempfile::NamedTempFile,
    stop: &Cancellation,
) -> Result<()> {
    // The third-party XLSX reader can panic on a malformed template. Return
    // a job error so CLI and GUI callers both discard the staged outputs.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fill(c, surveys, out, file, stop)
    }))
    .map_err(|_| anyhow::anyhow!("Nepodarilo sa spracovať zošit. Skontroluj šablónu XLSX."))?
}

fn fill(
    c: &Config,
    surveys: &[&Survey],
    out: &mut Summary,
    file: &mut tempfile::NamedTempFile,
    stop: &Cancellation,
) -> Result<()> {
    let mut book =
        template::open(&c.coverage.template_path, stop).context("Nedá sa načítať šablóna XLSX.")?;
    stop.check()?;
    let mut form = Form::new(book.sheet_mut(0).context("V šablóne chýba prvý hárok.")?);
    let warnings = &mut out.diagnostics.as_mut().unwrap().warnings;
    if c.task() == Mode::Points {
        station_form(
            &mut form,
            surveys[0],
            &mut out.workbook_rows,
            warnings,
            stop,
        )?;
    } else {
        area_form(
            &mut form,
            c,
            surveys,
            &out.coverage_stats,
            &mut out.workbook_rows,
            warnings,
        )?;
    }
    stop.check()?;
    umya_spreadsheet::writer::xlsx::write_writer(&book, file)
        .context("Zošit sa nepodarilo uložiť.")?;
    Ok(())
}
