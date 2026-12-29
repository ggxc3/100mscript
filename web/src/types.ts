export type Mode = 'area' | 'coverage' | 'points' | 'zones' | 'frequencies'
export type Task = Mode | 'areaReport' | 'stationReport'
export type Page =
  | 'home'
  | 'files'
  | 'check'
  | 'settings'
  | 'results'
  | 'columns'
  | 'time'
  | 'rules'
  | 'map'
  | 'export'
  | 'pdf'
  | 'help'
  | 'log'
  | 'reset'
  | 'about'
export type Tech = 'lte' | '5g_sa' | '5g_nsa' | 'gsm'
export type Scope = 'operators' | 'any_network' | 'both'
export type Role = 'main' | 'lte' | 'gsm' | 'grid' | 'template' | 'filter'
export type Names = Record<string, string>
export type Schema = {
  columns: string[]
  header_line: number
  header: string
  encoding: string
  technology: string
  sample_date?: string
}
export type Preview = { schema: Schema; legacy: Names; frequency: Names } & Record<Tech, Names>
export type Source = {
  file: File
  path: string
  encoding: string
  scans: Preview[]
  error?: string
  tech: string
  hz: string
  plmn: string
  sqc: boolean
}
export type Filter = {
  path: string
  file: Uint8Array | File
  manual: boolean
  error?: string
  rule?: { name: string; groups: { field: string; lo: number; hi: number }[][]; set: Record<string, number[]> }
}
export type WindowTime = { start: string; end: string }
export type Params = ReturnType<typeof newParams>
export function newParams() {
  const limits = () => ({ power: '-110', quality: '-5' })
  return {
    tech: 'lte' as Tech,
    explicitTech: false,
    geometry: 'segments',
    size: '100',
    radius: '1,5',
    share: false,
    checkQuality: true,
    lteQuality: true,
    bothGsm: true,
    preferPassing: false,
    thresholds: { gsm: limits(), lte: limits(), '5g_sa': limits(), '5g_nsa': limits() },
    building: '0',
    antenna: '0',
    speed: '',
    nrColumn: '',
    contiguous: false,
    tolerance: '1000',
    bandwidth: ['0', '0'],
    power: '-110',
    quality: '-5',
    stream: 'lte',
    mobile: false,
    empty: false,
    custom: false,
    operators: '',
    shareLegacy: false,
    db: false,
    gsmSch: false,
  }
}
export type Diagnostics = {
  invalid: number
  invalid_by_reason: Record<string, number>
  outside_grid: number
  outside_municipality: number
  outside_radius: number
  missing_anchor: number
  empty_segments: number
  longest_empty_range?: [number, number]
  route_starts?: number[]
  warnings: string[]
  examples: string[]
  read: number
}
export type Example = { file: string; row: number; hz?: number; mcc: string; mnc: string }
export type Review = {
  prepared: boolean
  needsConfirmation: boolean
  read: number
  sites: number
  assignments: number
  networks: [number, number, number][]
  unassigned: number
  examples: Example[]
  suggestions: { path: string; network: [number, number]; recovered: number; examples: Example[] }[]
  sourceRows: number[]
  issues: {
    file: string
    reason: string
    column: string
    expected: string
    count: number
    examples: { row: number; value: string }[]
  }[]
  diagnostics: Diagnostics
  excluded: number
  corrected: number
  blocked: string | null
  filters: number
}
export type Totals = {
  technology: string
  zones: number
  missing: number
  outside: number
  inside: number
  residents: number
  residents_outside: number
  residents_inside: number
  outside_percent: number
  inside_percent: number
  residents_outside_percent: number | null
  residents_inside_percent: number | null
}
export type Stats = Totals & { mcc: number; mnc: number }
export type Summary = {
  coverage_stats?: Stats[]
  overall_coverage?: Totals[]
  municipal_coverage?: (Totals & { code: string })[]
  diagnostics?: Diagnostics
  corrected_mnc: number
  unique_zones: number
  unique_operators: number
  exported_rows: number
  generated_rows: number
  exported_zones: number
  excluded_measurements: number
  excluded_zones: number
  operator_stats?: { mcc: string; mnc: string; good: number; bad: number }[]
  frequency_stats?: { technology: string; rows: number; matching: number; matching_bw: number }[]
  coverage_percent: number | null
  range_x_m: number | null
  range_y_m: number | null
  theoretical_total_zones: number | null
}
export type Layer = {
  id: number
  extent: [number, number, number, number]
  technology: string | null
  mcc: string
  mnc: string
  combined: boolean
  size: number
}
export type SheetRow =
  | { Area: { row: number; stats: Stats } }
  | {
      Station: {
        row: number
        station: number
        network: [number, number]
        measured: boolean
        power: number
        quality: number | null
        mhz: number
        nr: boolean | null
      }
    }
