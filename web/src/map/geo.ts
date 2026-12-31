import { panel, scratch } from '../panel'
import { RAW, pickedTime } from './data'
import type { Camera, FixedPick, Pick, Box, View, Shape, XY } from './data'
import type { Pass } from './tunnels'

export function fit(box: Box, width: number, height: number, pad: number): Camera {
  return scratch(24, (api, ptr) => {
    api.panel_fit(...box, width, height, pad, ptr, 3)
    const [x, y, scale] = new Float64Array(api.memory.buffer, ptr, 3)
    return { x, y, scale }
  })
}
export function zoomed(v: View, dx: number, dy: number, by: number): View {
  return scratch(24, (api, ptr) => {
    api.panel_zoom(v.x, v.y, v.scale, dx, dy, by, ptr, 3)
    const [x, y, scale] = new Float64Array(api.memory.buffer, ptr, 3)
    return { ...v, x, y, scale }
  })
}
export const shapes = { auto: 4, circle: 0, ellipse: 1, diamond: 2, triangle: 3, square: 4 }
export function rotation(angle: number, across: boolean, shape: Shape, w: number, h: number) {
  const vertical = shape === 'triangle' || shape === 'diamond' || (shape === 'ellipse' && h > w)
  return panel().panel_rotation(angle, +across, +vertical)
}

export function timeOptions(list: Pick[], previous?: number): FixedPick[] {
  const fixes = list.filter((p): p is FixedPick => !!p.raw)
  const n = fixes.length
  if (!n) return []
  return scratch(n * 12, (api, ptr) => {
    const times = new Float64Array(api.memory.buffer, ptr, n)
    for (let i = 0; i < n; i++) times[i] = pickedTime(fixes[i])
    const offset = ptr + 8 * n
    const count = api.panel_choices(ptr, n, previous ?? NaN, offset, n)
    return Array.from(new Uint32Array(api.memory.buffer, offset, count), (i) => fixes[i])
  })
}

// Keep one set of last observations per source and tube. A pass can span
// chunks, but never files, even when the network and timestamps match.
export function scanPortals(
  path: XY[], raw: FixedPick['raw'], net: number | null, passes: Pass[],
) {
  if (path.length < 2 || !raw.data.length) return
  const rows = Math.floor(raw.data.length / RAW)
  const batch = Math.min(4096, rows)
  const capacity = 8 + batch * RAW
  scratch(8 * (capacity + batch), (api, ptr) => {
    const out = ptr + 8 * capacity
    const handle = api.panel_passage_open()
    new Float64Array(api.memory.buffer, ptr, 8).set([
      ...path[0], ...path[1], ...path.at(-1)!, ...path.at(-2)!,
    ])
    for (let i = 0; i < rows; i += batch) {
      const slice = raw.data.subarray(i * RAW, (i + batch) * RAW)
      new Float64Array(api.memory.buffer, ptr + 64, slice.length).set(slice)
      const n = api.panel_passages(handle, ptr, 8 + slice.length, i, net ?? NaN, out, batch * 2)
      const indices = new Uint32Array(api.memory.buffer, out, 2 * n)
      for (let j = 0; j < indices.length; j += 2)
        passes.push([{ raw, index: indices[j] }, { raw, index: indices[j + 1] }])
    }
    api.panel_passage_close(handle)
  })
}
