//! Device files do not declare their encoding. Prefer valid UTF-8, recognise
//! common Slovak Windows/ISO letters, and allow explicit per-file corrections.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Default, Debug, Clone, Copy, Hash, PartialEq, Eq, Deserialize, Serialize)]
pub enum Encoding {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "utf-8", alias = "utf8")]
    Utf8,
    #[serde(rename = "cp1250", alias = "windows-1250")]
    Windows1250,
    #[serde(rename = "iso-8859-2", alias = "latin2")]
    Latin2,
    #[serde(rename = "iso-8859-1", alias = "latin1")]
    Latin1,
}

impl Encoding {
    pub const ALL: [Self; 5] = [
        Self::Auto,
        Self::Utf8,
        Self::Windows1250,
        Self::Latin2,
        Self::Latin1,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automaticky",
            Self::Utf8 => "UTF-8",
            Self::Windows1250 => "CP1250",
            Self::Latin2 => "ISO-8859-2",
            Self::Latin1 => "ISO-8859-1",
        }
    }

    fn legacy(bytes: &[u8]) -> Self {
        // ISO-8859-1 accepts *every* byte, so trying its decoder first would
        // silently corrupt both Windows-1250 and ISO-8859-2 measurement labels.
        let mut iso = 0;
        let mut windows = 0;
        let mut western = 0;
        for (i, &b) in bytes.iter().enumerate() {
            if b.is_ascii() {
                continue;
            }
            if (0x80..0xa0).contains(&b) {
                return Self::Windows1250;
            }
            // Avoid treating ©, µ, ° etc. in metadata as letters in a word.
            let in_word = i > 0 && bytes[i - 1].is_ascii_alphabetic()
                || bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic);
            if in_word {
                match b {
                    0xa5 | 0xb9 | 0xbc | 0xbe => windows += 1,
                    0xa1 | 0xa6 | 0xa9 | 0xab | 0xae | 0xb1 | 0xb5 | 0xb6 | 0xbb => iso += 1,
                    0xc3 | 0xc5 | 0xd8 | 0xe3 | 0xe5 | 0xf8 | 0xf1 => western += 1,
                    _ => {}
                }
            }
        }
        if iso > windows {
            Self::Latin2
        } else if western > windows {
            Self::Latin1
        } else {
            Self::Windows1250
        }
    }

    pub(crate) fn detect(raw: &[u8]) -> Self {
        match std::str::from_utf8(raw) {
            Ok(_) => Self::Utf8,
            Err(e) => {
                let start = e.valid_up_to().saturating_sub(1);
                Self::legacy(&raw[start..raw.len().min(start + (1 << 20))])
            }
        }
    }

    pub(crate) fn decode(self, raw: &[u8]) -> Result<Cow<'_, str>> {
        if self == Self::Utf8 || raw.is_ascii() {
            return Ok(Cow::Borrowed(std::str::from_utf8(raw)?));
        }
        let charset = match self {
            Self::Auto => return Self::detect(raw).decode(raw),
            Self::Latin1 => return Ok(Cow::Owned(raw.iter().copied().map(char::from).collect())),
            Self::Latin2 => encoding_rs::ISO_8859_2,
            Self::Windows1250 => encoding_rs::WINDOWS_1250,
            Self::Utf8 => unreachable!(),
        };
        let (text, invalid) = charset.decode_without_bom_handling(raw);
        ensure!(!invalid, "Neplatné znaky pre {}", self.label());
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_recognizes_device_text() {
        let local = "Žilina, Šaľa a Čadca";
        for (encoding, codec) in [
            (Encoding::Windows1250, encoding_rs::WINDOWS_1250),
            (Encoding::Latin2, encoding_rs::ISO_8859_2),
        ] {
            let bytes = codec.encode(local).0.into_owned();
            assert!(Encoding::Utf8.decode(&bytes).is_err());
            assert_eq!(Encoding::detect(&bytes), encoding);
            assert_eq!(Encoding::Auto.decode(&bytes).unwrap(), local);
        }
        let western = b"Troms\xf8, Stra\xdfe";
        assert_eq!(Encoding::detect(western), Encoding::Latin1);
        assert_eq!(Encoding::Auto.decode(western).unwrap(), "Tromsø, Straße");
        assert_eq!(Encoding::detect(local.as_bytes()), Encoding::Utf8);
        assert_eq!(Encoding::Auto.decode(local.as_bytes()).unwrap(), local);
    }
    #[test]
    fn ambiguous_byte_can_be_read_either_way() {
        assert_eq!(Encoding::Latin1.decode(&[0xe8]).unwrap(), "è");
        assert_eq!(Encoding::Windows1250.decode(&[0xe8]).unwrap(), "č");
    }
}
