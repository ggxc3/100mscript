//! I/O adapter for the first-sheet template. The same sparse Blood plan
//! validates all write destinations during review and during export.
use super::*;
use aggregate::{INDICATION, MISSING_POWER, MISSING_QUALITY};
use blood::{SheetCell, SheetDate, SheetMerge, SheetPlan, SheetSlot, SheetStation};
use umya_spreadsheet::Worksheet;
mod template;

fn check_error(n: u64, message: &[u8]) -> Result<()> {
    if n > 0 {
        bail!("{}", std::str::from_utf8(&message[..n as usize])?);
    }
    Ok(())
}

fn layout(
    sheet: &Worksheet,
    opt: &CoverageOptions,
    stations: Option<usize>,
    review: bool,
    stop: &Cancellation,
) -> Result<Vec<SheetSlot>> {
    let mut text = Vec::new();
    let mut cells = Vec::new();
    for (i, cell) in sheet.cells().into_iter().enumerate() {
        if i.is_multiple_of(4096) {
            stop.check()?;
        }
        let value = cell.value();
        if value.is_empty() && !cell.is_formula() {
            continue;
        }
        let start = text.len() as u64;
        text.extend_from_slice(value.as_bytes());
        let pos = cell.coordinate();
        cells.push(SheetCell {
            start,
            end: text.len() as u64,
            row: pos.row_num(),
            column: pos.col_num(),
            formula: cell.is_formula().into(),
        });
    }
    let merged = sheet
        .merge_cells()
        .iter()
        .filter_map(|m| {
            Some(SheetMerge {
                left: m.coordinate_start_col()?.num(),
                top: m.coordinate_start_row()?.num(),
                right: m.coordinate_end_col()?.num(),
                bottom: m.coordinate_end_row()?.num(),
            })
        })
        .collect::<Vec<_>>();
    let mut plan = SheetPlan {
        stations: stations.unwrap_or_default() as u64,
        points: stations.is_some().into(),
        tech: opt.technology.wire(),
        db: opt.db.into(),
        review: review.into(),
        count: 0,
    };
    // Each output span is introduced by at least one populated input cell.
    let mut slots = vec![SheetSlot::default(); cells.len() + 1];
    let mut message = [0; 512];
    let n = blood::workbook_layout(&cells, &text, &merged, &mut plan, &mut slots, &mut message);
    check_error(n, &message)?;
    stop.check()?;
    slots.truncate(plan.count as usize);
    Ok(slots)
}

fn network_id((mcc, mnc): Network) -> u32 {
    u32::from(mcc) * 1000 + u32::from(mnc)
}

/// Resolve each column or row to an input index and surface omitted networks.
fn bind(
    name: &str,
    rows: &[SheetSlot],
    networks: &[Network],
    warnings: &mut Vec<String>,
) -> Result<Vec<usize>> {
    let keys = networks.iter().copied().map(network_id).collect::<Vec<_>>();
    let mut indices = vec![0; rows.len()];
    let mut included = vec![0; networks.len()];
    let mut message = [0; 512];
    let n = blood::workbook_bind(rows, &keys, &mut indices, &mut included, &mut message);
    check_error(n, &message)?;
    let absent = networks
        .iter()
        .zip(included)
        .filter(|&(_, seen)| seen == 0)
        .map(|((x, y), _)| format!("{x}/{y}"))
        .collect::<Vec<_>>();
    if !absent.is_empty() {
        warnings.push(format!(
            "V šablóne {name} chýbajú siete {}. Ich výsledky sa do zošita nezapíšu.",
            absent.join(", ")
        ));
    }
    Ok(indices.into_iter().map(|x| x as usize).collect())
}

