//! The subset of the ROMES export consumed by the application, including
//! all six selectable NR signal pairs. Do not invent missing network IDs.
use super::*;

const GPS_COLUMNS: &str = "Date;Time;UTC;Latitude;Longitude;Altitude;Speed";
const LTE_COLUMNS: &str =
    "EARFCN;Frequency;PCI;MCC;MNC;TAC;CI;eNodeB-ID;cellID;BW;Power;SINR;RSRP;RSRQ;5G NR";
const NR_COLUMNS: &str =
    "NR-ARFCN;SSRef;PCI;SSB Idx;SSB Idx Mod8;MCC;MNC;LAC;RNC-CellID(H);RNC-CellID(D)";
const COMPONENTS: [&str; 6] = ["SSS", "DM_RS", "PBCH", "PSS", "SSS_PBCH", "SS_PBCH"];

pub(super) fn schema(stream: SqcStream, start: i64) -> Result<Schema> {
    let mut header = format!(
        "{GPS_COLUMNS};{}",
        if stream == SqcStream::Lte {
            LTE_COLUMNS
        } else {
            NR_COLUMNS
        }
    );
    if stream == SqcStream::Nr {
        for name in COMPONENTS {
            for field in ["SINR", "RSRP", "RSRQ", "RePower"] {
                header.push_str(&format!(";{name}-{field}"));
            }
        }
        header.push_str(";Add. PLMNs;extra_col_1");
    }
    Ok(Schema {
        sample_date: Some(local_fields(start)?[0].clone()),
        technology: if stream == SqcStream::Lte {
            "lte"
        } else {
            "5g"
        }
        .into(),
        columns: header.split(';').map(str::to_owned).collect(),
        header,
        header_line: 0,
        encoding: "sqc".into(),
    })
}

pub(super) struct Writer<'a, F> {
    pub context: &'a ContextData,
    pub rows: usize,
    start: i64,
    emit: F,
    second: i64,
    date: String,
    time: String,
}
fn db(row: &mut Record, level: Option<i16>) {
    if let Some(v) = level.filter(|&v| v != i16::MAX) {
        row.push_field(&format!("{:.2}", f64::from(v) / 100.));
    } else {
        row.push_field("");
    }
}
fn blanks(row: &mut Record, n: usize) {
    for _ in 0..n {
        row.push_field("");
    }
}

impl<'a, F: FnMut(Record, i64)> Writer<'a, F> {
    pub fn new(start: i64, context: &'a ContextData, emit: F) -> Self {
        Self {
            start,
            context,
            rows: 0,
            emit,
            second: i64::MIN,
            date: String::new(),
            time: String::new(),
        }
    }
    fn begin(&mut self, at: Moment, ms: u32, nr: bool) -> Result<Record> {
        let when = self.start + i64::from(ms);
        let second = when.div_euclid(1000);
        if self.second != second {
            let [date, time] = local_fields(when)?;
            self.second = second;
            self.date = date;
            self.time = time[..8].to_owned();
        }
        let mut row = if nr {
            Record::with_capacity(320, 43)
        } else {
            Record::with_capacity(160, 22)
        };
        row.push_field(&self.date);
        row.push_field(&format!("{}.{:03}", self.time, when.rem_euclid(1000)));
        row.push_field(&second.to_string());
        if let Some(gps) = self.context.fix(at) {
            if gps.lat.abs() <= 90. && gps.lon.abs() <= 180. {
                row.push_field(&format!("{:.6}", gps.lat));
                row.push_field(&format!("{:.6}", gps.lon));
            } else {
                blanks(&mut row, 2);
            }
            for val in [gps.altitude, gps.speed] {
                if val.is_finite() && val.abs() < 1e6 {
                    // Legacy ROMES rounds exact half-cent values away from
                    // zero. Only odd eighths are exact binary ties here.
                    let rounded = if (val * 4.).fract().abs() == 0.5 {
                        (val * 100.).round() / 100.
                    } else {
                        val
                    };
                    row.push_field(&format!("{rounded:.2}"));
                } else {
                    row.push_field("");
                }
            }
        } else {
            blanks(&mut row, 4);
        }
        Ok(row)
    }
    fn network(&self, row: &mut Record, cell: Cell, nr: bool) {
        if let Some(n) = self.context.networks.get(&cell) {
            for v in [u32::from(n.mcc), u32::from(n.mnc), n.area] {
                row.push_field(&v.to_string());
            }
            if nr {
                let (high, low) = (n.cid >> 24, n.cid & 0x00ff_ffff);
                row.push_field(&format!("{high:X}-{low:X}"));
                row.push_field(&format!("{high}-{low}"));
            } else {
                for v in [n.cid, n.cid >> 8, n.cid & 255] {
                    row.push_field(&v.to_string());
                }
            }
        } else {
            blanks(row, if nr { 5 } else { 6 });
        }
    }
    pub fn lte(
        &mut self,
        at: Moment,
        cell: Cell,
        s: lte::Signal,
        bw: u16,
        flag: &str,
    ) -> Result<()> {
        let mut row = self.begin(at, at.0, false)?;
        row.push_field(&lte::earfcn(cell.hz)?.to_string());
        row.push_field(&cell.hz.to_string());
        row.push_field(&cell.pci.to_string());
        self.network(&mut row, cell, false);
        row.push_field(match bw {
            6 => "1.40",
            15 => "3.00",
            25 => "5.00",
            50 => "10.00",
            75 => "15.00",
            100 => "20.00",
            _ => "",
        });
        for v in [s.power, s.sinr, s.rsrp, s.rsrq] {
            db(&mut row, v);
        }
        row.push_field(flag);
        (self.emit)(row, self.start + i64::from(at.0));
        self.rows += 1;
        Ok(())
    }
    pub fn nr(
        &mut self,
        at: Moment,
        ms: u32,
        cell: Cell,
        ssb: u8,
        signals: nr::Signals,
    ) -> Result<()> {
        let mut row = self.begin(at, ms, true)?;
        row.push_field(&nr::arfcn(cell.hz)?.to_string());
        row.push_field(&cell.hz.to_string());
        row.push_field(&cell.pci.to_string());
        row.push_field(&ssb.to_string());
        row.push_field(&(ssb % 8).to_string());
        self.network(&mut row, cell, true);
        for value in signals {
            if let Some(s) = value {
                for v in [s.sinr, s.rsrp, s.rsrq, s.power] {
                    db(&mut row, Some(v));
                }
            } else {
                blanks(&mut row, 4);
            }
        }
        if let Some((mcc, mnc)) = self.context.networks.get(&cell).and_then(|n| n.extra) {
            row.push_field("1");
            row.push_field(&format!("{mcc}/{mnc}"));
        } else {
            blanks(&mut row, 2);
        }
        (self.emit)(row, self.start + i64::from(ms));
        self.rows += 1;
        Ok(())
    }
}
