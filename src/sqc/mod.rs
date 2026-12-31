//! Direct import of the ROMES LTE / NR scanner layout. Keep the vendor
//! format at the input boundary: filters, maps and calculations see the same
//! columns as on CSV input. No side files or instrument software required.
use super::{FrequencyInput, Schema, Technology, local_fields, record::Record};
use crate::blood;
use anyhow::{Context, Result, bail, ensure};
use std::{fs, path::Path};

mod archive;
mod output;
#[cfg(test)]
mod tests;
use archive::{LTE, NR};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub enum SqcStream {
    #[default]
    #[serde(rename = "lte")]
    Lte,
    #[serde(rename = "5g")]
    Nr,
}
impl SqcStream {
    pub fn technology(self) -> Technology {
        match self {
            Self::Lte => Technology::Lte,
            Self::Nr => Technology::Sa,
        }
    }
    fn device(self) -> u16 {
        match self {
            Self::Lte => LTE,
            Self::Nr => NR,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Lte => "LTE",
            Self::Nr => "5G NR",
        }
    }
}
pub fn is_sqc(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sqc"))
}

impl FrequencyInput {
    /// Create a physical-frequency input for one scanner returned by preview_sqc.
    pub fn from_sqc(path: &str, schema: &Schema) -> Self {
        Self {
            file_path: path.into(),
            technology: schema.technology.clone(),
            frequency_column: if schema.technology == "lte" {
                "Frequency"
            } else {
                "SSRef"
            }
            .into(),
            plmn_column: String::new(),
        }
    }
}

pub fn preview_sqc(path: &str) -> Result<Vec<Schema>> {
    let (info, _) =
        archive::scan(path, true, None, &|_| Ok(())).with_context(|| path.to_owned())?;
    let mut schemas = Vec::new();
    for stream in [SqcStream::Lte, SqcStream::Nr] {
        if info.supports(stream) {
            info.validate(stream)?;
            schemas.push(output::schema(stream, info.start)?);
        }
    }
    ensure!(
        !schemas.is_empty(),
        "V SQC chýba podporovaný skener LTE alebo 5G NR."
    );
    Ok(schemas)
}

pub(super) fn read(
    path: &str,
    technology: Technology,
    preview: bool,
    report: &dyn Fn(f64) -> Result<()>,
    emit: impl FnMut(Record, i64),
) -> Result<Schema> {
    let stream = match technology {
        Technology::Gsm => {
            bail!("SQC sa dá načítať pre LTE a 5G NR. Pre GSM vyberte samostatné meranie CSV.")
        }
        Technology::Lte => SqcStream::Lte,
        Technology::Sa | Technology::Nsa => SqcStream::Nr,
    };
    let (info, scanner) = archive::scan(path, preview, Some(stream), report)?;
    let schema = output::schema(stream, info.start)?;
    if !preview {
        let rows = output::emit(&scanner, stream, info.start, report, emit)?;
        ensure!(rows > 0, "SQC neobsahuje merania {}.", stream.label());
        report(1.)?;
    }
    Ok(schema)
}
