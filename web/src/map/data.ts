import type { Job, Scan } from '../model'
import type { Result } from '../state'
import type { ResponseData } from '../compute'
import { Engine, joinChunks } from '../compute'
import { friendly, layerLabel, networkLabel, nice } from '../types'
import type { Layer, Page, Scope, Marker } from '../types'

export type XY = [number, number]
export type Box = [number, number, number, number]
export type Camera = { x: number; y: number; scale: number }
export type View = Camera & { width: number; height: number }
export type Stage = 'results' | 'raw' | 'both'
export type Shape = 'auto' | 'circle' | 'ellipse' | 'square' | 'diamond' | 'triangle'
export type SymbolStyle = {
  shape: Shape
  width: number
  height: number
  border: number
  orientation: 'fixed' | 'along' | 'across'
}
export type Style = ReturnType<typeof initialStyle>
export type MapScreen = { data: MapData; cut: boolean; editIndex?: number; returnTo: Page }
export type Raw = {
  scan: Scan
  name: string
  networkCounts: Map<number, number>
  idx: number
  data: Float64Array
  skipped: number
  tech: string
  power: string
  frequency: string
  size: number
}
export type Pick = { index: number; raw?: Raw }
export type FixedPick = { index: number; raw: Raw }
type GridInfo = { corners: XY[]; count: number }
export type GridCell = { id: number; code: string; residents: number; center: XY; outline: XY[] }
export type Scene = {
  data: MapData
  view: View
  layer?: Layer
  points: Float64Array
  rasters: Raw[]
  net: number | null
  reference?: Float64Array
  dark: boolean
  showRaw: boolean
  selected?: Pick
  cut?: FixedPick[]
  cutMode?: boolean
}
export const empty = () => new Float64Array(0)
export const symbol = (): SymbolStyle => ({ shape: 'auto', width: 0, height: 7, border: 1, orientation: 'fixed' })
export const initialStyle = () => ({
  results: symbol(),
  raw: symbol(),
  highlight: true,
  marks: true,
  line: 1,
  opacity: -1,
  custom: {} as Record<number, string>,
  names: true,
  tunnels: true,
  grid: false,
  zones: true,
  reference: true,
  power: true,
})
export const colors = (dark: boolean, style: Style) =>
  (dark
    ? [
        '#6ad9c4',
        '#ffc167',
        '#ffac7b',
        '#abbcc7',
        '#86b9ff',
        '#86b9ff',
        '#71ddff',
        '#489fd4',
        '#bc93eb',
        '#ffb565',
        '#abbcc7',
        '#eaf0f4',
        '#c3b2ff',
        '#32424b',
      ]
    : [
        '#00775a',
        '#ab6106',
        '#bf520f',
        '#4c6760',
        '#336cad',
        '#336cad',
        '#08538b',
        '#1e90bb',
        '#8c61b2',
        '#b45b12',
        '#4c6760',
        '#162f29',
        '#513690',
        '#d6e4de',
      ]
  ).map((hex, i) => style.custom[i] || hex)
export const outcomes = ['Vyhovuje', 'Čiastočná zhoda', 'Nevyhovuje', 'Bez meraní', 'Bez kontroly filtrov']
export const rawNames = [
  'Merania',
  'Od −90 dBm',
  '−105 až −90 dBm',
  '−120 až −105 dBm',
  'Pod −120 dBm',
  'Bez výkonu',
  'Mriežka územia',
  'Tunely',
  'Pravouhlá sieť',
]
export const PL = 15,
  RAW = 12,
  GRID = 10
