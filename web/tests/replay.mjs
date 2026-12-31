// Feed the production command API directly. Python supplies the same generated
// inputs as the CLI suite and checks the contents of any returned workbooks.
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { makeRuntime } from '../src/runtime.mjs'

const engine = await WebAssembly.compile(readFileSync(new URL('../dist/measure.wasm', import.meta.url)))
const folder = process.argv[2]
const cases = JSON.parse(readFileSync(0, 'utf8'))
const answers = {}
let serial = 0

function stable(_key, value) {
  if (!value || Array.isArray(value) || typeof value !== 'object') return value
  return Object.fromEntries(Object.keys(value).sort().map((k) => [k, value[k]]))
}

for (const [name, task] of Object.entries(cases)) {
  const run = await makeRuntime(engine)
  const files = Object.fromEntries(
    Object.entries(task.files).map(([path, alias]) => [path, readFileSync(join(folder, alias))]),
  )
  const hash = createHash('sha256')
  const books = []
  const checks = {}
  function update(data) {
    hash.update(String(data.length) + ':').update(data)
  }
  async function send(query, inputs = {}) {
    const { cmd } = query
    checks[cmd] = (checks[cmd] || 0) + 1
    update(cmd)
    let reply
    try {
      reply = run(query, inputs)
    } catch (e) {
      // Only a recoverable input error can be part of an invalid test case.
      if (e.fatal || !e.message || !['preview', 'inspect', 'calculate', 'export'].includes(cmd)) throw e
      const key = cmd + 'Rejected'
      checks[key] = (checks[key] || 0) + 1
      update('rejected')
      return
    }
    const { result, chunks, outputs } = reply
    const prepared = result?.prepared
    // Reusing a validated calculation is an internal optimization.
    if (cmd === 'inspect') delete result.prepared
    update(JSON.stringify(result, stable))
    for (const chunk of chunks) update(Buffer.from(chunk))
    for (const file of outputs) {
      const buffer = Buffer.from(await file.arrayBuffer())
      if (buffer.subarray(0, 4).equals(Buffer.from('PK\x03\x04'))) {
        const path = 'result-' + serial++ + '.xlsx'
        writeFileSync(join(folder, path), buffer)
        books.push(path)
        update('xlsx')
      } else update(buffer)
    }
    return { result, prepared }
  }
  const { config } = task
  for (const path of Object.keys(files)) {
    if (/\.(csv|sqc)$/i.test(path) && path !== config.coverage?.grid_file_path) {
      await send({ cmd: 'preview', path }, files)
    }
  }
  const inspect = await send({ cmd: 'inspect', config, prepare: true }, files)
  const modes = task.protocolOnly ? [true] : config.coverage?.template_path ? [false, true] : [false]
  for (const protocol of modes) {
    const calculation = await send({ cmd: 'calculate', config, protocol, prepared: !!inspect?.prepared }, files)
    if (!calculation) continue
    for (const { id: index, size } of calculation.result.layers) {
      await send({ cmd: 'layer', index })
      for (const point of new Set([0, Math.floor(size / 2), size - 1])) {
        if (point >= 0 && point < size) await send({ cmd: 'detail', index, point })
      }
    }
    await send({ cmd: 'export' })
  }
  answers[name] = { checks, digest: hash.digest('hex'), ...(books.length && { books }) }
}
process.stdout.write(JSON.stringify(answers))
