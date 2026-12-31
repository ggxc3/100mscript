//! Command line entry point for batch jobs and regression comparisons.
use anyhow::{Context, Result, ensure};
use measurements::{Config, blood, destinations, is_sqc, preview, preview_sqc, run};
use std::path::Path;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next();
    let mut action = 0;
    let mut text = [0; 1024];
    let n = blood::cli(
        path.as_deref().unwrap_or_default().as_bytes(),
        (args.len() + usize::from(path.is_some())) as u64,
        env!("CARGO_PKG_VERSION").as_bytes(),
        &mut action,
        &mut text,
    );
    let response = std::str::from_utf8(&text[..n as usize])?;
    let config: Config = match action {
        0 => anyhow::bail!("{response}"),
        1 => {
            println!("{response}");
            return Ok(());
        }
        2 => {
            for p in args {
                if is_sqc(&p) {
                    for schema in preview_sqc(&p)? {
                        println!("{}", serde_json::to_string(&schema)?);
                    }
                } else {
                    println!("{}", serde_json::to_string(&preview(&p)?)?);
                }
            }
            return Ok(());
        }
        3 => {
            let p = path.as_deref().context("Chýba konfigurácia.")?;
            let file = std::fs::File::open(p).with_context(|| p.to_owned())?;
            let config: Config = serde_json::from_reader(file).with_context(|| p.to_owned())?;
            for dest in destinations(&config) {
                ensure!(
                    !Path::new(&dest).try_exists()? || !same_file::is_same_file(&dest, p)?,
                    "Výstup nesmie prepísať konfiguráciu {p}"
                );
            }
            config
        }
        4 => serde_json::from_reader(std::io::stdin().lock())?,
        _ => anyhow::bail!("Neznáma operácia."),
    };
    let summary = run(&config, &|phase, n| {
        if config.progress_enabled {
            eprintln!("{n:3}%  {phase}")
        }
    })?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
