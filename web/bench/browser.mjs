// This entry is bundled only inside the local benchmark page, never in dist.
import { Engine, prepare } from '../src/compute.ts'
import { unzipSync } from 'fflate'

async function checksum(blob, protocol) {
  let buffer = await blob.arrayBuffer()
  if (protocol) {
    const parts = unzipSync(new Uint8Array(buffer))
    buffer = await new Blob(
      Object.keys(parts)
        .sort()
        .flatMap((k) => [k, parts[k]]),
    ).arrayBuffer()
  }
  return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', buffer)))
}

const reader = new Engine()
export async function load() {
  const start = performance.now()
  await prepare()
  return performance.now() - start
}
export async function run({ config, paths, protocol, all, reuse = true }) {
  const files = Array.from(document.querySelector('input').files)
  const inputs = Object.fromEntries(all.map((name, i) => [name, files[i]]))
  if (!all.every((name) => inputs[name]?.name === name.split('/').pop())) throw Error('Missing benchmark input')
  const calc = new Engine()
  try {
    const start = performance.now()
    for (const path of paths) await reader.request({ cmd: 'preview', path }, { [path]: inputs[path] })
    const first = performance.now()
    const { result: review } = await calc.request({ cmd: 'inspect', config, prepare: reuse }, inputs)
    if (review.blocked) throw Error(review.blocked)
    if (!reuse && review.prepared) throw Error('Uncached benchmark unexpectedly prepared its inputs')
    const second = performance.now()
    const {
      result: { summary, layers },
    } = await calc.request({ cmd: 'calculate', protocol, config, prepared: review.prepared }, inputs)
    const third = performance.now()
    const { outputs, memoryBytes } = await calc.request({ cmd: 'export' })
    const end = performance.now()
    return {
      times: [first - start, second - first, third - second, end - third, end - start],
      ...(memoryBytes && { memoryBytes }),
      read: review.read,
      assignments: review.assignments,
      zones: summary.exported_zones,
      rows: summary.exported_rows,
      markers: layers.reduce((a, l) => a + l.size, 0),
      files: await Promise.all(outputs.map((b) => checksum(b, protocol))),
    }
  } finally {
    calc.stop()
  }
}
