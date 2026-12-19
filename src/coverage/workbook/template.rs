//! SpreadsheetML can be written with a default namespace or an explicit
//! prefix. umya-spreadsheet 3.1 expects unprefixed workbook and cell tags.
//! For prefixed templates present an equivalent in-memory input to its reader.
use super::*;
use quick_xml::{
    NsReader, Writer,
    events::{BytesEnd, Event},
    name::ResolveResult,
};
use std::io::{BufReader, Cursor, Read, Write};
use umya_spreadsheet::{Workbook, reader::xlsx};
use zip::{ZipArchive, ZipWriter};

const MAIN: &[u8] = b"http://schemas.openxmlformats.org/spreadsheetml/2006/main";

fn remove_prefix(xml: &[u8]) -> Result<Vec<u8>> {
    let mut reader = NsReader::from_reader(xml);
    let mut writer = Writer::new(Vec::with_capacity(xml.len()));
    let mut root = true;
    loop {
        let (ns, mut event) = reader.read_resolved_event()?;
        if matches!(event, Event::Eof) {
            break;
        }
        if matches!(ns, ResolveResult::Bound(n) if n.as_ref() == MAIN) {
            match &mut event {
                Event::Start(e) | Event::Empty(e) => {
                    let name = e.local_name().as_ref().to_vec();
                    e.set_name(&name);
                    if root && e.try_get_attribute("xmlns")?.is_none() {
                        e.push_attribute(("xmlns".as_bytes(), MAIN));
                    }
                    root = false;
                }
                Event::End(e) => {
                    *e = BytesEnd::new(String::from_utf8(e.local_name().as_ref().to_vec())?);
                }
                _ => {}
            }
        }
        writer.write_event(event)?;
    }
    Ok(writer.into_inner())
}

pub(super) fn open(path: &str, stop: &Cancellation) -> Result<Workbook> {
    let book = xlsx::read(path)?;
    if book.sheet(0).is_ok_and(|s| !s.cells().is_empty()) {
        return Ok(book);
    }
    let mut zip = ZipArchive::new(BufReader::new(fs::File::open(path)?))?;
    let mut normalized = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        stop.check()?;
        let mut part = zip.by_index(i)?;
        if matches!(
            part.name(),
            "xl/workbook.xml" | "xl/styles.xml" | "xl/sharedStrings.xml"
        ) || part.name().starts_with("xl/worksheets/") && part.name().ends_with(".xml")
        {
            normalized.start_file(part.name(), part.options())?;
            let mut xml = Vec::new();
            part.read_to_end(&mut xml)?;
            normalized.write_all(&remove_prefix(&xml)?)?;
        } else {
            normalized.raw_copy_file(part)?;
        }
    }
    Ok(xlsx::read_reader(normalized.finish()?, true)?)
}
