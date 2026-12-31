import { panel } from '../panel'
import { scanPortals } from './geo'
import type { Box, XY, View, Raw, FixedPick } from './data'
import { screen, pickedTime, bounds } from './data'
export type Tunnel = { name: string; path: XY[]; box: Box; size: number }
export type Pass = [FixedPick, FixedPick]
let db: Promise<Tunnel[]> | undefined
export function tunnels(): Promise<Tunnel[]> {
  return (db ??= fetch('./tunely.json')
    .then(async (resp) => {
      if (!resp.ok) throw Error('Nepodarilo sa načítať tunely.')
      const { tunnels }: { tunnels: Tunnel[] } = await resp.json()
      for (const t of tunnels) {
        const x = t.path.map((p) => p[0]),
          y = t.path.map((p) => p[1])
        t.box = [Math.min(...x), Math.min(...y), Math.max(...x), Math.max(...y)]
        t.size = Math.max(t.box[2] - t.box[0], t.box[3] - t.box[1])
      }
      return tunnels.sort((a, b) => b.size - a.size)
    })
    .catch((e) => {
      db = undefined
      throw e
    }))
}
function same(a: Tunnel, b: Tunnel) {
  if (a.name !== b.name) return false
  return !!panel().panel_same_tunnel(
    ...a.path[0], ...a.path.at(-1)!, ...b.path[0], ...b.path.at(-1)!, a.size, b.size,
  )
}
const intersects = (a: Box, b: Box) => a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
export function visible(tubes: Tunnel[], view: View) {
  const area = bounds(view)
  return tubes.filter((t) => t.size * view.scale >= 9 && intersects(area, t.box))
}
// Match the desktop suggestion exactly. A missing fix is never interpolated.
// A measurement from the same network outside either portal breaks a pair.
export function passages(tunnel: Tunnel, tubes: Tunnel[], sources: Raw[], net: number | null) {
  const passes: Pass[] = []
  for (const tube of tubes) {
    if (!same(tube, tunnel)) continue
    for (const raw of sources) scanPortals(tube.path, raw, net, passes)
  }
  passes.sort((a, b) => pickedTime(a[0]) - pickedTime(b[0]) || pickedTime(a[1]) - pickedTime(b[1]))
  return passes.filter(
    (p, i) =>
      !i || pickedTime(p[0]) !== pickedTime(passes[i - 1][0]) || pickedTime(p[1]) !== pickedTime(passes[i - 1][1]),
  )
}
export function hitTube(tubes: Tunnel[], v: View, x: number, y: number) {
  let nearest: Tunnel | undefined,
    limit = 8
  for (const tube of visible(tubes, v)) {
    let [a, b] = screen(v, ...tube.path[0])
    for (let i = 1; i < tube.path.length; i++) {
      const [u, w] = screen(v, ...tube.path[i]),
        dx = u - a,
        dy = w - b
      const d = panel().panel_line_distance(x - a, y - b, dx, dy)
      if (d < limit) {
        nearest = tube
        limit = d
      }
      a = u
      b = w
    }
  }
  return nearest
}
export type LabelledTube = { box: Box; tunnel: Tunnel }
export function paintTunnels(
  ctx: CanvasRenderingContext2D,
  v: View,
  tubes: Tunnel[],
  color: string,
  dark: boolean,
) {
  const labels: LabelledTube[] = []
  ctx.save()
  ctx.strokeStyle = color
  ctx.fillStyle = dark ? '#151b20' : '#fff'
  ctx.font = '600 12px Inter, sans-serif'
  ctx.lineWidth = 2.3
  ctx.lineJoin = 'round'
  for (const t of visible(tubes, v)) {
    const path = t.path.map(([a, b]) => screen(v, a, b))
    ctx.beginPath()
    ctx.setLineDash([6, 3])
    path.forEach(([x, y], i) => {
      if (!i) ctx.moveTo(x, y)
      else ctx.lineTo(x, y)
    })
    ctx.stroke()
    ctx.setLineDash([])
    for (const [x, y] of [path[0], path.at(-1)!]) {
      ctx.beginPath()
      ctx.arc(x, y, 4.3, 0, Math.PI * 2)
      ctx.fill()
      ctx.stroke()
    }
    if (t.size * v.scale < 48) continue
    const [x, y] = path[Math.floor(path.length / 2)]
    const w = ctx.measureText(t.name).width + 14
    for (const delta of [-35, 19, -61, 47]) {
      const box: Box = [x - w / 2, y + delta, x + w / 2, y + delta + 22]
      if (
        box[0] < 6 ||
        box[1] < 16 ||
        box[2] > v.width - 6 ||
        box[3] > v.height - 25 ||
        labels.some((l) => intersects(l.box, box))
      )
        continue
      labels.push({ box, tunnel: t })
      ctx.beginPath()
      ctx.roundRect(box[0], box[1], w, 22, 5)
      ctx.fill()
      ctx.save()
      ctx.fillStyle = color
      ctx.fillText(t.name, box[0] + 7, box[1] + 15)
      ctx.restore()
      break
    }
  }
  ctx.restore()
  return labels
}
