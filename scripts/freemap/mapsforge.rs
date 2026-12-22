//! Reader for the non-debug Mapsforge v5 export distributed by Freemap.
//! https://github.com/mapsforge/mapsforge/blob/master/docs/Specification-Binary-Map-File.md
//! The desktop application never needs to parse an external map file.
use anyhow::{Context, Result, bail, ensure};
use measurements::projection::Point;
use std::f64::consts::PI;

struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (part, rest) = self.0.split_at_checked(n).context("truncated map")?;
        self.0 = rest;
        Ok(part)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn word(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into()?))
    }
    fn int(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into()?))
    }
    fn long(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into()?))
    }
    fn number(&mut self, signed: bool) -> Result<i32> {
        // VBE-S puts the magnitude's sign on bit 6 of the last byte.
        let mut v = 0i64;
        for shift in [0, 7, 14, 21, 28] {
            let b = self.byte()?;
            if b < 128 {
                let last = if signed { b & 63 } else { b };
                v |= i64::from(last) << shift;
                return Ok(if signed && b & 64 != 0 { -v } else { v }.try_into()?);
            }
            v |= i64::from(b & 127) << shift;
        }
        bail!("invalid variable length integer")
    }
    fn count(&mut self) -> Result<usize> {
        Ok(self.number(false)? as usize)
    }
    fn text(&mut self) -> Result<&'a str> {
        let n = self.count()?;
        Ok(std::str::from_utf8(self.take(n)?)?)
    }
    fn optional(&mut self, flag: u8, mask: u8) -> Result<&'a str> {
        Ok(if flag & mask == 0 {
            ""
        } else {
            self.text()?.split('\r').next().unwrap_or("")
        })
    }
    fn dictionary(&mut self) -> Result<Vec<(&'a str, &'a str)>> {
        (0..self.word()?)
            .map(|_| self.text()?.split_once('=').context("tag without value"))
            .collect()
    }
    fn tags(&mut self, dictionary: &[(&'a str, &'a str)]) -> Result<Tags<'a>> {
        let header = self.byte()?;
        let n = usize::from(header & 15);
        let mut tags = Tags::default();
        for entry in &mut tags.entries[..n] {
            *entry = *dictionary.get(self.count()?).context("unknown tag id")?;
        }
        // All tag IDs precede all variable values, in the same order.
        for (key, value) in &mut tags.entries[..n] {
            let number = match *value {
                "%s" => {
                    *value = self.text()?;
                    continue;
                }
                "%b" => self.byte()? as i8 as i32,
                "%h" => self.word()? as i16 as i32,
                "%i" => self.int()?,
                "%f" => f32::from_bits(self.int()? as u32).round() as i32,
                _ => continue,
            };
            if *key == "ele" {
                tags.elevation = Some(number);
            }
        }
        tags.len = n;
        let flags = self.byte()?;
        tags.flags = flags;
        tags.name = self.optional(flags, 128)?;
        tags.house = self.optional(flags, 64)?;
        Ok(tags)
    }
}

#[derive(Default)]
pub struct Tags<'a> {
    entries: [(&'a str, &'a str); 15],
    len: usize,
    flags: u8,
    pub name: &'a str,
    pub reference: &'a str,
    pub house: &'a str,
    pub elevation: Option<i32>,
}

impl<'a> Tags<'a> {
    pub fn all(&self) -> &[(&'a str, &'a str)] {
        &self.entries[..self.len]
    }
    pub fn get(&self, key: &str) -> &'a str {
        self.all().iter().find(|t| t.0 == key).map_or("", |t| t.1)
    }
}

// Degrees, longitude before latitude. A way can be clipped by the map writer
// with an overlap around its original block. The core is owned exactly once.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

pub struct Block<'a> {
    pub bounds: Rect,
    bytes: &'a [u8],
    levels: u8,
}

pub struct Map<'a> {
    poi: Vec<(&'a str, &'a str)>,
    way: Vec<(&'a str, &'a str)>,
    pub blocks: Vec<Block<'a>>,
    pub stamp: u64,
}

