const encoder = new TextEncoder()
const decoder = new TextDecoder()

function key(path) {
  const parts = path.split('/').filter((s) => s && s !== '.')
  if (!parts.length || parts.some((s) => s === '..' || s.includes('\0')))
    throw new Error('Neplatný názov vstupu.')
  return parts.join('/')
}

// The worker owns a single Blood instance. Inputs are read-only File handles
// for the duration of one call. No filesystem emulation or network access.
export async function makeRuntime(module, progress = () => {}) {
  let response, chunks, inputs, outputs
  const bytes = (p, n) => new Uint8Array(api.memory.buffer, p >>> 0, Number(n))
  const path = (p, n) => key(decoder.decode(bytes(p, n)))
  const input = (p, n) => inputs.get(path(p, n))
  const env = {
    host_emit(kind, p, n) {
      const packet = JSON.parse(decoder.decode(bytes(p, n)))
      if (kind === 1) progress(packet)
      else response = packet
    },
    host_points(p, n) {
      chunks.push(bytes(p, Number(n) * 8).slice().buffer)
    },
    host_size(p, n) {
      const f = input(p, n)
      return BigInt(f?.size ?? f?.byteLength ?? -1)
    },
    host_modified(p, n) {
      return BigInt(input(p, n)?.lastModified ?? 0)
    },
    host_read(p, n, offset, dst, size) {
      const file = input(p, n)
      if (!file) return 0
      const start = Number(offset)
      const end = start + Number(size)
      const buf = file instanceof Uint8Array
        ? file.subarray(start, end)
        : new Uint8Array(new FileReaderSync().readAsArrayBuffer(file.slice(start, end)))
      if (buf.byteLength !== Number(size)) return 0
      bytes(dst, size).set(buf)
      return 1
    },
    host_write(p, n, data, size) {
      const k = path(p, n)
      if (!k.startsWith('out/')) throw new Error('Neplatný výstupný priečinok.')
      outputs.set(k, new Blob([bytes(data, size)]))
    },
  }
  const { exports: api } = await WebAssembly.instantiate(module, { env })
  api.__wasm_call_ctors()
  const id = api.engine_create()
  return function call(query, mounted = {}) {
    chunks = []
    response = null
    outputs = new Map()
    inputs = new Map(Object.entries(mounted).map(([name, value]) => [key(name), value]))
    const payload = encoder.encode(JSON.stringify(query))
    try {
      const ptr = api.blood_alloc(payload.length, 16) >>> 0
      if (!ptr) throw new Error('Nedostatok pamäte pri spracovaní údajov.')
      bytes(ptr, payload.length).set(payload)
      api.engine_execute(id, ptr, payload.length)
      api.blood_free(ptr, payload.length)
      if (!response) throw new Error('Spracovanie sa skončilo bez výsledku.')
    } catch (e) {
      const why = e.message
      const msg = /allocat|memory|stack|unreachable/i.test(why)
        ? 'Výpočet sa nepodarilo dokončiť. Pri veľkom zázname skúste spracovať menej súborov naraz. '
        : ''
      throw Object.assign(new Error(msg + why), { fatal: true })
    } finally {
      inputs.clear()
    }
    if (response.error) throw Object.assign(new Error(response.error), { input: response.input })
    const result = response.ok
    const saved = (result?.files || []).map((name) => {
      const file = outputs.get(key(name))
      if (!file) throw new Error('Chýba pripravený súbor ' + name)
      return file
    })
    outputs.clear()
    return { result, chunks, outputs: saved }
  }
}
