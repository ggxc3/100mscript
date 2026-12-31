import { panel } from '../panel'
import { timeOptions, zoomed } from './geo'
import type { TargetedPointerEvent, TargetedWheelEvent } from 'preact'
import { ui } from '../state'
import { reader } from '../compute'
import { friendly } from '../types'
import type { Marker } from '../types'
import { PL, RAW, GRID, inBox, pickedTime, world, screen, samePick, cameraFor } from './data'
import type { Scene, MapScreen, Stage, View, Pick, GridCell, FixedPick, XY, Box } from './data'
import { backdrop } from './atlas'
import type { Backdrop } from './atlas'
import { paint, coords, hits } from './draw'
import type { Painted } from './draw'
import { tunnels, visible, passages, hitTube } from './tunnels'
import type { Pass, Tunnel } from './tunnels'

type Drag = { at: XY; from: XY; moved: boolean }
// A single click can give thousands of possible times on a dense drive.
const clock = new Intl.DateTimeFormat('sk-SK', {
  timeZone: 'Europe/Bratislava',
  day: '2-digit',
  month: '2-digit',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  fractionalSecondDigits: 3,
  hourCycle: 'h23',
})
export function localTime(ms: number) {
  return Number.isFinite(ms) ? clock.format(ms).replaceAll(',', '.') : 'Bez dátumu a času'
}
const timestamp = async (time: number) =>
  (await reader.request<[string, string]>({ cmd: 'interval', time })).result.join(' ')
