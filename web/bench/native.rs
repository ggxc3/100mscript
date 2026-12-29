//! Native side of "npm --prefix web run bench". Time exactly the operations
//! called by the GPUI desktop. Process startup and verification are excluded.
use anyhow::{Result, ensure};
use measurements::*;
use serde::Deserialize;
use serde_json::json;
use std::{io::Write, time::Instant};

#[allow(dead_code)]
#[path = "../../tests/common/romes.rs"]
mod romes;

#[derive(Deserialize)]
struct Request {
    config: Config,
    paths: Vec<String>,
    protocol: bool,
}

fn main() -> Result<()> {
    if let Some(size) = std::env::args().nth(1) {
        let n = size.parse::<u32>()?;
        ensure!((1..=250_000).contains(&n), "Unexpected fixture size");
        std::io::stdout().write_all(&romes::drive(n))?;
        return Ok(());
    }
    let Request {
        mut config,
        paths,
        protocol,
    } = serde_json::from_reader(std::io::stdin().lock())?;
    // Only write to this process's temporary directory. Never replace a
    // user-chosen destination, even if the driver passes an invalid config.
    let output = tempfile::tempdir()?;
    let path = |name| output.path().join(name).to_string_lossy().into_owned();
    config.output_zones_file_path = path("zones.csv");
    config.output_stats_file_path = path("stats.csv");
    config.frequency_5g_output_path = path("5g.csv");
    config.frequency_lte_output_path = path("lte.csv");
    config.coverage.workbook_path = if protocol {
        path("protocol.xlsx")
    } else {
        String::new()
    };
    let start = Instant::now();
    for file in paths {
        if is_sqc(&file) {
            std::hint::black_box(preview_sqc(&file)?);
        } else {
            std::hint::black_box(preview(&file)?);
        }
    }
    let first = Instant::now();
    let (review, _) = inspect(&config, &[], &|_| {}, &Cancellation::default())?;
    ensure!(review.blocked.is_none(), "{:?}", review.blocked);
    let second = Instant::now();
    let (summary, layers, draft) = if protocol {
        calculate_protocol_with_map(&config, &|_| {}, &Cancellation::default())?
    } else {
        calculate_with_map(&config, &|_| {}, &Cancellation::default())?
    };
    let third = Instant::now();
    let dest = draft.destinations(&config);
    ensure!(
        dest.iter()
            .all(|n| std::path::Path::new(n).parent() == Some(output.path()))
    );
    draft.save(&config, &[], &[], &Cancellation::default())?;
    let end = Instant::now();

    let mut files = vec![];
    for file in dest {
        use sha2::{Digest, Sha256};
        let raw = std::fs::read(&file)?;
        let digest = if protocol {
            // Compare workbook contents independently of ZIP timestamps.
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(raw))?;
            let mut names: Vec<_> = archive.file_names().map(str::to_owned).collect();
            names.sort();
            let mut hash = Sha256::new();
            for name in names {
                hash.update(name.as_bytes());
                let mut part = Vec::new();
                std::io::Read::read_to_end(&mut archive.by_name(&name)?, &mut part)?;
                hash.update(&part);
            }
            hash.finalize()
        } else {
            Sha256::digest(raw)
        };
        files.push(digest.to_vec());
    }
    let ms = |b: Instant, a: Instant| (b - a).as_secs_f64() * 1000.;
    let result = json!({
        "times":[ms(first,start),ms(second,first),ms(third,second),ms(end,third),ms(end,start)],
        "read":review.read,"assignments":review.assignments,"zones":summary.exported_zones,
        "rows":summary.exported_rows,"markers":layers.iter().map(|l|l.points.len()).sum::<usize>(),
        "files":files,
    });
    println!("{result}");
    Ok(())
}
