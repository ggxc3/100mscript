import { family, friendly, isCoverage, isProtocol, newParams, taskMode, technologies, token } from './types'
import type { Source, Task, Filter, WindowTime, Review, Names, Preview, Tech, Role, Params } from './types'
import { originalRules, reader, readRule } from './compute'
import type { Inputs } from './compute'

let nextFile = 1
export const createSource = (file: File): Source => ({
  file,
  path: 'in/' + nextFile++ + '/' + file.name.replaceAll(/[\\/\0]/g, '_'),
  encoding: 'auto',
  scans: [],
  tech: '',
  hz: '',
  plmn: '',
  sqc: /\.sqc$/i.test(file.name),
})
export async function preview(s: Source, role: Role) {
  const input = { [s.path]: s.file }
  s.error = undefined
  try {
    if (role === 'template') {
      if (!/\.xlsx$/i.test(s.file.name)) throw Error('Vyberte šablónu vo formáte XLSX.')
      return
    }
    if (role === 'grid') {
      await reader.request({ cmd: 'gridHeader', path: s.path }, input)
      return
    }
    if (!/\.(sqc|csv)$/i.test(s.file.name)) throw Error('Vyberte meranie CSV alebo SQC.')
    s.scans = (
      await reader.request<Preview[]>({ cmd: 'preview', path: s.path, encoding: s.encoding }, input)
    ).result
    const first = s.scans[0].schema
    s.tech = s.scans.length > 1 ? 'both' : ['lte', '5g'].includes(first.technology) ? first.technology : ''
    const physical = first.columns.filter((v) => ['frequency', 'ssref'].includes(token(v)))
    s.hz = physical.length === 1 ? physical[0] : ''
    s.plmn = ''
    if (s.sqc && role === 'gsm') throw Error('Pre GSM potrebujete meranie vo formáte CSV.')
    if (s.sqc && role === 'lte' && !s.scans.some((v) => v.schema.technology === 'lte'))
      throw Error('V SQC chýba skener LTE.')
  } catch (e) {
    s.error = friendly(e)
  }
}
function required(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message)
}
export function decimal(s: string, what: string, min?: number, integer = false) {
  const t = s.trim().replace('−', '-').replace(',', '.')
  const n = Number(t)
  required(/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)$/.test(t) && Number.isFinite(n), what + ' · Zadajte číslo.')
  required(
    min === undefined || n >= min,
    what + ' · ' + (min === 0 ? 'Zadajte nezáporné číslo.' : 'Zadajte kladné číslo.'),
  )
  required(!integer || Number.isSafeInteger(n), what + ' · Zadajte celé číslo.')
  return n
}
export type Scan = { src: Source; tech: Tech | null; names: Names }
export class Job {
  constructor(public task: Task) {}
  params = newParams()
  main: Source[] = []
  lte: Source[] = []
  gsm: Source[] = []
  grid?: Source
  template?: Source
  code = ''
  place = ''
  manual: Filter[] = []
  auto = true
  manualOn = true
  overrides = new Map<string, boolean>()
  mapping: Record<string, Names> = {}
  cuts: WindowTime[] = []
  paused = false
  span: [number | null, number | null] = [null, null]
  checked?: { data: Review; key: string; accepted: boolean }
  get mode() {
    return taskMode(this.task)
  }
  get protocol() {
    return isProtocol(this.task)
  }
  get coverage() {
    return isCoverage(this.mode)
  }
  get area() {
    return this.mode === 'area'
  }
  get points() {
    return this.mode === 'points'
  }
  get frequencies() {
    return this.mode === 'frequencies'
  }
  get zones() {
    return this.mode === 'zones'
  }
  get segmented() {
    return !this.area && !this.points && this.params.geometry === 'segments'
  }
  get stream() {
    return this.params.mobile ? '5g' : this.params.stream
  }
  get tech() {
    return this.params.tech
  }
  get needsLte() {
    return this.zones
      ? this.params.mobile
      : this.coverage && (this.tech === '5g_nsa' || (this.task === 'areaReport' && this.tech === '5g_sa'))
  }
  get needsGsm() {
    return this.task === 'areaReport'
  }
  get embedded() {
    return (
      this.needsLte &&
      this.lte.length === 0 &&
      this.main.length > 0 &&
      this.main.every((s) => s.sqc && s.scans.some((v) => v.schema.technology === 'lte'))
    )
  }
  get rules() {
    return [...originalRules, ...this.manual]
  }
  get enabled() {
    const a = this.rules.filter((r) => !this.overrides.has(r.path) && (r.manual ? this.manualOn : this.auto))
    for (const [path, on] of this.overrides) {
      const rule = this.rules.find((r) => r.path === path)
      if (rule && on) a.push(rule)
    }
    return a
  }
  get inactive() {
    const enabled = this.enabled
    return this.rules.filter((x) => !enabled.includes(x) && !x.error).map((r) => r.path)
  }
  get files() {
    return [
      ...this.main,
      ...(this.needsLte ? this.lte : []),
      ...(this.needsGsm ? this.gsm : []),
      ...(this.area && this.grid ? [this.grid] : []),
      ...(this.protocol && this.template ? [this.template] : []),
    ]
  }
  inputs(): Inputs {
    const data: Inputs = {}
    for (const s of this.files) data[s.path] = s.file
    for (const r of this.rules) data[r.path] = r.file
    return data
  }
  override(path: string, enabled: boolean) {
    this.overrides.delete(path)
    this.overrides.set(path, enabled)
  }
  async addRule(file: File) {
    const rule: Filter = { path: 'rules/' + nextFile++ + '/' + file.name, file, manual: true }
    try {
      await readRule(rule)
    } catch (e) {
      rule.error = friendly(e)
      this.override(rule.path, false)
    }
    this.manual.push(rule)
  }
  changeTechnology(tech: Tech, db = this.params.db) {
    const reset = !!this.template && (this.tech !== tech || this.params.db !== db)
    if (reset) this.template = undefined
    this.params.tech = tech
    this.params.db = tech !== 'lte' && db
    this.params.explicitTech = true
    this.mapping = {}
    this.span = [null, null]
    return reset
  }
  infer() {
    const primary = this.main[0]?.scans[0]?.schema.technology
    if (!this.protocol && !this.params.explicitTech && this.coverage && ['5g', 'lte', 'gsm'].includes(primary))
      this.params.tech = primary === '5g' ? '5g_sa' : (primary as Tech)
    if (this.zones) {
      const available = ['lte', '5g'].filter((t) =>
        this.main.every((s) => !s.sqc || s.scans.some((r) => r.schema.technology === t)),
      )
      if (!available.includes(this.params.stream)) this.params.stream = available[0] || 'lte'
    }
    this.mapping = {}
    this.span = [null, null]
  }
  primary(s: Source) {
    return s.sqc
      ? s.scans.find((v) => v.schema.technology === (this.zones ? this.stream : family(this.tech)))
      : s.scans[0]
  }
  get mapKey() {
    return this.zones ? 'legacy' : this.tech
  }
  columns(key: string): string[] {
    const scans = this.main.flatMap((s) =>
      this.frequencies
        ? s.scans.filter((v) => (s.sqc ? v.schema.technology === key : s.tech === key))
        : [this.primary(s)],
    )
    return [...new Set(scans.flatMap((scan) => scan?.schema.columns || []))]
  }
  defaults(key: string): Names {
    for (const s of this.main) {
      const scan = this.frequencies
        ? s.scans.find((v) => (s.sqc ? v.schema.technology === key : s.tech === key))
        : this.primary(s)
      if (scan) return this.frequencies ? scan.frequency : this.zones ? scan.legacy : scan[key as Tech] || {}
    }
    return {}
  }
  mapped(key: string): Names {
    return { ...this.defaults(key), ...this.mapping[key] }
  }
  setColumn(key: string, field: string, column: string) {
    const map = (this.mapping[key] ??= {})
    map[field] = column
    this.span = [null, null]
    if (this.coverage && this.tech.startsWith('5g') && (field === 'rsrp' || field === 'sinr')) {
      const pair = field === 'rsrp' ? 'sinr' : 'rsrp'
      const name = token(column)
      if (name.endsWith(field)) {
        const sibling = this.columns(key).find((c) => token(c) === name.slice(0, -4) + pair)
        map[pair] = sibling || ''
      }
    }
  }
  scans(): Scan[] {
    const list: Scan[] = []
    for (const s of this.main) {
      if (this.frequencies) {
        for (const scan of s.scans) {
          const t = s.sqc ? scan.schema.technology : s.tech
          if (s.sqc && s.tech !== 'both' && s.tech !== t) continue
          list.push({
            src: s,
            tech: t === 'lte' ? 'lte' : t === '5g' ? '5g_sa' : null,
            names: { ...this.mapping[t], ...(!s.sqc && s.hz ? { frequency: s.hz } : {}) },
          })
        }
      } else
        list.push({
          src: s,
          tech: this.coverage ? this.tech : s.sqc ? (this.stream === 'lte' ? 'lte' : '5g_sa') : null,
          names: this.mapping[this.mapKey] || {},
        })
    }
    if (this.needsLte)
      for (const src of this.embedded ? this.main : this.lte)
        list.push({ src, tech: 'lte', names: this.mapping.anchor || {} })
    if (this.needsGsm)
      for (const src of this.gsm)
        list.push({ src, tech: 'gsm', names: this.params.gsmSch ? { rsrp: 'SCHPower' } : {} })
    return list
  }
  validate() {
    required(this.main.length, 'Pridajte hlavné meranie CSV alebo SQC.')
    for (const s of this.files) required(!s.error, s.file.name + ' · ' + s.error)
    for (const s of this.main) {
      if (this.frequencies) {
        required(s.tech, s.file.name + ' · Vyberte technológiu LTE alebo 5G.')
        required(s.sqc || s.hz, s.file.name + ' · Vyberte stĺpec s frekvenciou v Hz.')
      } else
        required(
          this.primary(s),
          s.file.name +
            ' · Chýba skener pre ' +
            (this.zones ? this.stream : technologies[this.tech]) +
            '. Vyberte iný súbor alebo technológiu.',
        )
    }
    const observed = new Set<File>()
    const identities = new Set<string>()
    for (const src of this.files) {
      const f = src.file,
        identity = JSON.stringify([f.name, f.lastModified, f.size])
      required(
        !observed.has(f) && !identities.has(identity),
        f.name +
          ' · Súbor už používate v inom poli. Skontrolujte podklady. Ak SQC obsahuje oba skenery, stačí ho pridať raz.',
      )
      observed.add(f)
      identities.add(identity)
    }
    if (this.area) required(this.grid, 'Pridajte definičnú mriežku UTM 34N v CSV.')
    if (this.protocol) required(this.template, 'Pridajte šablónu protokolu XLSX.')
    if (this.needsGsm) required(this.gsm.length, 'Pre protokol obce pridajte samostatné GSM meranie CSV.')
    if (this.needsLte && !this.embedded) {
      if (this.zones || this.protocol || this.main.some((s) => s.sqc))
        required(this.lte.length, 'Pridajte meranie LTE s príznakom NR.')
      if (this.points && this.lte.length)
        required(
          this.main.length === this.lte.length,
          'Ku každému 5G meraniu pridajte jedno LTE meranie v rovnakom poradí.',
        )
    }
    const invalid = this.enabled.find((r) => r.error)
    required(!invalid, 'Skontrolujte vybraný filter. ' + (invalid?.error ?? ''))
  }
  config() {
    const p = this.params,
      t = p.tech
    const n = decimal
    const paths = (v: Source[]) => v.map((s) => s.path)
    const lte = paths(this.embedded ? this.main : this.lte)
    const operators = () => {
      required(p.operators.trim(), 'Zadajte aspoň jedného operátora, napríklad 231:1.')
      return p.operators
        .trim()
        .split(/\s+/)
        .map((key) => {
          const values = key.split(':')
          required(
            values.length >= 2 && values.length <= 3 && values[0] && values[1],
            'Použite MCC:MNC alebo MCC:MNC:PCI.',
          )
          return { mcc: values[0], mnc: values[1], pci: values[2] || '' }
        })
    }
    const mapping = this.mapping[this.mapKey] || {}
    const config = {
      mode: this.mode,
      file_path: this.main[0]?.path || '',
      input_file_paths: paths(this.main),
      filter_paths: this.enabled.map((r) => r.path),
      encoding_overrides: Object.fromEntries(
        this.files.filter((s) => s.encoding !== 'auto').map((s) => [s.path, s.encoding]),
      ),
      zone_size_m: this.area || this.points ? 100 : n(p.size, 'Veľkosť zóny', Number.MIN_VALUE),
      zone_mode: this.area || this.points ? 'center' : p.geometry,
      time_windows: this.paused ? [] : this.cuts,
    }
    if (this.frequencies) {
      const inputs = this.main.flatMap((s) =>
        s.sqc
          ? s.scans
              .filter((v) => s.tech === 'both' || s.tech === v.schema.technology)
              .map((v) => ({
                technology: v.schema.technology,
                file_path: s.path,
                frequency_column: v.schema.technology === 'lte' ? 'Frequency' : 'SSRef',
                plmn_column: '',
              }))
          : [{ technology: s.tech, file_path: s.path, frequency_column: s.hz, plmn_column: s.plmn }],
      )
      return {
        ...config,
        frequency_mode_enabled: true,
        frequency_inputs: inputs,
        frequency_lte_bv_mhz: n(p.bandwidth[0] || '0', 'BW LTE', 0),
        frequency_5g_bv_mhz: n(p.bandwidth[1] || '0', 'BW 5G', 0),
        frequency_column_mappings: { lte: this.mapped('lte'), '5g': this.mapped('5g') },
      }
    }
    if (this.zones)
      return {
        ...config,
        column_mapping_names: this.mapped('legacy'),
        sqc_technology: this.stream,
        rsrp_threshold: n(p.power, 'RSRP'),
        sinr_threshold: n(p.quality, 'SINR'),
        include_empty_zones: p.empty,
        add_custom_operators: p.empty && p.custom,
        custom_operators: p.empty && p.custom ? operators() : [],
        keep_original_rows: p.shareLegacy,
        mobile_mode_enabled: p.mobile,
        mobile_nsa_lte_file_paths: p.mobile ? lte : [],
        mobile_time_tolerance_ms: p.mobile ? n(p.tolerance, 'Tolerancia', 0, true) : 1000,
      }
    const nr = p.nrColumn.trim() ? { nr: p.nrColumn.trim() } : {}
    const useSinr = t !== 'gsm' && p.checkQuality
    const route = this.mode === 'coverage' && this.segmented
    return {
      ...config,
      column_mapping_names: { ...mapping, ...(t === 'lte' ? nr : {}) },
      include_empty_zones: true,
      keep_original_rows: p.share,
      rsrp_threshold: n(p.thresholds[t].power, 'Prah signálu'),
      sinr_threshold: useSinr ? n(p.thresholds[t].quality, 'Prah SINR') : -5,
      mobile_time_tolerance_ms:
        this.mode === 'coverage' && this.needsLte ? n(p.tolerance, 'Tolerancia', 0, true) : 1000,
      coverage: {
        technology: t,
        use_sinr: useSinr,
        check_both_gsm_powers: p.bothGsm,
        antenna_db: n(p.antenna, 'Korekcia antény'),
        building_db: n(p.building, 'Útlm budovy'),
        max_speed_kmh: p.speed.trim() ? n(p.speed, 'Maximálna rýchlosť', 0) : null,
        grid_file_path: this.area ? this.grid?.path || '' : '',
        municipality_code: this.area ? this.code.trim() : '',
        radius_m: this.points ? n(p.radius, 'Polomer', Number.MIN_VALUE) : 1.5,
        point_prefer_passing: this.points && p.preferPassing,
        contiguous_files: route && this.main.length > 1 && p.contiguous,
        start_segment: route ? this.span[0] : null,
        end_segment: route ? this.span[1] : null,
        template_path: this.protocol ? this.template?.path || '' : '',
        municipality: this.needsGsm ? this.place.trim() : '',
        db: this.needsGsm && t !== 'lte' && p.db,
        gsm: this.needsGsm
          ? {
              input_file_paths: paths(this.gsm),
              power_threshold: n(p.thresholds.gsm.power, 'Prah GSM'),
              column_mapping_names: p.gsmSch ? { rsrp: 'SCHPower' } : {},
            }
          : {},
        lte: this.needsLte
          ? {
              input_file_paths: lte,
              use_sinr: p.lteQuality,
              column_mapping_names: { ...this.mapping.anchor, ...nr },
              power_threshold: this.area ? n(p.thresholds.lte.power, 'Prah LTE') : null,
              sinr_threshold: this.area && p.lteQuality ? n(p.thresholds.lte.quality, 'Kvalita LTE') : null,
            }
          : {},
      },
    }
  }
  get key() {
    try {
      return JSON.stringify(this.config())
    } catch {
      return ''
    }
  }
  get reviewKey() {
    try {
      const c = this.config()
      // The Rust engine checks whether an edit changes the imported rows.
      return JSON.stringify(c, (key, v) =>
        [
          'rsrp_threshold',
          'sinr_threshold',
          'power_threshold',
          'antenna_db',
          'building_db',
          'municipality',
        ].includes(key)
          ? undefined
          : v,
      )
    } catch {
      return ''
    }
  }
  get reviewed() {
    return !!this.checked && this.checked.key === this.reviewKey && !!this.checked.key
  }
  get preset() {
    const params: Params = {
      ...structuredClone(this.params),
      explicitTech: true,
      operators: '',
      custom: false,
      nrColumn: '',
    }
    return { task: this.task, params }
  }
  snapshot() {
    const j = new Job(this.task)
    Object.assign(j, this, {
      params: structuredClone(this.params),
      main: this.main.map((s) => ({ ...s })),
      lte: this.lte.map((s) => ({ ...s })),
      gsm: this.gsm.map((s) => ({ ...s })),
      grid: this.grid && { ...this.grid },
      template: this.template && { ...this.template },
      mapping: structuredClone(this.mapping),
      cuts: structuredClone(this.cuts),
      manual: this.manual.slice(),
      overrides: new Map(this.overrides),
      span: [...this.span],
    })
    return j
  }
}
