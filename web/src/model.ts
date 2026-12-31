import * as workflow from './navigation'
import { edit } from './panel'
import { family, friendly, isCoverage, isProtocol, newParams, taskMode, token } from './types'
import type { Source, Task, Filter, WindowTime, Review, Names, Preview, Tech, Role, Params } from './types'
import { reader } from './compute'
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
export function decimal(s: string, what: string, min?: number, integer = false) {
  return edit<number>('decimal', { raw: s, label: what, sign: min === undefined ? 0 : min === 0 ? 1 : 2, integer })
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
  rules: Filter[] = []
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
    return workflow.needsLte(this.task, this.tech, this.params.mobile)
  }
  get needsGsm() {
    return this.task === 'areaReport'
  }
  get embedded() {
    const count = this.main.reduce((n, s) =>
      n + Number(s.sqc && s.scans.some((v) => v.schema.technology === 'lte')), 0)
    return workflow.embedded(this.needsLte, this.lte.length, this.main.length, count)
  }
  get enabled() {
    return this.rules.filter((r) => r.enabled && r.rule)
  }
  get inactive() {
    return this.rules.filter((r) => !r.enabled && r.rule).map((r) => r.path)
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
    // Disabled rules can suggest fixes during review. A failed import must
    // never reach the measurement worker, even after enabling all rules.
    for (const r of this.rules) if (r.rule) data[r.path] = r.file
    return data
  }
  setRules(enabled: boolean, path?: string) {
    for (const r of this.rules) if (r.rule && (path === undefined || r.path === path)) r.enabled = enabled
  }
  async addRule(file: File) {
    const path = 'rules/' + nextFile++ + '/' + file.name.replaceAll(/[\\/\0]/g, '_')
    const item: Filter = { path, file, enabled: false }
    try {
      if (!/\.txt$/i.test(file.name)) throw Error('Vyberte filter vo formáte TXT.')
      item.rule = (await reader.request<Filter['rule']>({ cmd: 'filter', path }, { [path]: file })).result
      item.enabled = true
    } catch (e) {
      item.error = friendly(e)
    }
    this.rules.push(item)
  }
  changeTechnology(tech: Tech, db = this.params.db) {
    const { reset, db: enabled } = workflow.changeTechnology(!!this.template, this.tech, tech, this.params.db, db)
    if (reset) this.template = undefined
    this.params.tech = tech
    this.params.db = enabled
    this.params.explicitTech = true
    this.mapping = {}
    this.span = [null, null]
    return reset
  }
  infer() {
    const [tech, stream] = edit<[Tech, Params['stream']]>('infer', this.form())
    this.params.tech = tech
    this.params.stream = stream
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
      const columns = this.columns(key)
      const idx = edit<number>('paired', { field, selected: token(column), keys: columns.map(token) })
      if (idx !== -2) map[pair] = columns[idx] || ''
    }
  }
  scans(): Scan[] {
    type Track = { group: number; index: number; tech: Tech | ''; mapping: string; physical: boolean }
    const files = [this.main, this.lte, this.gsm]
    return edit<Track[]>('tracks', this.form()).map(({ group, index, tech, mapping, physical }) => {
      const src = files[group][index]
      let names: Names = this.mapping[mapping] || {}
      if (group === 2) names = mapping ? { rsrp: mapping } : {}
      else if (physical) names = { ...names, frequency: src.hz }
      return { src, tech: tech || null, names }
    })
  }
  // Pass only plain metadata. Blob handles, raw columns and UI objects stay
  // with the browser. The form module owns validation and the worker request.
  private form() {
    const source = (s: Source) => ({
      path: s.path, encoding: s.encoding, tech: s.tech, sqc: s.sqc,
      scanners: s.scans.map((v) => v.schema.technology), hz: s.hz, plmn: s.plmn,
      name: s.file.name, error: s.error || '',
      identity: JSON.stringify([s.file.name, s.file.lastModified, s.file.size]),
      primary: !!this.primary(s),
    })
    const rules = this.enabled
    return {
      task: this.task, p: this.params, main: this.main.map(source), lte: this.lte.map(source),
      gsm: this.gsm.map(source), grid: this.grid ? source(this.grid) : null,
      template: this.template ? source(this.template) : null, code: this.code, place: this.place,
      rules: rules.map((r) => r.path),
      columns: this.zones ? this.mapped('legacy') : this.mapping[this.mapKey] || {},
      anchor: this.mapping.anchor || {},
      frequency: this.frequencies ? { lte: this.mapped('lte'), '5g': this.mapped('5g') } : {},
      cuts: this.cuts, paused: this.paused, span: this.span,
    }
  }
  validate() {
    edit<boolean>('validate', this.form())
  }
  config() {
    return edit<Record<string, unknown>>('config', this.form())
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
      // The processing engine checks whether an edit changes the imported rows.
      return JSON.stringify({ ...c, inactive: this.inactive }, (key, v) =>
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
      rules: this.rules.map((r) => ({ ...r })),
      span: [...this.span],
    })
    return j
  }
}