fn station_form(
    sheet: &mut Worksheet,
    slots: &[SheetSlot],
    survey: &Survey,
    preview: &mut Vec<WorkbookRow>,
    warnings: &mut Vec<String>,
    stop: &Cancellation,
) -> Result<()> {
    let (geo, columns) = slots.split_first().context("Chýba hlavička stanovišťa.")?;
    let networks = survey.operators.iter().copied().collect::<Vec<_>>();
    let indices = bind("stanovíšť", columns, &networks, warnings)?;
    let mut values = Vec::with_capacity(indices.len());
    let mut message = [0; 512];
    let mut missing_time = 0;
    for (i, (&zone, site)) in survey.sites.iter().enumerate() {
        if i.is_multiple_of(256) {
            stop.check()?;
        }
        let y = geo.row + i as u32;
        let stamp = site.first.as_ref().context("Chýba meranie stanovišťa.")?;
        if stamp.date.is_empty() || stamp.time.is_empty() {
            missing_time += 1;
        }
        sheet
            .cell_mut((geo.column, y))
            .set_value_string(&stamp.date);
        sheet
            .cell_mut((geo.column + 1, y))
            .set_value_string(&stamp.time);
        sheet
            .cell_mut((geo.column + 2, y))
            .set_value_number(site.gps.1);
        sheet
            .cell_mut((geo.column + 3, y))
            .set_value_number(site.gps.0);
        values.clear();
        values.extend(indices.iter().map(|&index| {
            survey
                .winners
                .get(&(zone, networks[index]))
                .map_or_else(SheetStation::default, |w| SheetStation {
                    power: w.power,
                    quality: w.quality.unwrap_or(f64::NAN),
                    frequency: w.hz.unwrap_or(f64::NAN),
                    measured: 1,
                    nr: w.nr.into(),
                })
        }));
        let n = blood::workbook_station(
            columns,
            &mut values,
            MISSING_POWER,
            MISSING_QUALITY,
            &mut message,
        );
        check_error(n, &message)?;
        for ((slot, v), &idx) in columns.iter().zip(&values).zip(&indices) {
            let x = slot.column;
            let quality = v.quality.is_finite().then_some(v.quality);
            let nr = (v.nr < 2).then_some(v.nr != 0);
            sheet.cell_mut((x, y)).set_value_number(v.power);
            let cell = sheet.cell_mut((x + 1, y));
            if let Some(q) = quality {
                cell.set_value_number(q);
            } else {
                cell.set_blank();
            }
            sheet.cell_mut((x + 2, y)).set_value_number(v.frequency);
            if let Some(flag) = nr {
                sheet
                    .cell_mut((x + 3, y))
                    .set_value_string(if flag { "yes" } else { "no" });
            }
            if i < 5 {
                preview.push(WorkbookRow::Station {
                    row: y,
                    station: i + 1,
                    network: networks[idx],
                    measured: v.measured != 0,
                    power: v.power,
                    quality,
                    mhz: v.frequency,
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

fn date<'a>(surveys: &'a [&Survey], target: Technology) -> &'a str {
    let mut dates = Vec::new();
    let mut candidates = Vec::new();
    for s in surveys {
        for stamp in s.sites.values().filter_map(|site| site.first.as_ref()) {
            if !stamp.date.is_empty() {
                dates.push(stamp.date.as_str());
                candidates.push(SheetDate {
                    source: stamp.source as u64,
                    row: stamp.row as u64,
                    tech: s.profile.tech.wire(),
                });
            }
        }
    }
    let selected = blood::workbook_date(&candidates, target.wire()) as usize;
    dates.get(selected).copied().unwrap_or("Neznámy dátum")
}

fn table_name(tech: u8) -> &'static str {
    match tech {
        0 => Technology::Gsm.label(),
        1 => Technology::Lte.label(),
        2 => Technology::Sa.label(),
        3 => Technology::Nsa.label(),
        _ => INDICATION,
    }
}

fn area_form(
    sheet: &mut Worksheet,
    slots: &[SheetSlot],
    opt: &CoverageOptions,
    surveys: &[&Survey],
    data: &[CoverageStats],
    preview: &mut Vec<WorkbookRow>,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let town = opt.municipality.trim();
    if town.is_empty() {
        warnings.push("V protokole chýba názov meranej obce.".into());
    }
    let measured = date(surveys, opt.technology);
    if measured == "Neznámy dátum" {
        warnings.push("V meraniach chýba dátum pre protokol obce.".into());
    }
    // Metadata slots have roles 0..3, followed by three blocks, each
    // starting with a total (4) and a variable number of network rows (5).
    let fields = [
        town.to_owned(),
        measured.to_owned(),
        format!("{} dB", opt.antenna_db),
        format!("{} dB", opt.building_db),
    ];
    let (titles, mut tables) = slots.split_at(fields.len());
    for cell in titles {
        sheet
            .cell_mut((cell.column, cell.row))
            .set_value_string(&fields[cell.role as usize]);
    }
    while let Some((total, rest)) = tables.split_first() {
        let n = rest.iter().take_while(|slot| slot.role == 5).count();
        let rows = &rest[..n];
        tables = &rest[n..];
        let tech = table_name(total.tech);
        let mut stats = data
            .iter()
            .filter(|s| s.technology == tech)
            .collect::<Vec<_>>();
        stats.sort_by_key(|s| (s.mcc, s.mnc));
        let networks = stats.iter().map(|s| (s.mcc, s.mnc)).collect::<Vec<_>>();
        let indices = bind(tech, rows, &networks, warnings)?;
        let first = stats.first().context("Chýbajú výsledky pre tabuľku.")?;
        sheet
            .cell_mut((total.column, total.row))
            .set_value_string(format!("{}/{}", first.zones, first.residents));
        let mut buffer = [0.0; 8];
        for (slot, index) in rows.iter().zip(indices) {
            let s = stats[index];
            let values = &mut buffer[..slot.width as usize];
            blood::workbook_area(&blood::Totals::from(&s.totals), values);
            for (offset, &value) in values.iter().enumerate() {
                sheet
                    .cell_mut((slot.column + offset as u32, slot.row))
                    .set_value_number(value);
            }
            preview.push(WorkbookRow::Area {
                row: slot.row,
                stats: s.clone(),
            });
        }
    }
    if opt.technology == Technology::Lte {
        warnings.push(
            "Tabuľka 5G NR vychádza z príznaku NR a prahov LTE. Priame 5G sa nemeralo.".into(),
        );
    }
    Ok(())
}

pub(super) fn check(c: &Config, stations: usize, stop: &Cancellation) -> Result<()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let book = template::open(&c.coverage.template_path, stop)
            .context("Nedá sa načítať šablóna XLSX.")?;
        stop.check()?;
        layout(
            book.sheet(0).context("V šablóne chýba prvý hárok.")?,
            &c.coverage,
            (c.task() == Mode::Points).then_some(stations),
            true,
            stop,
        )?;
        Ok(())
    }))
    .map_err(|_| {
        anyhow::anyhow!(
            "Šablónu XLSX sa nepodarilo prečítať. Skontrolujte, či ju viete otvoriť v Exceli."
        )
    })?
}

pub(super) fn write(
    c: &Config,
    surveys: &[&Survey],
    out: &mut Summary,
    file: &mut tempfile::NamedTempFile,
    stop: &Cancellation,
) -> Result<()> {
    // A malformed workbook can cause a third-party reader panic. Discard
    // staged files just as on an ordinary validation or serialization error.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut book = template::open(&c.coverage.template_path, stop)
            .context("Nedá sa načítať šablóna XLSX.")?;
        stop.check()?;
        let sheet = book.sheet_mut(0).context("V šablóne chýba prvý hárok.")?;
        let points = c.task() == Mode::Points;
        let slots = layout(
            sheet,
            &c.coverage,
            points.then_some(surveys[0].sites.len()),
            false,
            stop,
        )?;
        let warnings = &mut out.diagnostics.as_mut().unwrap().warnings;
        if points {
            station_form(
                sheet,
                &slots,
                surveys[0],
                &mut out.workbook_rows,
                warnings,
                stop,
            )?;
        } else {
            area_form(
                sheet,
                &slots,
                &c.coverage,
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
    }))
    .map_err(|_| anyhow::anyhow!("Nepodarilo sa spracovať zošit. Skontroluj šablónu XLSX."))?
}