export type Evaluation = {
  summary: Summary
  rows: SheetRow[]
  signals: string[]
  layers: Layer[]
  paths: string[]
  headers: { simple: string[]; extended: string[] }[]
}
export type Channel = { hz: number; power: number; matching: boolean; matching_bw: boolean; samples: number }
export type Marker = {
  cell: [number, number]
  coordinates: [string, string]
  channels: Channel[] | null
  intervals: Record<string, [number, number]> | null
  detail: {
    samples: number
    source?: [number, number]
    best_network?: [number, number]
    radius_counts?: [number, number]
    pci?: number
    frequency_hz?: number
    nr?: boolean
    area?: [[number, number], number]
  }
  reading: 'Generated' | Record<string, Record<string, number | boolean | boolean[] | null>>
}
export const tasks: Record<Task, string> = {
  area: 'Obec alebo územie',
  coverage: 'Trasa alebo štvorce',
  points: 'Stanovištia',
  areaReport: 'Protokol obce',
  stationReport: 'Protokol stanovíšť',
  zones: 'Pôvodné zóny',
  frequencies: 'Frekvencie LTE + 5G',
}
export const technologies: Record<Tech, string> = { lte: 'LTE', '5g_sa': '5G SA', '5g_nsa': '5G NSA', gsm: 'GSM' }
export const encoding: Names = {
  auto: 'Automaticky',
  'utf-8': 'UTF-8',
  cp1250: 'CP1250',
  'iso-8859-2': 'ISO-8859-2',
  'iso-8859-1': 'ISO-8859-1',
}
export const number = (n: number | string | null | undefined, digits = 0) =>
  n == null
    ? '–'
    : Number(n).toLocaleString('sk-SK', { minimumFractionDigits: digits, maximumFractionDigits: digits })
export const pct = (n: number | null | undefined) => (n == null ? '–' : number(n, 2) + ' %')
export const nice = (p: string) => p.split('/').pop() || p
export const token = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, '')
export const network = (a: number | string, b: number | string) => {
  const code = Number(a) + '/' + Number(b)
  return ({ '231/1': 'Orange', '231/2': 'Telekom', '231/3': '4ka', '231/6': 'O2' } as Names)[code] || code
}
export const networkLabel = (a: string | number, b: string | number) => {
  const nm = network(a, b),
    code = a + '/' + b
  return nm === code ? code : nm + ' (' + code + ')'
}
export const layerLabel = (l: Layer) =>
  [l.technology?.toUpperCase(), l.combined ? 'Aspoň jedna sieť' : networkLabel(l.mcc, l.mnc)]
    .filter(Boolean)
    .join(' · ')
export const family = (t: Tech) => (t.startsWith('5g') ? '5g' : t)
export const today = () =>
  new Date().toLocaleDateString('sk-SK', { year: 'numeric', month: '2-digit', day: '2-digit' }).replaceAll(' ', '')
export const taskMode = (task: Task): Mode =>
  task === 'areaReport' ? 'area' : task === 'stationReport' ? 'points' : task
export const isProtocol = (task: Task) => task === 'areaReport' || task === 'stationReport'
export const isCoverage = (mode: Mode) => mode !== 'zones' && mode !== 'frequencies'
export function friendly(e: unknown) {
  return String(e instanceof Error ? e.message : e)
    .replace(/\b(in|rules)\/\d+\//g, '')
    .replace(/\/?out\//g, '')
}