impl<'a> Map<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self> {
        let mut file = Input(bytes);
        ensure!(
            file.take(20)? == b"mapsforge binary OSM",
            "invalid Mapsforge magic"
        );
        let size = usize::try_from(file.int()?)?;
        let mut header = Input(file.take(size)?);
        ensure!(
            header.int()? == 5 && header.long()? == bytes.len() as u64,
            "expected complete v5 map"
        );
        let stamp = header.long()?;
        let mut degree = || -> Result<_> { Ok(f64::from(header.int()?) / 1e6) };
        let (south, west, north, east) = (degree()?, degree()?, degree()?, degree()?);
        ensure!(
            south < north && west < east && south > 45. && north < 51. && west > 14. && east < 25.,
            "expected Slovakia"
        );
        ensure!(header.word()? == 256 && header.text()? == "Mercator");
        let flags = header.byte()?;
        ensure!(flags & 128 == 0, "debug maps are unsupported");
        if flags & 64 != 0 {
            header.take(8)?;
        }
        if flags & 32 != 0 {
            header.byte()?;
        }
        for mask in [16, 8, 4] {
            header.optional(flags, mask)?;
        }
        let poi = header.dictionary()?;
        let way = header.dictionary()?;
        let mut blocks = Vec::new();
        // Rebuild every display scale from the most detailed interval only.
        // Mixing the original intervals would draw the same way several times.
        let n = header.byte()?;
        for i in 0..n {
            let (z, min, max) = (header.byte()?, header.byte()?, header.byte()?);
            let start = usize::try_from(header.long()?)?;
            let len = usize::try_from(header.long()?)?;
            if i + 1 != n {
                continue;
            }
            ensure!((10..=14).contains(&z) && min <= max && max <= 30);
            let sub = bytes
                .get(start..)
                .and_then(|b| b.get(..len))
                .context("invalid subfile")?;
            let side = f64::from(1u32 << z);
            let x = |v: f64| ((0.5 + v / 360.) * side) as usize;
            let y = |v: f64| ((0.5 - v.to_radians().tan().asinh() / (2. * PI)) * side) as usize;
            let lon = |x: usize| (x as f64 / side - 0.5) * 360.;
            let lat = |y: usize| {
                ((1. - 2. * y as f64 / side) * PI)
                    .sinh()
                    .atan()
                    .to_degrees()
            };
            let columns = x(east) - x(west) + 1;
            let count = columns * (y(south) - y(north) + 1);
            let mut index = Input(sub);
            let mut offsets = Vec::with_capacity(count + 1);
            for _ in 0..count {
                let value = index
                    .take(5)?
                    .iter()
                    .fold(0u64, |acc, &b| acc << 8 | u64::from(b));
                offsets.push(usize::try_from(value & ((1 << 39) - 1))?);
            }
            offsets.push(len);
            ensure!(offsets[0] == count * 5);
            for (j, pair) in offsets.windows(2).enumerate() {
                let data = sub.get(pair[0]..pair[1]).context("bad tile offset")?;
                if !data.is_empty() {
                    let col = x(west) + j % columns;
                    let row = y(north) + j / columns;
                    blocks.push(Block {
                        bounds: Rect {
                            west: lon(col),
                            east: lon(col + 1),
                            north: lat(row),
                            south: lat(row + 1),
                        },
                        bytes: data,
                        levels: max - min + 1,
                    });
                }
            }
        }
        ensure!(header.0.is_empty() && !blocks.is_empty());
        Ok(Self {
            poi,
            way,
            blocks,
            stamp,
        })
    }
}

impl Block<'_> {
    pub fn read(
        &self,
        map: &Map<'_>,
        mut visit: impl FnMut(&Tags<'_>, &[Point], bool),
    ) -> Result<()> {
        let mut data = Input(self.bytes);
        let mut pois = 0;
        let mut ways = 0;
        for _ in 0..self.levels {
            pois += data.count()?;
            ways += data.count()?;
        }
        let size = data.count()?;
        let mut points = Input(data.take(size)?);
        let origin = self.bounds;
        let point =
            |x: i64, y: i64| Point(origin.west + x as f64 / 1e6, origin.north + y as f64 / 1e6);
        for _ in 0..pois {
            let (y, x) = (points.number(true)?, points.number(true)?);
            let mut tags = points.tags(&map.poi)?;
            if tags.flags & 32 != 0 {
                tags.elevation = Some(points.number(true)?);
            }
            visit(&tags, &[point(x.into(), y.into())], false);
        }
        ensure!(points.0.is_empty(), "misaligned POI block");
        let mut path = vec![];
        for i in 0..ways {
            let size = data.count()?;
            let mut way = Input(data.take(size)?);
            way.word()?; // subtile visibility bitmap
            let mut tags = way.tags(&map.way)?;
            let flags = tags.flags;
            tags.reference = way.optional(flags, 32)?;
            if flags & 16 != 0 {
                way.number(true)?;
                way.number(true)?;
            }
            let groups = if flags & 8 != 0 { way.count()? } else { 1 };
            for _ in 0..groups {
                let rings = way.count()?;
                for ring in 0..rings {
                    let count = way.count()?;
                    ensure!((2..=65536).contains(&count));
                    path.clear();
                    let (mut y, mut x) =
                        (i64::from(way.number(true)?), i64::from(way.number(true)?));
                    let (mut dx, mut dy) = (0, 0);
                    path.push(point(x, y));
                    for _ in 1..count {
                        let (dlat, dlon) =
                            (i64::from(way.number(true)?), i64::from(way.number(true)?));
                        dy = if flags & 4 != 0 { dy + dlat } else { dlat };
                        dx = if flags & 4 != 0 { dx + dlon } else { dlon };
                        y += dy;
                        x += dx;
                        path.push(point(x, y));
                    }
                    visit(&tags, &path, ring > 0);
                }
            }
            ensure!(way.0.is_empty(), "misaligned way {i}");
        }
        ensure!(data.0.is_empty(), "trailing bytes in map block");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_and_unsigned_integers_use_distinct_final_bytes() {
        let mut t = Input(&[0x41, 0x41, 0xde, 0xc0, 0x01, 0x80, 0x80, 0x80, 0x80, 0x80]);
        assert_eq!(t.number(true).unwrap(), -1);
        assert_eq!(t.count().unwrap(), 65);
        assert_eq!(t.number(true).unwrap(), 24670);
        assert!(t.count().is_err());
        assert!(t.count().is_err());
    }
    #[test]
    fn reject_invalid_headers() {
        assert!(Map::open(&[]).is_err());
        assert!(Map::open(b"mapsforge binary OSM\0\0\0\x01\0").is_err());
    }
}