export const bounds = (v: View): Box => [
  v.x - v.width / 2 / v.scale,
  v.y - v.height / 2 / v.scale,
  v.x + v.width / 2 / v.scale,
  v.y + v.height / 2 / v.scale,
]
export const screen = (v: View, x: number, y: number): XY => [
  (x - v.x) * v.scale + v.width / 2,
  (v.y - y) * v.scale + v.height / 2,
]
export const world = (v: View, x: number, y: number): XY => [
  v.x + (x - v.width / 2) / v.scale,
  v.y - (y - v.height / 2) / v.scale,
]
export const inBox = (box: Box, x: number, y: number) => x >= box[0] && y >= box[1] && x <= box[2] && y <= box[3]
export const samePick = (a: Pick | undefined, b: Pick) => !!a && a.index === b.index && a.raw === b.raw
export const pickedTime = (p: FixedPick) => p.raw.data[p.index * RAW + 3]
export const netLabel = (net: number) => networkLabel(Math.floor(net / 1000), net % 1000)
export function rawMatch(raw: Raw, l: Layer) {
  if (!l.technology) return true
  const t = l.technology === 'NR z LTE' ? 'LTE' : l.technology.toUpperCase()
  return t === raw.tech || (t === '5G' && raw.tech.startsWith('5G'))
}
export function cameraFor([x, y, X, Y]: Box, width: number, height: number, pad: number): Camera {
  if (!Number.isFinite(x)) return { x: -360000, y: -1220000, scale: 0.0014 }
  const dx = Math.max(16, X - x + 2 * pad),
    dy = Math.max(16, Y - y + 2 * pad)
  return {
    x: (x + X) / 2,
    y: (y + Y) / 2,
    scale: Math.min(18, Math.max(0.00015, Math.min((width - 54) / dx, (height - 60) / dy) * 0.96)),
  }
}
const noNet = Number.MIN_SAFE_INTEGER
export function rawFilter(result: MapData, layer?: Layer) {
  let net = result.rawNetwork
  if (layer && !layer.combined) {
    const key = Number(layer.mcc) * 1000 + Number(layer.mnc)
    net = net === null || net === key ? key : noNet
  }
  const sources = (result.rawData || []).filter(
    (r) =>
      (result.rawFile < 0 || r.idx === result.rawFile) &&
      (!layer || rawMatch(r, layer)) &&
      (net === null || r.networkCounts.has(net)),
  )
  return { net, sources }
}
export class MapData {
  stage: Stage
  style = initialStyle()
  rawData?: Raw[]
  rawFile = -1
  rawNetwork: number | null = null
  selected?: Pick
  view?: View
  savedView?: View
  manualView = false
  index = 0
  private layerCache = new Map<number, Float64Array>()
  private rawReader?: Engine
  private loadingRaw?: Promise<Raw[]>
  private gridReader?: Engine
  private gridReady = false
  warning = ''
  constructor(
    public origin: Job,
    public result?: Result,
  ) {
    this.stage = result ? 'results' : 'raw'
    this.index = this.layers[0]?.id ?? 0
  }
  get layers() {
    return this.result?.value.layers || []
  }
  get active() {
    return this.layers.find((l) => l.id === this.index)
  }
  get indoor() {
    return this.result?.indoor ?? false
  }
  get size() {
    return this.origin.points
      ? Number(this.origin.params.radius.replace(',', '.')) * 2
      : this.origin.area
        ? 100
        : Number(this.origin.params.size.replace(',', '.')) || 100
  }
  get grid() {
    return this.origin.area && this.origin.grid && !this.origin.grid.error ? this.origin.grid : undefined
  }
  get hasPoints() {
    return !!this.layers.length
  }
  get networks() {
    const all = new Set<number>()
    for (const f of this.rawData || [])
      if (this.rawFile < 0 || f.idx === this.rawFile) for (const key of f.networkCounts.keys()) all.add(key)
    return [...all].sort((a, b) => a - b)
  }
  choose(index: number) {
    this.index = index
    if (this.stage === 'raw') this.stage = 'results'
    if (this.selected && !this.selected.raw) this.selected = undefined
  }
  remember() {
    if (this.view) this.savedView = { ...this.view }
  }
  async layer(l?: Layer): Promise<Float64Array> {
    if (!l || !this.result) return empty()
    const hit = this.layerCache.get(l.id)
    if (hit) return hit
    const response = await this.result.engine.request({ cmd: 'layer', index: l.id })
    const data = joinChunks(response.chunks)
    if (this.layerCache.size > 4) this.layerCache.delete(this.layerCache.keys().next().value!)
    this.layerCache.set(l.id, data)
    return data
  }
  async detail(index: number) {
    return (await this.result!.engine.request<Marker>({ cmd: 'detail', index: this.index, point: index })).result
  }
  async readRaw() {
    if (this.rawData) return this.rawData
    if (this.loadingRaw) return this.loadingRaw
    const load = this.loadRaw()
    this.loadingRaw = load
    try {
      return await load
    } finally {
      if (this.loadingRaw === load) this.loadingRaw = undefined
    }
  }
  private async loadRaw() {
    const reader = (this.rawReader = new Engine())
    const out: Raw[] = [],
      issues: string[] = []
    try {
      for (const scan of this.origin.scans()) {
        const { src, tech, names } = scan
        try {
          const r = await reader.request<PickRaw>(
            { cmd: 'observations', path: src.path, encoding: src.encoding, tech, names },
            { [src.path]: src.file },
          )
          if (!r.result.size) {
            issues.push(src.file.name + ' · Súbor nemá použiteľnú polohu.')
            continue
          }
          const data = joinChunks(r.chunks)
          const networkCounts = new Map<number, number>()
          for (let i = 4; i < data.length; i += RAW) {
            const key = data[i]
            if (Number.isFinite(key)) networkCounts.set(key, (networkCounts.get(key) || 0) + 1)
          }
          out.push({
            ...r.result,
            scan,
            idx: out.length,
            networkCounts,
            name: nice(src.path) + ' · ' + r.result.tech,
            data,
          })
        } catch (e) {
          if (e instanceof DOMException && e.name === 'AbortError') throw e
          issues.push(src.file.name + ' · ' + friendly(e))
        }
      }
    } finally {
      reader.stop()
      if (reader === this.rawReader) this.rawReader = undefined
    }
    this.warning = issues.join(' ')
    if (!out.length) throw Error(this.warning || 'Na mape chýbajú merania s polohou GPS.')
    this.rawData = out
    return out
  }
  queryGrid(q: { point: XY }): Promise<ResponseData<GridCell | null>>
  queryGrid(q: { area?: [XY, XY] }): Promise<ResponseData<GridInfo>>
  async queryGrid(q: { point: XY } | { area?: [XY, XY] }) {
    const grid = this.grid!
    const worker = (this.gridReader ??= new Engine())
    const result = await worker.request<GridInfo | GridCell | null>(
      { cmd: 'grid', code: this.origin.code.trim(), path: grid.path, ...q },
      this.gridReady ? {} : { [grid.path]: grid.file },
    )
    this.gridReady = true
    return result
  }
  async extent(stage: Stage): Promise<Box> {
    const b: Box = [Infinity, Infinity, -Infinity, -Infinity]
    function add(x: number, y: number) {
      if (x < b[0]) b[0] = x
      if (y < b[1]) b[1] = y
      if (x > b[2]) b[2] = x
      if (y > b[3]) b[3] = y
    }
    if (stage !== 'raw')
      for (const l of this.layers) {
        const [x, y, X, Y] = l.extent
        add(x, y)
        add(X, Y)
      }
    if (stage !== 'results') {
      await this.readRaw()
      const { net, sources } = rawFilter(this)
      for (const { data: r } of sources)
        for (let i = 0; i < r.length; i += RAW) if (net === null || r[i + 4] === net) add(r[i], r[i + 1])
    }
    return b
  }
  async fit(w: number, h: number, stage: Stage = this.stage) {
    const b = await this.extent(stage)
    const pad = this.origin.area
      ? 56
      : this.origin.points
        ? this.size * 0.55
        : !this.origin.segmented
          ? this.size * 0.56
          : 15
    return { ...cameraFor(b, w, h, pad), width: w, height: h }
  }
  async scene(view: View, dark: boolean, layer: Layer | undefined, stage: Stage, series = false): Promise<Scene> {
    const points = await this.layer(layer)
    const showRaw = stage !== 'results'
    if (showRaw) await this.readRaw()
    const { net, sources } = rawFilter(this, series ? layer : undefined)
    let reference: Float64Array | undefined
    if (this.grid && this.style.reference && this.style.zones && view.scale * 100 >= 6) {
      const [x, y, X, Y] = bounds(view)
      try {
        reference = joinChunks(
          (
            await this.queryGrid({
              area: [
                [x, y],
                [X, Y],
              ],
            })
          ).chunks,
        )
      } catch (e) {
        this.warning = 'Referenčná mriežka · ' + friendly(e)
      }
    }
    let selected = this.selected
    if (selected?.raw && (!sources.includes(selected.raw) || !showRaw)) selected = undefined
    if (selected && !selected.raw && layer && layer.id !== this.index) {
      const original = await this.layer(this.active)
      const off = selected.index * PL
      let nearest = -1,
        distance = Infinity
      for (let i = 0; i < points.length; i += PL) {
        if (points[i + 5] === original[off + 5] && points[i + 6] === original[off + 6]) {
          nearest = i / PL
          break
        }
        const d = (points[i] - original[off]) ** 2 + (points[i + 1] - original[off + 1]) ** 2
        if (d < distance) {
          nearest = i / PL
          distance = d
        }
      }
      selected = nearest < 0 ? undefined : { index: nearest }
    }
    return {
      data: this,
      view,
      points,
      rasters: showRaw ? sources : [],
      net,
      layer,
      dark,
      reference,
      showRaw,
      selected,
    }
  }
  pages(scope: Scope, choice: 'all' | 'current' | 'off'): { layer?: Layer; stage: Stage; series: boolean }[] {
    if (choice === 'off' || !this.layers.length) return []
    if (choice === 'current')
      return [{ layer: this.stage === 'raw' ? undefined : this.active, stage: this.stage, series: false }]
    const output: { layer?: Layer; stage: Stage; series: boolean }[] = []
    const add = (l: Layer | undefined) => {
      if (l) output.push({ layer: l, stage: this.stage === 'both' ? 'both' : 'results', series: true })
    }
    if (this.origin.coverage) {
      const s = this.result!.value.summary
      for (const t of s.overall_coverage || []) {
        if (scope !== 'any_network')
          for (const r of s.coverage_stats || [])
            if (t.technology === r.technology)
              add(
                this.layers.find(
                  (l) => l.technology === t.technology && l.mcc === String(r.mcc) && l.mnc === String(r.mnc),
                ),
              )
        if (scope !== 'operators') add(this.layers.find((l) => l.technology === t.technology && l.combined))
      }
    } else this.layers.forEach(add)
    if (this.stage === 'raw') output.push({ stage: 'raw', series: false })
    return output
  }
  description(layer?: Layer) {
    return layer
      ? layerLabel(layer) + (this.origin.coverage ? (this.indoor ? ' · interiér' : ' · exteriér') : '')
      : 'Pôvodné merania'
  }
  abort() {
    this.rawReader?.stop()
    this.loadingRaw = undefined
    this.gridReader?.stop()
    this.gridReader = undefined
    this.gridReady = false
  }
  dispose() {
    this.abort()
    this.rawData = undefined
    this.layerCache.clear()
  }
}
type PickRaw = { skipped: number; tech: string; power: string; frequency: string; size: number }
