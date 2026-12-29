import { inflateSync } from 'fflate'
import { atlasIndex, bundle } from './cache'
import type { Index } from './cache'
import { bounds, screen } from './data'
import type { View, Box } from './data'

// Indices follow src/desktop/map/basemap/format.rs. Local paths are kept in
// tile metres to retain sub-metre precision even at very high zoom.
const kind =
  'Park Lake River Border Street Local Rail Road Main Motorway City Town Village Suburb Field Meadow Wood Urban Industry Sport Building Stream Service Footway Track District Landmark Transit Rock Wetland Orchard Cemetery Parking Protected County Municipality Bridge Cycleway SkiLift Power Contour100 Contour50 Contour10 HikeRed HikeBlue HikeGreen HikeYellow Bike Peak Saddle Spring Tower Halt Church Viewpoint Address Locality Tree Tunnel'.split(
    ' ',
  )
const side = [131072, 16384, 4096, 2048, 4096, 32768, 32768, 32768, 131072]
const points: Record<string, [number, number]> = {
  City: [0, 0],
  Town: [1, 0.003],
  Village: [2, 0.021],
  Suburb: [3, 0.06],
  District: [4, 0.17],
  Peak: [5, 0.032],
  Saddle: [6, 0.08],
  Church: [7, 0.25],
  Viewpoint: [7, 0.25],
  Locality: [7, 0.3],
  Landmark: [8, 0.38],
  Halt: [9, 0.5],
  Tower: [9, 0.5],
  Spring: [9, 0.5],
  Transit: [10, 0.65],
  Address: [12, 2.2],
  Tree: [13, 1.6],
}
const land: Record<string, string> = {
  Field: 'f2edd8 29302a',
  Urban: 'edece7 273238',
  Industry: 'e4e1e9 343342',
  Meadow: 'dfeccf 2a4034',
  Wood: 'bcdcbf 214335',
  Orchard: 'c4dda6 365335',
  Park: 'c9e7bc 2f5138',
  Cemetery: 'bbcebd 3e5645',
  Wetland: 'afd6ce 234b49',
  Rock: 'd9d6cb 434646',
  Parking: 'e2dfd8 35444b',
  Sport: 'afdbbe 396451',
  Lake: 'a6d7ef 1d4665',
  Building: 'dad1c4 45535e',
}
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v))
type Ink = [name: string, width: number, fill: string, edge?: string, dash?: number[]]
function inks(s: number): Ink[] {
  const street = clamp(s * 4.8, 1.05, 14),
    route = clamp(s * 7.5, 1.35, 18)
  const face = 'fffffe 586673',
    edge = 'c6c8c0 1c252c',
    water = '8bc9e9 396b90',
    d = s > 0.42 ? [4, 3.5] : []
  return [
    ['Contour10', 0.65, '96764945 ccad7c45'],
    ['Contour50', 0.8, '96764964 ccad7c64'],
    ['Contour100', 1.05, '8868397a e7be867a'],
    ['Protected', 1.4, '4d965ea8 8dd397a8', undefined, [8, 4]],
    ['Municipality', 0.9, '92899bb2 bfb1ccb2', undefined, [8, 4]],
    ['County', 1.2, '9a829c b59dbd', undefined, [8, 4]],
    ['Stream', clamp(s * 1.6, 1, 4), water],
    ['River', clamp(s * 8, 1.4, 11), water],
    ['Border', 1.8, '96899d 968ba1'],
    ['Power', 0.9, '7d827799 a2ada099'],
    ['SkiLift', 1.4, '766f79 c3bbc5'],
    ['Bridge', Math.min(street + 2.5, 9), '9f9e98 879293'],
    ['Cycleway', clamp(s * 2.1, 1, 3.6), '67a8a0 76beb5'],
    ['Track', clamp(s * 2, 0.8, 3), 'c2b599 827459', undefined, d],
    ['Footway', clamp(s * 1.35, 1, 3), 'c6aa8a 8d7964', undefined, d],
    ['Service', clamp(s * 3, 1.2, 8), face, edge],
    ['Street', street, face, edge],
    ['Local', street + 0.6, face, edge],
    ['Rail', clamp(s * 1.4, 1.4, 4), '938e9a a39cb3'],
    ['Road', route, 'fff9df 706c5d', 'e2cd9e 4e4b45'],
    ['Main', route + 0.55, 'ffe6aa 977446', 'dbb379 624725'],
    ['Motorway', route + 1.25, 'ffc28e ab644a', 'e59463 703b29'],
    ['Tunnel', clamp(s * 2.4, 1.4, 3.5), '847787 c8b4cf', undefined, [6, 3]],
    ['Bike', 1.6, '6880ac 91b3da', undefined, [2, 4]],
    ['HikeRed', 1.65, 'd6544d f18a7e', undefined, [6, 3]],
    ['HikeBlue', 1.65, '4278bb 80b6f3', undefined, [6, 3]],
    ['HikeGreen', 1.65, '38855d 67bf89', undefined, [6, 3]],
    ['HikeYellow', 1.65, 'e1ad27 f2cb60', undefined, [6, 3]],
  ]
}
type Address = { z: number; x: number; y: number; id: string }
type Label = { x: number; y: number; name: string; type: string; length: number }
type ShapeTile = Address & { paths: Record<string, Path2D>; labels: Label[] }
type Raster = Address & { image: HTMLCanvasElement }
type Tile = ShapeTile | Raster
export type Backdrop = { tiles: Tile[]; incomplete: boolean }
const decoder = new TextDecoder()
function decode(key: Address, bytes: Uint8Array): ShapeTile {
  const { z, x, y } = key
  const paths: Record<string, Path2D> = {},
    labels: Label[] = []
  const units = z === 4 ? 4096 : 8192,
    unit = side[z] / units
  let i = 0
  const u16 = () => bytes[i++] | (bytes[i++] << 8)
  const delta = () => {
    let n = 0
    for (let shift = 0; shift <= 14; shift += 7) {
      const b = bytes[i++]
      n |= (b & 127) << shift
      if (!(b & 128)) return (n >>> 1) ^ -(n & 1)
    }
    throw Error('Neplatná súradnica podkladu.')
  }
  while (i < bytes.length) {
    const type = kind[bytes[i++]],
      size = bytes[i++],
      len = u16()
    if (!type || !len || i + size + 2 + len * 2 > bytes.length) throw Error('Neplatná geometria podkladu.')
    const name = size ? decoder.decode(bytes.subarray(i, i + size)) : ''
    i += size
    let a = u16(),
      b = u16()
    const dot = points[type],
      path = dot ? null : (paths[type] ??= new Path2D())
    const startX = a,
      startY = b
    let mx = a,
      my = b
    for (let j = 0; j < len; j++) {
      if (j) {
        a += delta()
        b += delta()
      }
      if (a < 0 || b < 0 || a > units || b > units) throw Error('Bod mimo dlaždice.')
      if (path) {
        if (!j) path.moveTo(a * unit, -b * unit)
        else path.lineTo(a * unit, -b * unit)
      }
      if (j === Math.floor(len / 2)) {
        mx = a
        my = b
      }
    }
    if (path && land[type]) path.closePath()
    if (dot || (name && !land[type])) {
      labels.push({
        type,
        x: x * side[z] + mx * unit,
        y: y * side[z] + my * unit,
        name,
        length: Math.hypot(a - startX, b - startY) * unit,
      })
    }
  }
  return { ...key, paths, labels }
}
const ink = (spec: string, dark: boolean) => '#' + spec.split(' ')[dark ? 1 : 0]
function texture(key: Address, bytes: Uint8Array, dark: boolean): Raster {
  const n = [64, 256, 1024, 512][key.z - 5]
  if (bytes.length !== n * n) throw Error('Neplatný reliéf mapy.')
  const image = document.createElement('canvas')
  image.width = image.height = n
  const ctx = image.getContext('2d')!,
    out = ctx.createImageData(n, n),
    d = out.data
  const palette = ['Urban', 'Wood', 'Lake'].map((k) => parseInt(ink(land[k], dark).slice(1), 16))
  for (let i = 0; i < bytes.length; i++) {
    const v = bytes[i],
      o = i * 4
    if (key.z === 8) {
      const rgb = palette[v >> 6]
      d[o] = rgb >> 16
      d[o + 1] = (rgb >> 8) & 255
      d[o + 2] = rgb & 255
      d[o + 3] = ((v & 63) * 255) / 63
    } else {
      d[o] = v < 16 ? 28 : 248
      d[o + 1] = v < 16 ? 45 : 255
      d[o + 2] = v < 16 ? 55 : 255
      d[o + 3] = Math.abs(v - 16) * 6
    }
  }
  ctx.putImageData(out, 0, 0)
  return { ...key, image }
}
const tiles = new Map<string, Tile>()
const pending = new Map<string, Promise<Tile>>()
async function tile(key: Address, index: Index, dark: boolean) {
  const k = key.id + (key.z === 8 && dark ? 'd' : '')
  const hit = tiles.get(k)
  if (hit) {
    tiles.delete(k)
    tiles.set(k, hit)
    return hit
  }
  const job = pending.get(k)
  if (job) return job
  const [part, start, n] = index.tiles[key.id]
  const p = bundle(index.chunks[part])
    .then((buf) => {
      const f = inflateSync(buf.subarray(start, start + n))
      const result = key.z >= 5 ? texture(key, f, dark) : decode(key, f)
      if (tiles.size >= 100) tiles.delete(tiles.keys().next().value!)
      tiles.set(k, result)
      return result
    })
    .finally(() => pending.delete(k))
  pending.set(k, p)
  return p
}
function addresses([x, y, X, Y]: Box, s: number, index: Index) {
  const z = s < 0.0105 ? [0, 8] : s < 0.065 ? [1] : s < 0.22 ? [2] : s < 0.32 ? [2, 3] : [2, 3, 4]
  z.push(s < 0.006 ? 5 : s < 0.026 ? 6 : 7)
  const list: Address[] = []
  for (const level of z) {
    const sideM = side[level],
      floor = (m: number) => Math.floor(m / sideM)
    for (let i = floor(Math.max(-655000, x)); i <= floor(Math.min(-95000, X)); i++) {
      for (let j = floor(Math.max(-1403000, y)); j <= floor(Math.min(-1082000, Y)); j++) {
        const id = level + '/' + i + '/' + j
        if (index.tiles[id]) list.push({ z: level, x: i, y: j, id })
      }
    }
  }
  return list
}
export async function backdrop(v: View, dark: boolean): Promise<Backdrop> {
  try {
    const index = await atlasIndex()
    const list = addresses(bounds(v), v.scale, index)
    const settled = await Promise.allSettled(list.map((key) => tile(key, index, dark)))
    return {
      tiles: settled.flatMap((r) => (r.status === 'fulfilled' ? [r.value] : [])),
      incomplete: settled.some((r) => r.status === 'rejected'),
    }
  } catch {
    return { tiles: [], incomplete: true }
  }
}
function names(ctx: CanvasRenderingContext2D, v: View, labels: Label[], dark: boolean, reserved: Box[]) {
  const used = new Set<number>(),
    seen = new Set<string>()
  const reserve = (box: Box, check = true) => {
    const x = Math.floor(box[0] / 12),
      X = Math.ceil(box[2] / 12),
      y = Math.floor(box[1] / 12),
      Y = Math.ceil(box[3] / 12)
    if (check) for (let i = x; i < X; i++) for (let j = y; j < Y; j++) if (used.has(j * 65536 + i)) return false
    for (let i = x; i < X; i++) for (let j = y; j < Y; j++) used.add(j * 65536 + i)
    return true
  }
  for (const b of reserved) reserve(b, false)
  const queue = Array.from({ length: 14 }, () => [] as Label[])
  for (const l of labels) {
    const dot = points[l.type]
    if (dot) {
      if (v.scale >= dot[1]) queue[dot[0]].push(l)
      continue
    }
    const major = ['Main', 'Motorway', 'Road', 'River'].includes(l.type)
    if (v.scale < (major ? 0.016 : l.type === 'Contour100' ? 0.105 : 0.27) || l.length * v.scale < 35) continue
    queue[major ? 5 : l.type === 'Local' ? 6 : l.type === 'Street' ? 8 : l.type === 'Contour100' ? 11 : 9].push(l)
  }
  ctx.save()
  ctx.lineJoin = 'round'
  ctx.textBaseline = 'middle'
  ctx.textAlign = 'center'
  for (const [rank, list] of queue.entries()) {
    const size = [15, 14, 13, 12, 12, 11.5, 11.5, 11.5, 11, 11, 11, 10.5, 10, 10][rank]
    ctx.font = (rank <= 2 ? '650' : '500') + ' ' + size + 'px Inter, sans-serif'
    for (const l of list) {
      const [x, y] = screen(v, l.x, l.y)
      if (x < 0 || y < 0 || x > v.width || y > v.height) continue
      if (l.type === 'Tree' || !l.name) {
        if (!['Tree', 'Spring', 'Viewpoint', 'Transit', 'Church', 'Landmark', 'Tower', 'Halt'].includes(l.type))
          continue
        ctx.fillStyle = ink(l.type === 'Tree' ? '7baa73 83b890' : '846589 e6c3e8', dark)
        ctx.beginPath()
        ctx.arc(x, y, l.type === 'Tree' ? 2.4 : 2.9, 0, 2 * Math.PI)
        ctx.fill()
        continue
      }
      const key = l.type + ' ' + l.name + ' ' + Math.round(x / 380) + ' ' + Math.round(y / 240)
      if (seen.has(key)) continue
      const w = ctx.measureText(l.name).width
      if (w > Math.min(390, v.width - 8) || !reserve([x - w / 2 - 3, y - size / 2, x + w / 2 + 3, y + size / 2]))
        continue
      seen.add(key)
      ctx.fillStyle = ink(
        ['River', 'Stream', 'Spring'].includes(l.type)
          ? '176089 a7daf7'
          : ['Peak', 'Saddle', 'Contour100'].includes(l.type)
            ? '77532e e8c490'
            : ['Church', 'Landmark', 'Tower'].includes(l.type)
              ? '784c7c ecc5f1'
              : rank < 3
                ? '303d3a eaf0f4'
                : '525e5b d1dadf',
        dark,
      )
      ctx.strokeStyle = dark ? '#182829ed' : '#fffef9dc'
      ctx.lineWidth = rank <= 3 ? 3.5 : 2.7
      ctx.strokeText(l.name, x, y)
      ctx.fillText(l.name, x, y)
    }
  }
  ctx.restore()
}
export function paintBase(
  ctx: CanvasRenderingContext2D,
  v: View,
  base: Backdrop,
  dark: boolean,
  labels: boolean,
  reserved: Box[] = [],
) {
  ctx.save()
  ctx.fillStyle = dark ? '#202c2e' : '#f6f5ee'
  ctx.fillRect(0, 0, v.width, v.height)
  const shapes = base.tiles.filter((t): t is ShapeTile => 'paths' in t)
  const raster = base.tiles.filter((t): t is Raster => 'image' in t).sort((a, b) => b.z - a.z)
  ctx.lineCap = ctx.lineJoin = 'round'
  const draw = (name: string, fill: string, width = 0, dash: number[] = []) => {
    ctx.setLineDash(dash.map((d) => d / v.scale))
    if (width) {
      ctx.lineWidth = width / v.scale
      ctx.strokeStyle = ink(fill, dark)
    } else ctx.fillStyle = ink(fill, dark)
    for (const t of shapes) {
      const path = t.paths[name]
      if (!path) continue
      const [x, y] = screen(v, t.x * side[t.z], t.y * side[t.z])
      ctx.save()
      ctx.translate(x, y)
      ctx.scale(v.scale, v.scale)
      if (width) ctx.stroke(path)
      else ctx.fill(path)
      ctx.restore()
    }
  }
  for (const [name, fill] of Object.entries(land)) {
    draw(name, fill)
    if (name === 'Building' && v.scale >= 0.65) draw(name, 'bfb5aa 607079', 0.85)
  }
  for (const t of raster) {
    const d = side[t.z],
      p = d * v.scale
    const [x, y] = screen(v, t.x * d, (t.y + 1) * d)
    ctx.drawImage(t.image, x, y, p + 0.2, p + 0.2)
  }
  for (const [name, width, color, edge, dash] of inks(v.scale)) {
    if (name === 'Rail' && v.scale < 0.003) continue
    if (edge) draw(name, edge, width + (v.scale < 0.08 ? 0.8 : 1.8))
    draw(name, color, width, dash)
    if (name === 'Rail' && v.scale >= 0.15) draw(name, 'fffefa 433e51', width * 0.55, [6, 4])
  }
  ctx.restore()
  if (labels)
    names(
      ctx,
      v,
      shapes.flatMap((s) => s.labels),
      dark,
      reserved,
    )
}
