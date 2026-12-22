//! Developer-only conversion. Run with a local Freemap V5 Slovakia .map
//! and an empty destination directory. No download or build step at runtime.
mod features;
#[path = "../../src/desktop/map/basemap/format.rs"]
mod format;
mod geometry;
mod mapsforge;
mod overview;
mod relief;

use anyhow::{Context, Result, ensure};
use format::{ARCHIVES, KINDS, TileId, archive};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

fn save(out: &Path, id: usize, notice: &str, entries: &[(TileId, Vec<u8>)]) -> Result<()> {
    let dst = out.join(format!("freemap-{id}.zip"));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&dst)?);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(8))
        .last_modified_time(zip::DateTime::default());
    zip.start_file("ODbL.txt", options)?;
    zip.write_all(notice.as_bytes())?;
    for ((level, x, y), data) in entries {
        zip.start_file(format!("{level}/{x}/{y}"), options)?;
        zip.write_all(data)?;
    }
    zip.finish()?;
    println!(
        "{id}: {} tiles, {} bytes",
        entries.len(),
        std::fs::metadata(dst)?.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let data = std::fs::read(args.next().context("expected freemapV5-slovakia.osm.map")?)?;
    let out = PathBuf::from(args.next().context("expected an output directory")?);
    ensure!(args.next().is_none());
    std::fs::create_dir_all(&out)?;
    ensure!(
        std::fs::read_dir(&out)?.next().is_none(),
        "choose an empty directory for the new Freemap archives"
    );
    let map = mapsforge::Map::open(&data)?;
    let date = jiff::Timestamp::from_millisecond(map.stamp.try_into()?)?;
    let mut hash = String::new();
    for byte in Sha256::digest(&data) {
        write!(&mut hash, "{byte:02x}")?;
    }
    let notice = format!(
        "Freemap Slovakia · https://www.freemap.sk/ · Map data © OpenStreetMap contributors
https://www.openstreetmap.org/copyright
https://download.freemap.sk/LocusMap/freemapV5-slovakia.zip
freemapV5-slovakia.osm.map · {date} · SHA-256 {hash}
Derived database under ODbL 1.0 · https://opendatacommons.org/licenses/odbl/1-0/
Selected geometries in EPSG:5514, relief interpolated from Freemap contour elevations.
https://github.com/ggxc3/100mscript/tree/main/scripts/freemap
"
    );
    println!(
        "{notice}{} map blocks, {} supported feature classes",
        map.blocks.len(),
        KINDS.len()
    );
    let mut tiles = features::Tiles::default();
    let mut heights = relief::Terrain::default();
    for (i, b) in map.blocks.iter().enumerate() {
        b.read(&map, |tags, points, hole| {
            features::collect(&mut tiles, &mut heights, b.bounds, tags, points, hole)
        })
        .with_context(|| format!("block {i} {:?}", b.bounds))?;
        if i % 400 == 0 {
            println!("Read {i} blocks, {} tiles", tiles.vectors.len());
        }
    }
    drop(data);
    let mut groups: [Vec<_>; ARCHIVES] = std::array::from_fn(|_| vec![]);
    for (key, tile) in tiles.overview.render() {
        groups[archive(key)].push((key, tile));
    }
    for (key, tile) in tiles.vectors {
        if !tile.is_empty() {
            groups[archive(key)].push((key, tile));
        }
    }
    println!("Generating terrain");
    for ((x, y), levels) in heights.render() {
        for (z, data) in levels.into_iter().enumerate() {
            if data.iter().any(|&v| v != 16) {
                let key = (z + format::SIZE.len(), x, y);
                groups[archive(key)].push((key, data));
            }
        }
    }
    for (i, group) in groups.iter().enumerate() {
        println!(
            "Raw {i}: {} bytes",
            group.iter().map(|(_, data)| data.len()).sum::<usize>()
        );
    }
    groups
        .par_iter()
        .enumerate()
        .try_for_each(|(id, group)| save(&out, id, &notice, group))?;
    Ok(())
}
