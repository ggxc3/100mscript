import { PL, RAW, GRID, bounds, screen, world, colors, inBox, outcomes, rawNames, samePick } from './data'
import type { Box, XY, View, Pick, Scene, SymbolStyle, Shape, Raw } from './data'
import type { Backdrop } from './atlas'
import { paintBase } from './atlas'
import { paintTunnels } from './tunnels'
import type { Tunnel } from './tunnels'
import { number } from '../types'

type Context = CanvasRenderingContext2D
export const powerKey = (n: number) =>
  !Number.isFinite(n) ? 10 : n >= -90 ? 6 : n >= -105 ? 7 : n >= -120 ? 8 : 9
export const labels = [...outcomes, ...rawNames]
export const current = (s: Scene) => (s.data.indoor ? 4 : 3)
export function coords(s: Scene, p: Pick): XY {
  const a = p.raw?.data || s.points,
    i = p.index * (p.raw ? RAW : PL)
  return [a[i], a[i + 1]]
}
export const effective = (sym: SymbolStyle, round: boolean): Shape =>
  sym.shape !== 'auto' ? sym.shape : sym.orientation === 'fixed' ? (round ? 'circle' : 'square') : 'ellipse'
export function stamp(
  ctx: Context,
  sym: SymbolStyle,
  round: boolean,
  base: number,
  angle: number,
  x: number,
  y: number,
  color: string,
  dark: boolean,
  key = -1,
  selected = false,
) {
  const shape = effective(sym, round),
    rx = sym.width ? sym.width / 2 : sym.shape === 'ellipse' ? 6 : base
  const ry = sym.shape === 'ellipse' ? sym.height / 2 : shape === 'ellipse' ? Math.max(rx * 0.55, 1.5) : rx
  const rotate = sym.orientation !== 'fixed' && Number.isFinite(angle)
  ctx.save()
  ctx.translate(x, y)
  ctx.fillStyle = color
  if (selected) {
    ctx.beginPath()
    ctx.arc(0, 0, Math.max(rx, ry) + 5, 0, 2 * Math.PI)
    ctx.lineWidth = 5
    ctx.strokeStyle = dark ? '#151b20' : '#fff'
    ctx.stroke()
    ctx.lineWidth = 2.4
    ctx.strokeStyle = dark ? '#ffed95' : '#142f29'
    ctx.stroke()
  }
  ctx.save()
  if (rotate)
    ctx.rotate(
      angle +
        (sym.orientation === 'across' ? Math.PI / 2 : 0) +
        (shape === 'triangle' || shape === 'diamond' || (shape === 'ellipse' && ry > rx) ? Math.PI / 2 : 0),
    )
  ctx.beginPath()
  if (shape === 'circle' || shape === 'ellipse') ctx.ellipse(0, 0, rx, ry, 0, 0, Math.PI * 2)
  else if (shape === 'triangle') {
    ctx.moveTo(0, -ry * 1.16)
    ctx.lineTo(rx, ry * 0.87)
    ctx.lineTo(-rx, ry * 0.87)
  } else if (shape === 'diamond') {
    ctx.moveTo(0, -ry)
    ctx.lineTo(rx, 0)
    ctx.lineTo(0, ry)
    ctx.lineTo(-rx, 0)
  } else ctx.rect(-rx, -ry, rx * 2, ry * 2)
  ctx.closePath()
  ctx.lineJoin = 'round'
  if (sym.border) {
    ctx.strokeStyle = dark ? '#18252d' : '#fff'
    ctx.lineWidth = sym.border * 2
    ctx.stroke()
  }
  if (key !== 3) ctx.fill()
  else {
    ctx.strokeStyle = color
    ctx.lineWidth = 1.6
    ctx.stroke()
  }
  ctx.restore()
  if (key >= 0 && key <= 3 && Math.min(rx, ry) >= 2.5) {
    const d = Math.min(3.2, rx * 0.53, ry * 0.53)
    ctx.beginPath()
    ctx.lineWidth = 1.35
    ctx.strokeStyle = key === 3 ? color : dark ? '#15272c' : '#fff'
    ctx.lineCap = 'round'
    if (key === 0) {
      ctx.moveTo(-d, 0)
      ctx.lineTo(-d * 0.28, d * 0.75)
      ctx.lineTo(d, -d * 0.7)
    }
    if (key === 1) {
      ctx.moveTo(-d, d)
      ctx.lineTo(d, -d)
    }
    if (key === 2) {
      ctx.moveTo(-d, -d)
      ctx.lineTo(d, d)
      ctx.moveTo(-d, d)
      ctx.lineTo(d, -d)
    }
    if (key === 3) {
      ctx.moveTo(-d, 0)
      ctx.lineTo(d, 0)
    }
    ctx.stroke()
  }
  ctx.restore()
}
function polygon(ctx: Context, v: View, a: Float64Array, off: number) {
  ctx.beginPath()
  for (let n = 0; n < 8; n += 2) {
    const [x, y] = screen(v, a[off + n], a[off + n + 1])
    if (!n) ctx.moveTo(x, y)
    else ctx.lineTo(x, y)
  }
  ctx.closePath()
}
function overdraw(ctx: Context, s: Scene, palette: string[]) {
  const { data: m, view: v, points: a, reference } = s
  const st = m.style
  ctx.save()
  if (st.grid) {
    const [x, y, X, Y] = bounds(v)
    const size = barSize(v.scale)
    ctx.strokeStyle = palette[13]
    ctx.lineWidth = 1
    ctx.globalAlpha = 0.72
    ctx.beginPath()
    for (let i = Math.ceil(x / size) * size; i < X; i += size) {
      const [left] = screen(v, i, 0)
      ctx.moveTo(left, 0)
      ctx.lineTo(left, v.height)
    }
    for (let i = Math.ceil(y / size) * size; i < Y; i += size) {
      const [, top] = screen(v, 0, i)
      ctx.moveTo(0, top)
      ctx.lineTo(v.width, top)
    }
    ctx.stroke()
  }
  if (st.zones && reference) {
    ctx.strokeStyle = palette[11]
    ctx.lineWidth = 0.85
    ctx.globalAlpha = 0.4
    for (let i = 0; i < reference.length; i += GRID) {
      polygon(ctx, v, reference, i + 2)
      ctx.stroke()
    }
  }
  if (st.zones && !m.origin.segmented) {
    const span = v.scale * m.size,
      area = m.origin.area && !s.showRaw,
      off = current(s)
    for (let i = 0; i < a.length; i += PL) {
      const [x, y] = screen(v, a[i], a[i + 1])
      if (x < -span || y < -span || x > v.width + span || y > v.height + span || span < 3) continue
      const selected = st.highlight && s.selected && !s.selected.raw && s.selected.index === i / PL
      const key = a[i + off],
        color = palette[key]
      const opacity =
        st.opacity >= 0
          ? st.opacity
          : key === 3
            ? 6
            : area && span < 32
              ? selected
                ? 94
                : 74
              : area && span < 135
                ? selected
                  ? 34
                  : 21
                : selected
                  ? 22
                  : 13
      ctx.fillStyle = ctx.strokeStyle = color
      if (m.origin.points) {
        ctx.beginPath()
        ctx.arc(x, y, span / 2, 0, Math.PI * 2)
      } else polygon(ctx, v, a, i + 7)
      ctx.globalAlpha = opacity / 100
      ctx.fill()
      if (st.line) {
        ctx.lineWidth = st.line + (selected ? 1 : 0)
        ctx.globalAlpha = selected ? 1 : 0.7
        ctx.stroke()
      }
    }
  }
  ctx.restore()
}
function barSize(scale: number) {
  const raw = 100 / scale,
    unit = 10 ** Math.floor(Math.log10(raw))
  return (raw >= 5 * unit ? 5 : raw >= 2 * unit ? 2 : 1) * unit
}
function scaleBar(ctx: Context, v: View, dark: boolean) {
  const metres = barSize(v.scale),
    w = metres * v.scale
  const x = 18,
    y = v.height - 17
  ctx.save()
  ctx.fillStyle = dark ? '#18252def' : '#ffffffea'
  ctx.beginPath()
  ctx.roundRect(x - 8, y - 25, Math.max(w, 54) + 16, 33, 6)
  ctx.fill()
  ctx.fillStyle = dark ? '#eaf0f4' : '#213730'
  ctx.font = '600 11px Inter, sans-serif'
  ctx.fillText(metres >= 1000 ? number(metres / 1000) + ' km' : metres.toLocaleString('sk-SK') + ' m', x, y - 11)
  ctx.strokeStyle = ctx.fillStyle
  ctx.lineWidth = 1.6
  ctx.beginPath()
  ctx.moveTo(x, y - 5)
  ctx.lineTo(x, y)
  ctx.lineTo(x + w, y)
  ctx.lineTo(x + w, y - 5)
  ctx.stroke()
  ctx.restore()
}

