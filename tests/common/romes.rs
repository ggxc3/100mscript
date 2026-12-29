//! Entirely synthetic, intentionally tiny ROMES scanner frames. Shared by
//! the public CLI/engine tests and the desktop's virtual GPUI window.
use std::io::{Cursor, Write};

fn word(b: &mut [u8], i: usize, n: u16) {
    b[i..i + 2].copy_from_slice(&n.to_le_bytes());
}
fn int(b: &mut [u8], i: usize, n: u32) {
    b[i..i + 4].copy_from_slice(&n.to_le_bytes());
}
fn real(b: &mut [u8], i: usize, n: f64) {
    b[i..i + 8].copy_from_slice(&n.to_le_bytes());
}
fn block(slot: u16, device: u16, flags: u16, len: usize) -> Vec<u8> {
    let mut b = vec![0; len];
    word(&mut b, 0, 0xaffe);
    word(&mut b, 2, slot);
    int(&mut b, 4, len as u32);
    word(&mut b, 8, device);
    word(&mut b, 10, flags);
    int(&mut b, len - 4, len as u32);
    b
}
fn header() -> Vec<u8> {
    let mut b = block(0, 1300, 0x900f, 768);
    int(&mut b, 12, 0x9655c121);
    int(&mut b, 16, 144);
    int(&mut b, 24, 3);
    for (i, id) in [8013, 8025, 1000].into_iter().enumerate() {
        int(&mut b, 28 + i * 48, 48);
        word(&mut b, 36 + i * 48, id);
    }
    for (i, k) in [2026, 2, 1, 16, 7, 0, 0, 900].into_iter().enumerate() {
        word(&mut b, 768 - 184 + i * 2, k);
    }
    b
}
fn config(nr: bool) -> Vec<u8> {
    let mut b = if nr {
        block(2, 8025, 7, 384)
    } else {
        block(1, 8013, 0x407, 384)
    };
    int(&mut b, 40, 1);
    real(&mut b, 72, if nr { 2_120_000_000.0 } else { 806_000_000.0 });
    b
}
fn fix(ms: u32, lon: f64, interpolated: bool) -> Vec<u8> {
    let mut b = if interpolated {
        block(3, 1000, 0x817, 128)
    } else {
        block(3, 1000, 0x2937, 192)
    };
    int(&mut b, 16, ms);
    real(&mut b, 20, 48.14);
    real(&mut b, 28, lon);
    real(&mut b, 36, 101.125);
    real(&mut b, if interpolated { 108 } else { 140 }, 32.12);
    b
}
fn info(nr: bool, ms: u32, kind: u32) -> Vec<u8> {
    let mut b = if nr {
        block(2, 8025, 0x80b, 232)
    } else {
        block(1, 8013, 0x884b, 280)
    };
    int(&mut b, if nr { 16 } else { 20 }, ms);
    int(&mut b, if nr { 108 } else { 120 }, kind);
    let id = if nr { 65 } else { 7 };
    int(&mut b, 40, id);
    word(&mut b, if nr { 64 } else { 56 }, if nr { 12 } else { 11 });
    b[69] = 1;
    let base = if nr { 128 } else { 140 };
    int(&mut b, base - 4, 10);
    let p = if nr { 144 } else { 152 };
    int(&mut b, p, id);
    word(&mut b, p + 8, 231);
    word(&mut b, p + 10, 1);
    int(&mut b, p + 12, 3214);
    int(&mut b, p + if nr { 20 } else { 16 }, 81);
    b
}
fn lte(ms: u32) -> Vec<u8> {
    let mut b = block(1, 8013, 0x43db, 272);
    int(&mut b, 12, 0x30021);
    int(&mut b, 16, 0x4000111);
    int(&mut b, 20, ms);
    int(&mut b, 32, 36); // 4 padding bytes
    int(&mut b, 80, 1);
    int(&mut b, 88, 11);
    int(&mut b, 104, 2);
    int(&mut b, 108, 7);
    word(&mut b, 132, -8590i16 as u16);
    word(&mut b, 134, -1286i16 as u16);
    int(&mut b, 184, 2);
    for (i, signal) in [0u16, 1000].into_iter().enumerate() {
        word(&mut b, 196 + i * 8, -6500i16 as u16);
        word(&mut b, 198 + i * 8, signal);
    }
    b
}
fn ports(ms: u32) -> Vec<u8> {
    let mut b = block(1, 8013, 0x4b, 260);
    int(&mut b, 20, ms);
    int(&mut b, 40, 1);
    int(&mut b, 96, 2);
    for p in [104, 168] {
        int(&mut b, p, 7);
        word(&mut b, p + 6, 50);
        word(&mut b, p + 48, 11);
    }
    b
}
fn nr(ms: u32) -> Vec<u8> {
    let mut b = block(2, 8025, 0x48eb, 1292);
    int(&mut b, 16, ms);
    real(&mut b, 32, 2_119_985_000.);
    real(&mut b, 40, 3_600_000.);
    real(&mut b, 80, 10.);
    int(&mut b, 156, 6);
    int(&mut b, 928, 128);
    int(&mut b, 1056, 6);
    for (i, code) in [4, 5, 6, 7, 9, 8].into_iter().enumerate() {
        let p = 160 + i * 128;
        int(&mut b, p, 64);
        word(&mut b, p + 4, 12);
        word(&mut b, p + 6, code);
        real(&mut b, p + 16, 10.0025);
        int(&mut b, p + 36, i as u32);
        b[p + 44] = 3;
        let y = 1060 + 32 * i;
        word(&mut b, y + 12, -7200i16 as u16);
        word(&mut b, y + 14, 500 + code);
        word(&mut b, y + 16, (-9000i16 - code as i16) as u16);
        word(&mut b, y + 28, -1100i16 as u16);
    }
    b
}
pub fn stream() -> Vec<u8> {
    stream_with_lte_flag(1)
}

