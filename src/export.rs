use super::*;
use std::path::PathBuf;
use tempfile::NamedTempFile;

pub fn outputs(c: &Config) -> [String; 2] {
    let mut suffix = c.output_suffix.trim().to_owned();
    if !suffix.is_empty() && !suffix.starts_with('_') {
        suffix.insert(0, '_')
    }
    if c.mobile_mode_enabled && !suffix.ends_with("_mobile") {
        suffix.push_str("_mobile")
    }
    let first = if c.frequency_mode_enabled {
        c.frequency_inputs.first().map(|f| f.file_path.as_str())
    } else {
        c.input_file_paths
            .iter()
            .map(|p| p.trim())
            .find(|p| !p.is_empty())
    };
    let mut path = PathBuf::from(first.unwrap_or(c.file_path.trim()));
    path.set_extension("");
    let base = format!("{}{suffix}", path.display());
    let values = if c.frequency_mode_enabled {
        [
            (&c.frequency_5g_output_path, "frequencies_5g"),
            (&c.frequency_lte_output_path, "frequencies_lte"),
        ]
    } else {
        [
            (&c.output_zones_file_path, "zones"),
            (&c.output_stats_file_path, "stats"),
        ]
    };
    values.map(|(v, s)| {
        if v.trim().is_empty() {
            format!("{base}_{s}.csv")
        } else {
            v.trim().to_owned()
        }
    })
}
fn parent(p: &str) -> &Path {
    Path::new(p)
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
fn full(path: &str) -> Result<PathBuf> {
    let p = Path::new(path);
    if p.try_exists()? {
        return Ok(p.canonicalize()?);
    }
    Ok(parent(path)
        .canonicalize()?
        .join(p.file_name().context("Chýba názov súboru")?))
}
fn same(a: &str, b: &str) -> Result<bool> {
    match (Path::new(a).try_exists()?, Path::new(b).try_exists()?) {
        (true, true) => return Ok(same_file::is_same_file(a, b)?),
        (false, false) => {}
        _ => return Ok(false),
    }
    let (a, b) = (full(a)?, full(b)?);
    Ok(a == b
        || cfg!(any(windows, target_os = "macos"))
            && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase())
}
fn check_destination<'a>(dest: &str, sources: impl IntoIterator<Item = &'a str>) -> Result<()> {
    let path = Path::new(dest);
    ensure!(
        !path.is_symlink() && (!path.try_exists()? || path.is_file()),
        "Výstup musí byť bežný súbor: {dest}"
    );
    ensure!(
        parent(dest).is_dir(),
        "Priečinok pre výstup neexistuje: {dest}"
    );
    for input in sources {
        ensure!(
            !same(dest, input)?,
            "Výstup nesmie prepísať vstupný súbor {input}"
        );
    }
    Ok(())
}

/// Save a diagnostic log without truncating an input through a file alias.
pub fn save_log<'a>(
    path: &Path,
    log: &str,
    sources: impl IntoIterator<Item = &'a str>,
) -> Result<()> {
    use std::io::Write;
    let dest = path.to_str().context("Neplatná cesta denníka")?;
    check_destination(dest, sources)?;
    let mut tmp = NamedTempFile::new_in(parent(dest))?;
    tmp.write_all(log.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

pub(super) fn check(
    dest: &[String; 2],
    paths: &[String],
    nsa: &[String],
    filters: &[String],
) -> Result<()> {
    for source in paths.iter().chain(nsa).chain(filters) {
        ensure!(
            Path::new(source).is_file(),
            "Vstupný súbor neexistuje alebo sa nedá načítať: {source}"
        );
    }
    for (i, p) in paths.iter().enumerate() {
        for q in &paths[..i] {
            ensure!(!same(p, q)?, "Rovnaké CSV je vybrané dvakrát: {p}")
        }
    }
    for d in dest {
        check_destination(
            d,
            paths.iter().chain(nsa).chain(filters).map(String::as_str),
        )?;
    }
    ensure!(
        !same(&dest[0], &dest[1])?,
        "Vyber dva rôzne výstupné súbory."
    );
    Ok(())
}
pub(super) struct Pair(pub [NamedTempFile; 2]);
impl Pair {
    pub fn new(dest: &[String; 2]) -> Result<Self> {
        let make = |d: &String| {
            NamedTempFile::new_in(parent(d))
                .with_context(|| format!("Nedá sa zapisovať do {}", parent(d).display()))
        };
        Ok(Self([make(&dest[0])?, make(&dest[1])?]))
    }
    pub fn commit(self, dest: &[String; 2]) -> Result<()> {
        let [a, b] = self.0;
        a.as_file().sync_all()?;
        b.as_file().sync_all()?;
        // Keep the old first file available until both renames have succeeded.
        let backup = if Path::new(&dest[0]).exists() {
            let temp = NamedTempFile::new_in(parent(&dest[0]))?;
            fs::copy(&dest[0], temp.path())?;
            Some(temp)
        } else {
            None
        };
        a.persist(&dest[0]).with_context(|| dest[0].clone())?;
        if let Err(e) = b.persist(&dest[1]) {
            if let Some(old) = backup {
                old.persist(&dest[0])?;
            } else {
                fs::remove_file(&dest[0])?
            }
            return Err(e).with_context(|| dest[1].clone());
        }
        Ok(())
    }
}

#[test]
fn a_late_second_rename_failure_restores_the_first_destination() {
    use std::io::Write;
    for existing in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let paths =
            ["zones.csv", "stats.csv"].map(|s| dir.path().join(s).to_str().unwrap().to_owned());
        if existing {
            fs::write(&paths[0], "original").unwrap();
        }
        let mut files = Pair::new(&paths).unwrap();
        files.0[0].write_all(b"zones").unwrap();
        files.0[1].write_all(b"stats").unwrap();
        // Another process creates a directory while we are still calculating.
        fs::create_dir(&paths[1]).unwrap();
        assert!(files.commit(&paths).is_err());
        assert!(Path::new(&paths[1]).is_dir());
        if existing {
            assert_eq!(fs::read_to_string(&paths[0]).unwrap(), "original");
        } else {
            assert!(!Path::new(&paths[0]).exists());
        }
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            1 + usize::from(existing)
        );
    }
}