type Visitor = (x: number, y: number, p: Pick, k: number, angle: number) => void
function visit(s: Scene, cb: Visitor, box: Box = bounds(s.view)) {
  const { points: a, view: v, data: m } = s
  const pos = current(s)
  for (let i = 0; i < a.length; i += PL) {
    if (inBox(box, a[i], a[i + 1])) {
      const [x, y] = screen(v, a[i], a[i + 1])
      cb(x, y, { index: i / PL }, a[i + pos], a[i + 2])
    }
  }
  for (const raw of s.rasters) {
    const data = raw.data
    for (let i = 0; i < data.length; i += RAW) {
      if ((s.net === null || data[i + 4] === s.net) && inBox(box, data[i], data[i + 1])) {
        const [x, y] = screen(v, data[i], data[i + 1])
        cb(x, y, { index: i / RAW, raw }, m.style.power && !s.layer ? powerKey(data[i + 8]) : 5, data[i + 2])
      }
    }
  }
}
function rawCount(raw: Raw, net: number | null) {
  return net === null ? raw.size : raw.networkCounts.get(net) || 0
}
export function paint(ctx: Context, s: Scene, base: Backdrop, tubes: Tunnel[]) {
  const { data: m, view: v, dark } = s,
    st = m.style
  const palette = colors(dark, st)
  const reserved: Box[] = []
  if (st.names && s.points.length / PL + s.rasters.reduce((n, r) => n + r.size, 0) <= 12000) {
    visit(s, (x, y) => reserved.push([x - 6, y - 6, x + 6, y + 6]))
  }
  paintBase(ctx, v, base, dark, st.names, reserved)
  const tunnelLabels = st.tunnels || s.cutMode ? paintTunnels(ctx, v, tubes, palette[12], dark) : []
  overdraw(ctx, s, palette)
  const counts = Array<number>(11).fill(0)
  const cutTimes = s.cut?.map((p) => p.raw.data[p.index * RAW + 3]).sort((a, b) => a - b)
  const total = s.rasters.reduce((n, r) => n + rawCount(r, s.net), 0)
  // Only reduce overlapping screen symbols. Counts, exact hit testing and
  // timestamps still include every fix. A selected interval takes precedence
  // over other visits to the same pixel, independent of recording order.
  const stride = Math.floor(v.width / 3) + 1
  const seen = total > 2500 ? new Uint8Array(stride * (Math.floor(v.height / 3) + 1)) : undefined
  const round = m.origin.segmented || m.origin.points
  const radius = Math.min(6, Math.max(2.2, v.scale * m.size * 0.32))
  let highlight: (() => void) | undefined
  const compact =
    m.origin.area &&
    st.zones &&
    !s.showRaw &&
    st.results.shape === 'auto' &&
    st.results.orientation === 'fixed' &&
    !st.results.width &&
    st.opacity < 0 &&
    v.scale * 100 >= 9 &&
    v.scale * 100 < 32
  visit(s, (x, y, p, k, angle) => {
    counts[k]++
    const raw = !!p.raw
    const ms = p.raw?.data[p.index * RAW + 3]
    const inCut = ms !== undefined && cutTimes?.length === 2 && ms >= cutTimes[0] && ms <= cutTimes[1]
    const selected = st.highlight && samePick(s.selected, p)
    if (raw && seen) {
      const cell = Math.trunc(x / 3) + Math.trunc(y / 3) * stride
      const rank = inCut ? 2 : 1
      if (!selected && seen[cell] >= rank) return
      if (seen[cell] < rank) seen[cell] = rank
    }
    const color = inCut ? (dark ? '#ffb062' : '#c55312') : palette[k]
    const draw = (highlight: boolean) =>
      stamp(
        ctx,
        raw ? st.raw : st.results,
        raw || round,
        raw ? (s.layer ? 3 : 4) : radius,
        !raw && m.origin.points ? NaN : angle,
        x,
        y,
        color,
        dark,
        !raw && (st.marks || k === 3) ? k : -1,
        highlight,
      )
    if (selected) highlight = () => draw(true)
    if (!raw && compact && k !== 3 && !st.marks) return
    draw(false)
  })
  highlight?.()
  if (s.cut?.length) {
    const xy = s.cut.map((p) => screen(v, ...coords(s, p)))
    ctx.save()
    if (xy.length === 2) {
      ctx.beginPath()
      ctx.moveTo(...xy[0])
      ctx.lineTo(...xy[1])
      ctx.lineWidth = 3
      ctx.strokeStyle = palette[12]
      ctx.setLineDash([6, 3])
      ctx.stroke()
      ctx.setLineDash([])
    }
    xy.forEach(([x, y], i) => {
      ctx.beginPath()
      ctx.fillStyle = i ? '#ac3d29' : '#00775a'
      ctx.strokeStyle = '#fff'
      ctx.lineWidth = 2
      ctx.arc(x, y, 11, 0, 2 * Math.PI)
      ctx.fill()
      ctx.stroke()
      ctx.fillStyle = '#fff'
      ctx.font = 'bold 13px Inter'
      ctx.textAlign = 'center'
      ctx.fillText(i ? 'B' : 'A', x, y + 4.5)
    })
    ctx.restore()
  }
  scaleBar(ctx, v, dark)
  const legend = counts.flatMap((n, i) =>
    n
      ? [
          {
            key: i,
            label: labels[i],
            value: n,
            color: parseInt(palette[i].slice(1), 16),
            shape: effective(i >= 5 ? st.raw : st.results, i >= 5 || round),
            ratio: ((sym) => (sym.shape === 'ellipse' ? sym.height / (sym.width || 12) : 0.55))(
              i >= 5 ? st.raw : st.results,
            ),
          },
        ]
      : [],
  )
  const value = (start: number, end: number) => counts.slice(start, end).reduce((a, b) => a + b, 0)
  const info = [
    s.layer ? 'Výsledky vo výreze  ' + number(value(0, 5)) + ' / ' + number(s.points.length / PL) : '',
    s.showRaw ? 'Merania vo výreze  ' + number(value(5, 11)) + ' / ' + number(total) : '',
  ]
    .filter(Boolean)
    .join('   ·   ')
  return { legend, info, tunnelLabels }
}
export type Painted = ReturnType<typeof paint>
export function hits(s: Scene, x: number, y: number): Pick[] {
  const list: { dist: number; p: Pick }[] = []
  const { style: st, size, origin } = s.data
  const zone = st.zones && !origin.segmented ? size * s.view.scale : 0
  // Limit expensive shape and angle checks to the pointer's neighbourhood.
  // Include the diagonal of rotated squares, the border and the zone itself.
  const reach = (sym: SymbolStyle) => Math.SQRT2 * (Math.max(12, sym.width, sym.height) / 2 + sym.border + 1)
  const margin = Math.max(13, zone / 2, reach(st.raw), reach(st.results)) + 1
  const lo = world(s.view, x - margin, y + margin)
  const hi = world(s.view, x + margin, y - margin)
  visit(
    s,
    (a, b, p, _k, angle) => {
      if (s.cutMode && !p.raw) return
      const d = Math.hypot(x - a, y - b)
      const sym = p.raw ? st.raw : st.results
      const shape = effective(sym, !!p.raw || origin.segmented || origin.points)
      const w = sym.width ? sym.width / 2 : sym.shape === 'ellipse' ? 6 : 4
      const h = sym.shape === 'ellipse' ? sym.height / 2 : shape === 'ellipse' ? Math.max(1.5, w * 0.55) : w
      const rot =
        sym.orientation === 'fixed' || !Number.isFinite(angle) || (!p.raw && origin.points)
          ? 0
          : angle +
            (sym.orientation === 'across' ? Math.PI / 2 : 0) +
            (shape === 'triangle' || shape === 'diamond' || (shape === 'ellipse' && h > w) ? Math.PI / 2 : 0)
      const u = ((x - a) * Math.cos(rot) + (y - b) * Math.sin(rot)) / (w + sym.border + 1)
      const v = ((y - b) * Math.cos(rot) - (x - a) * Math.sin(rot)) / (h + sym.border + 1)
      const within =
        d <= 12 ||
        (shape === 'circle' || shape === 'ellipse'
          ? u * u + v * v <= 1
          : shape === 'diamond'
            ? Math.abs(u) + Math.abs(v) <= 1
            : shape === 'triangle'
              ? v <= 1 && 2 * Math.abs(u) <= 1 + v
              : Math.abs(u) <= 1 && Math.abs(v) <= 1)
      if (
        within ||
        (!p.raw && (origin.points ? d < zone / 2 : Math.abs(x - a) < zone / 2 && Math.abs(y - b) < zone / 2))
      )
        list.push({ dist: d, p })
    },
    [lo[0], lo[1], hi[0], hi[1]],
  )
  list.sort((a, b) => a.dist - b.dist || Number(!a.p.raw) - Number(!b.p.raw) || a.p.index - b.p.index)
  const d = list[0]?.dist
  return list.filter((item) => item.dist <= Math.max(d + 1, 7)).map((v) => v.p)
}