pub fn stream_with_lte_flag(flag: u8) -> Vec<u8> {
    let mut lte_info = info(false, 130, 12);
    lte_info[69] = flag;
    // Network metadata follows the measurements, GPS crosses a second,
    // a port-only report reuses LTE levels, and the second NR snapshot
    // occurs physically before the first one.
    [
        header(),
        config(false),
        config(true),
        fix(100, 17.10075, false),
        lte(110),
        nr(150),
        nr(109),
        fix(150, 17.10095, true),
        ports(160),
        lte_info,
        info(true, 180, 21),
    ]
    .concat()
}

pub fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
pub fn recording() -> Vec<u8> {
    archive(&[
        ("test.RSCMD", &stream()),
        ("RomesFileInfo.txt", b"synthetic"),
    ])
}

/// One scanner in the first slot and a GPS receiver in the second.
pub fn single_scanner(only_nr: bool) -> Vec<u8> {
    let mut h = header();
    int(&mut h, 16, 96);
    int(&mut h, 24, 2);
    word(&mut h, 36, if only_nr { 8025 } else { 8013 });
    word(&mut h, 84, 1000);
    let mut gps = fix(100, 17.10075, false);
    word(&mut gps, 2, 2);
    let mut stream = [h, gps].concat();
    for mut packet in [
        config(only_nr),
        if only_nr { nr(109) } else { lte(110) },
        info(only_nr, 130, if only_nr { 21 } else { 12 }),
    ] {
        word(&mut packet, 2, 1);
        stream.extend(packet);
    }
    archive(&[("standalone.rscmd", &stream)])
}

/// A longer deterministic drive for the browser vs native benchmark.
/// The separate GPUI suite uses the same helpers with shorter recordings.
#[allow(dead_code)]
pub fn drive(samples: u32) -> Vec<u8> {
    let mut frames = [
        header(),
        config(false),
        config(true),
        info(false, 10, 12),
        info(true, 11, 21),
    ]
    .concat();
    for i in 0..samples {
        let t = 100 + 500 * i;
        let x = 17.1 + (i % 4000).abs_diff(2000) as f64 * 0.0001;
        frames.extend(fix(t, x, false));
        frames.extend(lte(t + 5));
        frames.extend(nr(t + 8));
    }
    archive(&[("synthetic.rscmd", &frames)])
}
