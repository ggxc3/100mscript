//! Most device rows are a few hundred bytes but have 40-100 fields.
//! Store one string and two bytes per field boundary for these rows. Keep
//! the regular CSV representation for wide diagnostic records without
//! imposing an artificial maximum on a line or an edited field.
use csv::StringRecord;
#[derive(Clone)]
pub(super) enum Record {
    Short { text: String, ends: Vec<u16> },
    Wide(StringRecord),
}

impl Default for Record {
    fn default() -> Self {
        Self::with_capacity(0, 0)
    }
}

impl Record {
    /// Lend the compact record to Blood without copying or reparsing a line.
    /// Only exceptionally wide diagnostic rows need a u32 offset table.
    pub fn fields<R>(&self, f: impl FnOnce(&[u8], &[u16], &[u32]) -> R) -> R {
        match self {
            Self::Short { text, ends } => f(text.as_bytes(), ends, &[]),
            Self::Wide(r) => {
                let mut n = 0;
                let ends = r
                    .iter()
                    .map(|s| {
                        n += s.len();
                        u32::try_from(n).expect("record >4 GiB")
                    })
                    .collect::<Vec<_>>();
                f(r.as_slice().as_bytes(), &[], &ends)
            }
        }
    }

    pub fn from_fields(text: &str, ends: &[u32]) -> Self {
        if text.len() <= u16::MAX as usize {
            return Self::Short {
                text: text.to_owned(),
                ends: ends.iter().map(|&i| i as u16).collect(),
            };
        }
        let mut record = StringRecord::with_capacity(text.len(), ends.len());
        let mut previous = 0;
        for &end in ends {
            record.push_field(&text[previous..end as usize]);
            previous = end as usize;
        }
        Self::Wide(record)
    }

    pub fn with_capacity(bytes: usize, fields: usize) -> Self {
        if bytes > u16::MAX as usize {
            Self::Wide(StringRecord::with_capacity(bytes, fields))
        } else {
            Self::Short {
                text: String::with_capacity(bytes),
                ends: Vec::with_capacity(fields),
            }
        }
    }

    pub fn get(&self, i: usize) -> Option<&str> {
        match self {
            Self::Short { text, ends } => {
                let end = *ends.get(i)? as usize;
                let start = if i == 0 { 0 } else { ends[i - 1] as usize };
                Some(&text[start..end])
            }
            Self::Wide(data) => data.get(i),
        }
    }

    pub fn push_field(&mut self, field: &str) {
        match self {
            Self::Short { text, ends } => {
                if let Ok(end) = u16::try_from(text.len() + field.len()) {
                    text.push_str(field);
                    ends.push(end);
                } else {
                    let mut wide =
                        StringRecord::with_capacity(text.len() + field.len(), ends.len() + 1);
                    for i in 0..ends.len() {
                        wide.push_field(self.get(i).unwrap());
                    }
                    wide.push_field(field);
                    *self = Self::Wide(wide);
                }
            }
            Self::Wide(data) => data.push_field(field),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Short { ends, .. } => ends.len(),
            Self::Wide(data) => data.len(),
        }
    }

    pub fn bytes(&self) -> usize {
        match self {
            Self::Short { text, .. } => text.len(),
            Self::Wide(data) => data.as_slice().len(),
        }
    }

    pub fn replace_in_place(&mut self, changes: &[(usize, String)]) -> bool {
        if !changes
            .iter()
            .all(|(i, v)| self.get(*i).is_some_and(|s| s.len() == v.len()))
        {
            return false;
        }
        let Self::Short { text, ends } = self else {
            return false;
        };
        for (i, v) in changes {
            let end = ends[*i] as usize;
            text.replace_range(end - v.len()..end, v);
        }
        true
    }
}

#[test]
fn promotion_preserves_fields_and_utf8_boundaries() {
    let mut record = Record::default();
    for field in ["č", "", "initial", "one"] {
        record.push_field(field);
    }
    assert!(record.replace_in_place(&[(0, "ä".to_owned()), (3, "two".to_owned())]));
    assert!(!record.replace_in_place(&[(2, "short".to_owned())]));
    let diagnostic = "ľ".repeat(90_000);
    record.push_field(&diagnostic);
    record.push_field("end");
    assert_eq!(record.len(), 6);
    assert_eq!(record.get(0), Some("ä"));
    assert_eq!(record.get(1), Some(""));
    assert_eq!(record.get(2), Some("initial"));
    assert_eq!(record.get(3), Some("two"));
    assert_eq!(record.get(4), Some(diagnostic.as_str()));
    assert_eq!(record.get(5), Some("end"));
    assert_eq!(record.get(usize::MAX), None);
}
