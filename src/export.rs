use super::*;
use std::path::PathBuf;
use tempfile::NamedTempFile;
mod columns;
pub use columns::CsvHeader;

pub fn outputs(c: &Config) -> [String; 2] {
    let mut suffix = c.output_suffix.trim().to_owned();
    if !suffix.is_empty() && !suffix.starts_with('_') {
        suffix.insert(0, '_')
    }
    if c.task().is_coverage() {
        suffix.push_str(match c.task() {
            Mode::Area => "_area",
            Mode::Points => "_points",
            _ => "_coverage",
        });
        suffix.push('_');
        suffix.push_str(
            &c.coverage
                .technology
                .label()
                .to_lowercase()
                .replace(' ', "_"),
        );
    } else if c.mobile_mode_enabled && !suffix.ends_with("_mobile") {
        suffix.push_str("_mobile")
    }
    let first = if c.task() == Mode::Frequencies && !c.frequency_inputs.is_empty() {
        c.frequency_inputs.first().map(|f| f.file_path.as_str())
    } else {
        c.input_file_paths
            .iter()
            .map(|p| p.trim())
            .find(|p| !p.is_empty())
    };
    let first = first.unwrap_or(c.file_path.trim());
    if c.task() == Mode::Zones && !c.mobile_mode_enabled && is_sqc(first) {
        suffix.push_str(if c.sqc_technology == SqcStream::Lte {
            "_lte"
        } else {
            "_5g"
        });
    }
    let mut path = PathBuf::from(first);
    path.set_extension("");
    let base = format!("{}{suffix}", path.display());
    let values = if c.task() == Mode::Frequencies {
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
pub fn destinations(c: &Config) -> Vec<String> {
    let mut files = Vec::from(outputs(c));
    if c.task().is_coverage() && !c.coverage.template_path.trim().is_empty() {
        let name = c.coverage.workbook_path.trim();
        files.push(if name.is_empty() {
            Path::new(&files[0])
                .with_extension("xlsx")
                .to_string_lossy()
                .into_owned()
        } else {
            name.to_owned()
        });
    }
    files
}

pub(super) fn protocol_path(c: &Config) -> String {
    let name = c.coverage.workbook_path.trim();
    if !name.is_empty() {
        return name.to_owned();
    }
    let first = c
        .input_file_paths
        .iter()
        .map(|p| p.trim())
        .find(|p| !p.is_empty())
        .unwrap_or(c.file_path.trim());
    let source = Path::new(first);
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let kind = if c.task() == Mode::Points {
        "stanovistia"
    } else if c.coverage.db {
        "obec_db"
    } else {
        "obec"
    };
    let technology = c
        .coverage
        .technology
        .label()
        .to_lowercase()
        .replace(' ', "_");
    source
        .with_file_name(format!("{stem}_protokol_{kind}_{technology}.xlsx"))
        .to_string_lossy()
        .into_owned()
}
fn parent(p: &str) -> &Path {
    Path::new(p)
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
#[cfg(not(target_os = "wasi"))]
fn full(path: &str) -> Result<PathBuf> {
    let p = Path::new(path);
    if p.try_exists()? {
        return Ok(p.canonicalize()?);
    }
    Ok(parent(path)
        .canonicalize()?
        .join(p.file_name().context("Chýba názov súboru")?))
}
// The browser mounts immutable files under unique virtual paths. There
// are no aliases or symlinks, and WASI has no canonicalize / same-file.
#[cfg(target_os = "wasi")]
pub(super) fn same(a: &str, b: &str) -> Result<bool> {
    Ok(Path::new(a.trim_start_matches('/')) == Path::new(b.trim_start_matches('/')))
}
#[cfg(not(target_os = "wasi"))]
pub(super) fn same(a: &str, b: &str) -> Result<bool> {
    match (Path::new(a).try_exists()?, Path::new(b).try_exists()?) {
        (true, true) => return Ok(same_file::is_same_file(a, b)?),
        (false, false) => {
            if !parent(a).try_exists()? || !parent(b).try_exists()? {
                return Ok(false);
            }
        }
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
    dest: &[String],
    paths: &[String],
    nsa: &[String],
    filters: &[String],
    frequencies: &[FrequencyInput],
) -> Result<()> {
    for source in paths.iter().chain(nsa).chain(filters) {
        ensure!(
            Path::new(source).is_file(),
            "Vstupný súbor neexistuje alebo sa nedá načítať: {source}"
        );
    }
    for (i, p) in paths.iter().enumerate() {
        for (j, q) in paths[..i].iter().enumerate() {
            if p == q
                && is_sqc(p)
                && !frequencies.is_empty()
                && frequencies[i].technology != frequencies[j].technology
            {
                continue;
            }
            ensure!(!same(p, q)?, "Rovnaké meranie je vybrané dvakrát: {p}")
        }
    }
    check_paths(dest, paths.iter().chain(nsa).chain(filters))
}

fn check_paths<'a>(
    dest: &[String],
    inputs: impl Iterator<Item = &'a String> + Clone,
) -> Result<()> {
    for (index, d) in dest.iter().enumerate() {
        check_destination(d, inputs.clone().map(String::as_str))?;
        for earlier in &dest[..index] {
            ensure!(
                !same(d, earlier)?,
                "Zvoľte rôzne výstupné súbory. Skontrolujte cestu {d}."
            );
        }
    }
    Ok(())
}
pub(super) struct Files(pub Vec<NamedTempFile>);

/// Private, self-cleaning copies of a single run. The temporary names never
/// appear in the report, and publishing a copy leaves the draft retryable.
pub struct Draft {
    config: Config,
    target: Target,
    files: Files,
    inputs: Vec<String>,
}
impl Draft {
    pub(super) fn new(config: &Config, plan: &Plan, files: Files) -> Self {
        Self {
            config: config.clone(),
            target: plan.target,
            inputs: plan
                .paths
                .iter()
                .chain(&plan.nsa)
                .chain(&plan.filters)
                .cloned()
                .collect(),
            files,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn protocol_only(&self) -> bool {
        self.target == Target::Protocol
    }

    /// Path previews and the final write must use the exact same set of files.
    pub fn destinations(&self, config: &Config) -> Vec<String> {
        self.target.destinations(config)
    }

    // A removable drive need not stay attached once all input data has
    // been processed. Still reserve the original paths as well as any
    // other inputs the user has since selected in the desktop app.
    fn checked_paths(&self, config: &Config, protected: &[String]) -> Result<Vec<String>> {
        ensure!(
            self.config.same_calculation(config),
            "Údaje sa zmenili. Zopakujte výpočet."
        );
        let paths = self.destinations(config);
        ensure!(
            self.files.0.len() == paths.len(),
            "Zmenil sa počet výstupov."
        );
        for (i, path) in paths.iter().enumerate() {
            let ext = if self.protocol_only() || i >= 2 {
                "xlsx"
            } else {
                "csv"
            };
            ensure!(
                Path::new(path)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext)),
                "Súbor {path} musí mať príponu .{ext}."
            );
        }
        check_paths(&paths, self.inputs.iter().chain(protected))?;
        Ok(paths)
    }

    pub fn existing_outputs(&self, config: &Config, protected: &[String]) -> Result<Vec<String>> {
        Ok(self
            .checked_paths(config, protected)?
            .into_iter()
            .filter(|p| Path::new(p).exists())
            .collect())
    }

    /// A protocol is an independent export. Reserve the original inputs and
    /// any currently open workspaces even if the form has since been edited.
    pub fn check_pdf(&self, dest: &str, protected: &[String]) -> Result<bool> {
        let file = Path::new(dest);
        ensure!(
            file.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")),
            "Pre protokol vyberte súbor s príponou .pdf."
        );
        check_destination(
            dest,
            self.inputs.iter().chain(protected).map(String::as_str),
        )?;
        Ok(file.try_exists()?)
    }

    pub fn save_pdf(
        &self,
        dest: &str,
        bytes: &[u8],
        approved: &[String],
        protected: &[String],
        stop: &Cancellation,
    ) -> Result<()> {
        use std::io::Write;
        stop.check()?;
        ensure!(
            bytes.starts_with(b"%PDF-"),
            "Nepodarilo sa vytvoriť protokol PDF."
        );
        ensure!(
            !self.check_pdf(dest, protected)? || approved.iter().any(|d| d == dest),
            "Súbor už existuje. Potvrďte jeho nahradenie."
        );
        let paths = [dest.to_owned()];
        let mut files = Files::new(&paths)?;
        files.0[0].write_all(bytes)?;
        stop.start_commit()?;
        files.commit_checked(&paths, Some(approved))
    }

    /// Validate again after the confirmation dialog, including aliases of
    /// inputs and rules. Never replace a newly appearing, unconfirmed file.
    pub fn save(
        &self,
        config: &Config,
        replace: &[String],
        protected: &[String],
        stop: &Cancellation,
    ) -> Result<()> {
        stop.check()?;
        let paths = &self.checked_paths(config, protected)?;
        let mut copies = Files::new(paths)?;
        let mut buffer = vec![0u8; 256 * 1024];
        for (i, ((source, target), path)) in self
            .files
            .0
            .iter()
            .zip(&mut copies.0)
            .zip(paths)
            .enumerate()
        {
            let csv = !self.protocol_only() && i < 2;
            if csv
                && (config.task().is_coverage()
                    || config.output_columns.for_task(config.task())[i].is_some())
            {
                columns::project(source, target, config, i, true, stop)
            } else {
                columns::copy(source, target, &mut buffer, stop)
            }
            .with_context(|| format!("Zápis do {path}"))?;
        }
        check_paths(paths, self.inputs.iter().chain(protected))?;
        stop.start_commit()?;
        copies.commit_checked(paths, Some(replace))
    }
}

impl Files {
    pub fn temporary(count: usize) -> Result<Self> {
        (0..count)
            .map(|_| {
                // WASI has no OS temp directory. The worker preopens a private,
                // memory-only scratch directory for each instance.
                #[cfg(target_os = "wasi")]
                let file = NamedTempFile::new_in("/tmp");
                #[cfg(not(target_os = "wasi"))]
                let file = NamedTempFile::new();
                file.context("Nedá sa pripraviť dočasný výstup.")
            })
            .collect::<Result<_>>()
            .map(Self)
    }
    pub fn new(dest: &[String]) -> Result<Self> {
        let make = |d: &String| {
            NamedTempFile::new_in(parent(d))
                .with_context(|| format!("Nedá sa zapisovať do {}", parent(d).display()))
        };
        Ok(Self(dest.iter().map(make).collect::<Result<_>>()?))
    }
    pub fn commit(self, dest: &[String]) -> Result<()> {
        self.commit_checked(dest, None)
    }
    fn commit_checked(self, dest: &[String], approved: Option<&[String]>) -> Result<()> {
        ensure!(self.0.len() == dest.len(), "Chýbajú výstupy.");
        for file in &self.0 {
            file.as_file().sync_all()?;
        }
        // Prepare every backup before replacing anything. The last file
        // needs none, since its successful rename completes the transaction.
        let mut backups = Vec::new();
        for d in dest.iter().take(dest.len().saturating_sub(1)) {
            backups.push(if Path::new(d).try_exists()? {
                let temp = NamedTempFile::new_in(parent(d))?;
                fs::copy(d, temp.path()).with_context(|| format!("Nedá sa zálohovať súbor {d}"))?;
                temp.as_file().sync_all()?;
                Some(temp)
            } else {
                None
            });
        }
        for (i, (file, d)) in self.0.into_iter().zip(dest).enumerate() {
            let result = if approved.is_some_and(|paths| !paths.contains(d)) {
                file.persist_noclobber(d)
            } else {
                file.persist(d)
            };
            if let Err(e) = result {
                let mut failed = Vec::new();
                for (path, old) in dest[..i].iter().zip(backups).rev() {
                    if let Some(previous) = old {
                        if let Err(mut restore) = previous.persist(path) {
                            // Do not discard the only copy of the old export
                            // if another process prevents the rollback.
                            restore.file.disable_cleanup(true);
                            failed.push(format!(
                                "{path} ({}). Pôvodný súbor je v {}",
                                restore.error,
                                restore.file.path().display()
                            ));
                        }
                    } else if let Err(error) = fs::remove_file(path)
                        && error.kind() != std::io::ErrorKind::NotFound
                    {
                        failed.push(format!("{path} ({error})"));
                    }
                }
                ensure!(
                    failed.is_empty(),
                    "Chyba zápisu {d} ({e}). Nepodarilo sa obnoviť {}",
                    failed.join(", ")
                );
                return Err(e).with_context(|| d.clone());
            }
        }
        Ok(())
    }
}

#[test]
fn workbook_rename_failure_rolls_back_both_csv_files() {
    use std::io::Write;
    for existing in 0..4 {
        let dir = tempfile::tempdir().unwrap();
        let paths = ["zones.csv", "stats.csv", "report.xlsx"]
            .map(|s| dir.path().join(s).to_str().unwrap().to_owned());
        let mut files = Files::new(&paths).unwrap();
        for (i, path) in paths[..2].iter().enumerate() {
            if existing & (1 << i) != 0 {
                fs::write(path, format!("old-{i}")).unwrap();
            }
            files.0[i].write_all(b"new").unwrap();
        }
        fs::create_dir(&paths[2]).unwrap();
        assert!(files.commit(&paths).is_err());
        assert!(Path::new(&paths[2]).is_dir());
        for (i, path) in paths[..2].iter().enumerate() {
            if existing & (1 << i) != 0 {
                assert_eq!(fs::read_to_string(path).unwrap(), format!("old-{i}"));
            } else {
                assert!(!Path::new(path).exists());
            }
        }
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            1 + (existing as u32).count_ones() as usize
        );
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
        let mut files = Files::new(&paths).unwrap();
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
