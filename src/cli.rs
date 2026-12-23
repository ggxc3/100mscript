//! Command line entry point for batch jobs and regression comparisons.
use anyhow::{Context, Result, ensure};
use measurements::{Config, destinations, is_sqc, preview, preview_sqc, run};
use std::path::Path;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next();
    let config: Config = match path.as_deref() {
        Some("--preview") => {
            ensure!(
                args.len() > 0,
                "Vyber aspoň jedno meranie CSV alebo SQC na náhľad."
            );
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
        Some("--version" | "-V") => {
            println!("100mscript {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--help" | "-h") => {
            println!(
                "measure [config.json | -]\nmeasure --preview FILE.csv FILE.sqc ...\n\
                 Pre SQC vypíše jednu schému pre každý skener. V zónach určuje sqc_technology hodnotu lte alebo 5g.\n\
                 Bez argumentov alebo s - číta konfiguráciu JSON zo stdin.\n\
                 Pokrytie: mode = coverage (trasa, štvorce), area (územie) alebo points (stanovištia).\n\
                 coverage.technology = gsm, lte, 5g_sa alebo 5g_nsa. Príklady sú v docs/pokrytie.md.\n\
                 Pri pôvodných režimoch zones a frequencies funguje aj starý JSON bez mode.\n\
                 Výsledok JSON zapisuje na stdout, priebeh a chyby na stderr.\n\
                 Po úspešnom spracovaní nahradí existujúce exporty."
            );
            return Ok(());
        }
        Some(p) if p != "-" => {
            ensure!(args.len() == 0, "Zadaj jeden konfiguračný súbor.");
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
        _ => {
            ensure!(args.len() == 0, "Za - už nezadávaj ďalšie argumenty.");
            serde_json::from_reader(std::io::stdin().lock())?
        }
    };
    let summary = run(&config, &|phase, n| {
        if config.progress_enabled {
            eprintln!("{n:3}%  {phase}")
        }
    })?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
