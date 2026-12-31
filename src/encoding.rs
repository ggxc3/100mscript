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

    pub(crate) fn detect(raw: &[u8]) -> Self {
        match crate::blood::charset(raw) {
            1 => Self::Latin1,
            2 => Self::Latin2,
            3 => Self::Utf8,
            _ => Self::Windows1250,
        }
    }

    pub(crate) fn decode(self, raw: &[u8]) -> Result<Cow<'_, str>> {
        if self == Self::Utf8 || raw.is_ascii() {
            return Ok(Cow::Borrowed(std::str::from_utf8(raw)?));
        }
        let encoding = match self {
            Self::Auto => return Self::detect(raw).decode(raw),
            Self::Latin1 => 1,
            Self::Latin2 => 2,
            Self::Windows1250 => 0,
            Self::Utf8 => unreachable!(),
        };
        // At most three UTF-8 bytes for each supported legacy scalar.
        let mut bytes = vec![0; raw.len() * 3];
        let n = crate::blood::decode_legacy(raw, encoding, &mut bytes);
        ensure!(n != u64::MAX, "Neplatné znaky pre {}", self.label());
        bytes.truncate(n as usize);
        Ok(Cow::Owned(String::from_utf8(bytes)?))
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

    #[test]
    fn legacy_tables_cover_every_byte_and_auto_prioritizes_valid_utf8() {
        let bytes: Vec<_> = (0..=255).collect();
        for (enc, reference) in [
            (Encoding::Windows1250, encoding_rs::WINDOWS_1250),
            (Encoding::Latin2, encoding_rs::ISO_8859_2),
        ] {
            let (expected, invalid) = reference.decode_without_bom_handling(&bytes);
            assert!(!invalid);
            assert_eq!(enc.decode(&bytes).unwrap(), expected);
        }
        assert_eq!(
            Encoding::detect(&[b'a', 0xc3, 0xc3, b'x', 0xa5]),
            Encoding::Latin1
        );
        let latin1: String = bytes.iter().copied().map(char::from).collect();
        assert_eq!(Encoding::Latin1.decode(&bytes).unwrap(), latin1);
        for prefix in [0, 1, 16, 63, 64, 65, 257, 4096] {
            let mut s = vec![b'x'; prefix];
            s.extend_from_slice("Čítanie".as_bytes());
            assert_eq!(Encoding::detect(&s), Encoding::Utf8);
            s.extend_from_slice(&[0xa1, b'a']);
            assert_eq!(Encoding::detect(&s), Encoding::Latin2);
        }
    }
}
