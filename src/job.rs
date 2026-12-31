//! Borrow files, identify aliases and open scanners on the host. The same
//! Blood program plans all five jobs on both native and wasm32-wasip1.
use super::*;

impl Mode {
    #[doc(hidden)]
    pub fn wire(self) -> u8 {
        match self {
            Self::Zones => 0,
            Self::Frequencies => 1,
            Self::Coverage => 2,
            Self::Area => 3,
            Self::Points => 4,
        }
    }
}

fn workbook_type(file: &str) -> u8 {
    if file.trim().is_empty() {
        0
    } else if Path::new(file.trim())
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("xlsx"))
    {
        1
    } else {
        2
    }
}

pub(super) fn plan(cfg: &Config, target: Target) -> Result<Plan> {
    let mut c = cfg.clone();
    let opt = &c.coverage;
    let sources = unique(&c.input_file_paths, &c.file_path);
    let old = unique(&c.mobile_nsa_lte_file_paths, &c.mobile_nsa_lte_file_path);
    let lte = unique(&opt.lte.input_file_paths, "");
    let gsm = unique(&opt.gsm.input_file_paths, "");
    let spec = blood::JobSpec {
        task: c.task().wire(),
        target: match target {
            Target::Direct => 0,
            Target::Preview => 1,
            Target::Protocol => 2,
        },
        tech: opt.technology.wire(),
        combined: (c.coverage_export != CoverageExport::Operators).into(),
        frequency: c.frequency_mode_enabled.into(),
        mobile: c.mobile_mode_enabled.into(),
        empty: c.include_empty_zones.into(),
        custom: c.add_custom_operators.into(),
        excluded: (!c.excluded_original_rows.is_empty()).into(),
        timed: (!c.time_windows.is_empty()).into(),
        contiguous: opt.contiguous_files.into(),
        segment_range: (opt.start_segment.is_some() || opt.end_segment.is_some()).into(),
        has_grid: (!opt.grid_file_path.trim().is_empty()).into(),
        municipality: (!opt.municipality_code.trim().is_empty()).into(),
        template: workbook_type(&opt.template_path),
        workbook: workbook_type(&opt.workbook_path),
        db: opt.db.into(),
        zone_size: c.zone_size_m,
        rsrp: c.rsrp_threshold,
        sinr: c.sinr_threshold,
        lte_bw: c.frequency_lte_bv_mhz,
        nr_bw: c.frequency_5g_bv_mhz,
        antenna: opt.antenna_db,
        building: opt.building_db,
        speed: opt.max_speed_kmh.unwrap_or_default(),
        radius: opt.radius_m,
        tolerance: c.mobile_time_tolerance_ms,
        segment_from: opt.start_segment.unwrap_or_default(),
        segment_to: opt.end_segment.unwrap_or(u64::MAX),
        freq_count: c.frequency_inputs.len() as u64,
        sources: c.input_file_paths.len() as u64,
        cleaned: sources.len() as u64,
        old_lte: old.len() as u64,
        lte: opt.lte.input_file_paths.len() as u64,
        gsm: opt.gsm.input_file_paths.len() as u64,
        cleaned_lte: lte.len() as u64,
        cleaned_gsm: gsm.len() as u64,
    };
    let mut flow = blood::Workflow::default();
    blood::validate(|error| blood::job_start(&spec, c.zone_mode.as_bytes(), &mut flow, error))?;
    let freq = flow.frequency != 0;
    c.frequency_mode_enabled = freq;
    if flow.expand_scanners != 0 {
        for path in &sources {
            ensure!(
                is_sqc(path),
                "Pri CSV zadajte technológiu a stĺpec v Hz cez frequency_inputs."
            );
            for schema in preview_sqc(path)? {
                c.frequency_inputs
                    .push(FrequencyInput::from_sqc(path, &schema));
            }
        }
    }
    let paths = if freq {
        c.frequency_inputs
            .iter()
            .map(|x| x.file_path.clone())
            .collect()
    } else {
        sources
    };
    let sqc = paths.iter().all(|p| is_sqc(p));
    blood::validate(|error| {
        blood::job_inputs(&spec, paths.len() as u64, sqc.into(), &mut flow, error)
    })?;
    c.file_path = paths[0].clone();
    let mut nsa = match flow.lte_source {
        1 => old,
        2 => paths.clone(),
        _ if flow.coverage != 0 => lte,
        _ => vec![],
    };
    if flow.coverage != 0 {
        c.include_empty_zones = true;
        let opt = &mut c.coverage;
        opt.grid_file_path = opt.grid_file_path.trim().to_owned();
        opt.municipality_code = opt.municipality_code.trim().to_owned();
        opt.template_path = opt.template_path.trim().to_owned();
        opt.workbook_path = opt.workbook_path.trim().to_owned();
        opt.gsm.input_file_paths = gsm;
        opt.lte.input_file_paths = nsa;
        nsa = coverage::check_files(&c, &paths, &flow)?;
    }
    timing::windows(&c.time_windows)?;
    let filters = filters::paths(&c);
    c.filter_paths = Some(filters.clone());
    blood::validate(|error| blood::job_output(&flow, error))?;
    let dest = target.destinations(&c);
    export::check(
        if target == Target::Direct { &dest } else { &[] },
        &paths,
        &nsa,
        &filters,
        if freq { &c.frequency_inputs } else { &[] },
    )?;
    Ok(Plan {
        config: c,
        paths,
        nsa,
        filters,
        dest,
        target,
        flow,
    })
}
