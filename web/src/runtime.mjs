import { localFiles } from './wasi.mjs'

const utf8 = new TextEncoder()
const decoder = new TextDecoder()

/** Also used by the headless parity tests. Modules are shared, instances are not. */
export async function makeRuntime(module, progress = () => {}) {
  let response, memory, chunks, panic
  const files = localFiles((text) => {
    panic = (panic + text).slice(-4096)
  })
  const instance = await WebAssembly.instantiate(module, {
    wasi_snapshot_preview1: files.wasi,
    browser: {
      receive(kind, pointer, size) {
        const bytes = new Uint8Array(memory.buffer, pointer >>> 0, size >>> 0)
        if (kind === 2) chunks.push(bytes.slice().buffer)
        else {
          const message = JSON.parse(decoder.decode(bytes))
          if (kind === 1) progress(message)
          else response = message
        }
      },
    },
  })
  memory = instance.exports.memory
  files.bind(memory)
  instance.exports._initialize?.()
  return function call(query, inputs = {}) {
    chunks = []
    response = null
    panic = ''
    for (const [path, file] of Object.entries(inputs)) files.mount(path, file)
    const payload = utf8.encode(JSON.stringify(query))
    try {
      const ptr = instance.exports.request(payload.byteLength)
      new Uint8Array(memory.buffer, ptr >>> 0, payload.length).set(payload)
      instance.exports.execute()
      if (!response) throw new Error('Spracovanie sa skončilo bez výsledku.')
    } catch (e) {
      const why = panic.trim() || e.message
      const msg = /allocat|memory|stack|unreachable/i.test(why)
        ? 'Výpočet sa nepodarilo dokončiť. Pri veľkom zázname skúste spracovať menej súborov naraz. '
        : ''
      throw Object.assign(new Error(msg + why), { fatal: true })
    } finally {
      files.clear('maps/')
      files.retain(new Set())
    }
    if (response.error) throw new Error(response.error)
    const result = response.ok
    const outputs = (result?.files || []).map((name) => files.take(name))
    return { result, chunks, outputs }
  }
}