export class MapController {
  constructor(public state: MapScreen) {
    this.cut = state.cut
  }
  get m() {
    return this.state.data
  }
  get view() {
    return this.m.view
  }
  get steered() {
    return this.state.cut
  }
  private previousStage?: Stage
  cut = false
  replaceEnd?: number
  ends: FixedPick[] = []
  candidates: FixedPick[][] = []
  routeStart?: { source: number; a: number; b: number }
  tunnel?: Tunnel
  passes: Pass[] = []
  tubes: Tunnel[] = []
  painted?: Painted
  scene?: Scene
  base: Backdrop = { tiles: [], incomplete: false }
  focus?: Marker
  gridCell?: GridCell
  options: Pick[] = []
  panel: 'layers' | 'style' | 'detail' = 'layers'
  collapsed = false
  error = ''
  busy = true
  private mounted = false
  private canvas?: HTMLCanvasElement
  private observer?: ResizeObserver
  private ticket = 0
  private selection = 0
  private queued = 0
  private drags = new Map<number, Drag>()
  private frame = 0
  private w = 1
  private h = 1
  connect(el: HTMLCanvasElement) {
    this.canvas = el
    this.mounted = true
    const resize = () => {
      const rect = el.getBoundingClientRect()
      if (rect.width < 5 || rect.height < 5) return
      const factor = Math.min(2.5, devicePixelRatio || 1)
      const width = Math.round(rect.width * factor)
      const height = Math.round(rect.height * factor)
      if (rect.width === this.w && rect.height === this.h && el.width === width && el.height === height) return
      this.w = rect.width
      this.h = rect.height
      el.width = width
      el.height = height
      const v = this.view
      if (v && (!this.steered || this.scene)) {
        this.set({ ...v, width: this.w, height: this.h }, false, this.m.manualView)
      } else void this.fit()
    }
    if (this.cut) this.m.stage = 'raw'
    this.observer = new ResizeObserver(resize)
    this.observer.observe(el)
    // Size and start the first frame in the mount pass. Waiting for the
    // observer also delays a fully cached view by one or two screen refreshes.
    resize()
    this.keyEvents(true)
    void tunnels()
      .then((t) => {
        this.tubes = t
        this.draw()
      })
      .catch(this.fail)
    return () => {
      this.mounted = false
      this.ticket++
      this.observer?.disconnect()
      this.keyEvents(false)
      cancelAnimationFrame(this.frame)
      clearTimeout(this.queued)
      this.m.abort()
    }
  }
  fail = (e: unknown) => {
    if (!this.mounted || (e instanceof DOMException && e.name === 'AbortError')) return
    this.error = friendly(e)
    this.busy = false
    ui.refresh()
  }
  update = () => {
    if (!this.mounted) return
    if (this.m.result) this.m.result.pdf = undefined
    this.draw()
    ui.refresh()
  }
  draw = () => {
    if (!this.canvas || !this.mounted || !this.scene || !this.view) return
    const ctx = this.canvas.getContext('2d', { alpha: false })
    if (!ctx) return
    const v = this.view
    ctx.setTransform(this.canvas.width / v.width, 0, 0, this.canvas.height / v.height, 0, 0)
    this.scene = {
      ...this.scene,
      view: v,
      selected: this.m.selected,
      dark: ui.dark,
      cut: this.ends,
      cutMode: this.cut,
    }
    this.painted = paint(ctx, this.scene, this.base, this.tubes)
    if (this.gridCell) {
      const xy = this.gridCell.outline.map((p) => screen(v, ...p))
      ctx.beginPath()
      xy.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)))
      ctx.closePath()
      ctx.fillStyle = '#ffae1c50'
      ctx.fill()
      ctx.strokeStyle = '#c57600'
      ctx.lineWidth = 2
      ctx.stroke()
    }
  }
  refresh = async () => {
    if (!this.view || !this.mounted) return
    const id = ++this.ticket,
      v = this.view,
      m = this.m
    const stage = m.stage
    this.error = ''
    this.busy = true
    ui.refresh()
    try {
      const bg = backdrop(v, ui.dark)
      const scene = await m.scene(v, ui.dark, stage === 'raw' ? undefined : m.active, stage)
      if (!this.mounted || id !== this.ticket) return
      this.scene = scene
      // Most repeat visits have the whole background in memory. Give it
      // one frame, then show the measurements first on slower connections.
      const preview = requestAnimationFrame(() => {
        if (this.mounted && id === this.ticket && this.busy) {
          this.draw()
          ui.refresh()
        }
      })
      const base = await bg
      cancelAnimationFrame(preview)
      if (!this.mounted || id !== this.ticket) return
      this.busy = false
      this.base = base
      this.draw()
      if (m.selected && !m.selected.raw && !this.focus) void this.loadFocus(m.selected)
      ui.refresh()
    } catch (e) {
      if (id === this.ticket) this.fail(e)
    }
  }
  fit = async () => {
    const id = ++this.ticket
    this.busy = true
    ui.refresh()
    try {
      const v = await this.m.fit(this.w, this.h)
      if (id === this.ticket && this.mounted) this.set(v, false, false)
    } catch (e) {
      if (id === this.ticket) this.fail(e)
    }
  }
  set(v: View, delay = false, manual = true) {
    this.m.manualView = manual
    this.m.view = v
    this.ticket++
    clearTimeout(this.queued)
    if (!delay) return void this.refresh()
    cancelAnimationFrame(this.frame)
    this.frame = requestAnimationFrame(() => this.draw())
    this.queued = window.setTimeout(() => void this.refresh(), 105)
  }
  zoom = (by: number, anchor?: XY) => {
    const v = this.view
    if (!v) return
    const [a, b] = anchor || [v.width / 2, v.height / 2]
    this.set(zoomed(v, a - v.width / 2, b - v.height / 2, by), true)
  }
  country = () =>
    this.set({
      ...cameraFor([-605000, -1353000, -145000, -1132000], this.w, this.h, 5500),
      width: this.w,
      height: this.h,
    })
  gridFit = async () => {
    try {
      const { result } = await this.m.queryGrid({})
      const { corners } = result
      const xs = corners.map((p) => p[0]),
        ys = corners.map((p) => p[1])
      const box: Box = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)]
      this.set({ ...cameraFor(box, this.w, this.h, 60), width: this.w, height: this.h })
    } catch (e) {
      this.fail(e)
    }
  }
  change(stage: Stage, id?: number) {
    const refit = !this.m.manualView && this.m.stage !== stage
    if (id !== undefined) this.m.choose(id)
    this.m.stage = stage
    this.clear()
    if (this.view && !refit) void this.refresh()
    else void this.fit()
  }
  clear() {
    this.focus = undefined
    this.gridCell = undefined
    this.options = []
    this.m.selected = undefined
    this.ends = []
    this.candidates = []
    this.replaceEnd = undefined
    this.tunnel = undefined
    this.passes = []
    this.error = ''
    this.selection++
  }
  setCut(active: boolean) {
    this.cut = active
    this.clear()
    this.panel = 'layers'
    this.collapsed = false
    if (active) {
      this.previousStage = this.m.stage
      this.m.stage = 'raw'
    } else if (this.previousStage) {
      this.m.stage = this.previousStage
      this.previousStage = undefined
    }
    if (this.view) void this.refresh()
    else void this.fit()
  }
  private async loadFocus(p: Pick) {
    const id = ++this.selection
    if (!p.raw) {
      try {
        const focus = await this.m.detail(p.index)
        if (id === this.selection && this.mounted) {
          this.focus = focus
          ui.refresh()
        }
      } catch (e) {
        if (id === this.selection) this.fail(e)
      }
    }
  }
  choose(p: Pick, show = true) {
    this.gridCell = undefined
    this.focus = undefined
    this.m.selected = p
    this.error = ''
    if (show && !this.cut) {
      this.panel = 'detail'
      this.collapsed = false
    }
    void this.loadFocus(p)
    this.update()
  }
  async findPlace(term: string) {
    if (this.busy || this.cut || !this.scene?.layer || this.m.stage === 'raw') return false
    const layer = this.m.index
    const ticket = this.ticket
    const previous = this.selection
    const index = await this.m.findPlace(term)
    if (!this.mounted || this.panel !== 'detail' || ticket !== this.ticket ||
      previous !== this.selection || this.m.index !== layer || this.scene.layer.id !== layer) return false
    this.options = []
    this.choose({ index })
    this.center()
    return true
  }
  center = () => {
    const p = this.m.selected
    if (this.scene && p && this.view) {
      const [x, y] = coords(this.scene, p)
      this.set({ ...this.view, x, y })
    }
  }
  move = (by: number) => {
    const s = this.scene
    if (!s || this.cut) return
    const p = this.m.selected
    const raw = p?.raw || (!s.layer ? s.rasters[0] : undefined)
    const size = raw ? raw.size : s.points.length / PL
    if (!size) return
    const start = p?.index ?? (by > 0 ? -1 : 0)
    for (let i = 1; i <= size; i++) {
      const index = (start + i * by + size) % size
      if (raw && s.net !== null && raw.data[index * RAW + 4] !== s.net) continue
      this.options = []
      const next = { raw, index }
      this.choose(next)
      const [x, y] = screen(s.view, ...coords(s, next))
      if (!inBox([10, 10, this.w - 10, this.h - 10], x, y)) this.center()
      return
    }
  }
  pickTube = (t: Tunnel) => {
    this.tunnel = t
    this.ends = []
    this.candidates = []
    this.replaceEnd = undefined
    if (this.scene) this.passes = passages(t, this.tubes, this.scene.rasters, this.scene.net)
    this.collapsed = false
    this.update()
  }
  get visibleTunnels() {
    return this.view ? visible(this.tubes, this.view) : []
  }
  addEnd(list: Pick[]) {
    const restart = this.ends.length >= 2 && this.replaceEnd === undefined
    const at = restart ? 0 : (this.replaceEnd ?? this.ends.length)
    const other = !restart ? this.ends[1 - at] : undefined
    const previous = other && pickedTime(other)
    const candidates = timeOptions(list, previous)
    if (!candidates.length)
      return this.fail('Na tomto mieste nie je bod s dátumom a časom. Priblížte mapu a vyberte iný bod.')
    if (restart) {
      this.ends = []
      this.candidates = []
    }
    this.tunnel = undefined
    this.ends[at] = candidates.find((c) => pickedTime(c) !== previous) || candidates[0]
    this.candidates[at] = candidates
    this.replaceEnd = undefined
    this.collapsed = false
    this.choose(this.ends[at], false)
  }
  applyCut = async (a: number, b: number) => {
    try {
      const [start, end] = await Promise.all([timestamp(Math.min(a, b)), timestamp(Math.max(a, b))])
      await ui.time({ start, end }, this.state.editIndex)
      if (this.previousStage) this.m.stage = this.previousStage
      ui.leaveMap('time')
      ui.notify('Úsek ' + start + ' – ' + end + ' bude vynechaný pri ďalšom spracovaní.')
    } catch (e) {
      this.fail(e)
    }
  }
  click = async (x: number, y: number) => {
    const s = this.scene
    if (!s) return
    const list = hits(s, x, y)
    if (this.cut) {
      const tube = this.painted?.tunnelLabels.find((l) => inBox(l.box, x, y))
      if (tube) return this.pickTube(tube.tunnel)
      const hit = !list.length && hitTube(this.tubes, s.view, x, y)
      if (hit) return this.pickTube(hit)
      return this.addEnd(list)
    }
    if (list.length) {
      this.options = list
      const at = list.findIndex((v) => samePick(this.m.selected, v))
      return this.choose(list[(at + 1) % list.length])
    }
    this.clear()
    if (s.reference && s.reference.length >= GRID) {
      const id = this.selection
      try {
        const r = await this.m.queryGrid({ point: world(s.view, x, y) })
        if (id === this.selection && r.result) {
          this.gridCell = r.result
          this.panel = 'detail'
          this.collapsed = false
        }
      } catch (e) {
        this.fail(e)
      }
    }
    this.update()
  }
  private pos(e: PointerEvent | WheelEvent): XY {
    const rect = this.canvas!.getBoundingClientRect()
    return [e.clientX - rect.left, e.clientY - rect.top]
  }
  wheel = (e: TargetedWheelEvent<HTMLCanvasElement>) => {
    e.preventDefault()
    this.zoom(panel().panel_wheel(e.deltaY, e.deltaMode), this.pos(e))
  }
  down = (e: TargetedPointerEvent<HTMLCanvasElement>) => {
    if (e.button !== 0) return
    const from = this.pos(e)
    e.currentTarget.setPointerCapture(e.pointerId)
    this.drags.set(e.pointerId, { at: from, from, moved: false })
    if (this.drags.size > 1) for (const d of this.drags.values()) d.moved = true
  }
  drag = (e: TargetedPointerEvent<HTMLCanvasElement>) => {
    const d = this.drags.get(e.pointerId),
      v = this.view
    if (!d || !v) return
    const [a, b] = this.pos(e)
    if (!d.moved && Math.hypot(a - d.from[0], b - d.from[1]) < 4) return
    d.moved = true
    const other = Array.from(this.drags.values()).find((item) => item !== d)
    if (other) {
      const [x, y] = other.at
      const distance = Math.hypot(x - d.at[0], y - d.at[1])
      if (distance > 1) this.zoom(Math.hypot(x - a, y - b) / distance, [x, y])
    } else this.set({ ...v, x: v.x - (a - d.at[0]) / v.scale, y: v.y + (b - d.at[1]) / v.scale }, true)
    d.at = [a, b]
  }
  up = (e: TargetedPointerEvent<HTMLCanvasElement>) => {
    const d = this.drags.get(e.pointerId)
    this.drags.delete(e.pointerId)
    if (d && !d.moved && e.type === 'pointerup') void this.click(...this.pos(e))
  }
  key = (e: KeyboardEvent) => {
    if (this.cut && e.key === 'Escape' && !this.steered) {
      e.preventDefault()
      this.setCut(false)
      return
    }
    if (
      e.defaultPrevented ||
      e.metaKey ||
      e.ctrlKey ||
      e.altKey ||
      /^(INPUT|SELECT|TEXTAREA)$/.test((e.target as HTMLElement)?.tagName)
    )
      return
    const actions: Record<string, () => void> = {
      ArrowLeft: () => this.move(-1),
      ArrowRight: () => this.move(1),
      '+': () => this.zoom(1.45),
      '=': () => this.zoom(1.45),
      '-': () => this.zoom(1 / 1.45),
      '0': this.fit,
    }
    if (Object.hasOwn(actions, e.key)) {
      e.preventDefault()
      actions[e.key]()
    }
  }
  private keyEvents(on: boolean) {
    if (on) window.addEventListener('keydown', this.key, true)
    else window.removeEventListener('keydown', this.key, true)
  }
}
