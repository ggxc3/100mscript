// Content-addressed bundles contain only the public Freemap database. The
// archive index is tied to the same build as the worker and the application.
export type Index = { chunks: [string, number][]; tiles: Record<string, [number, number, number]> }
const name = '100mscript-freemap-v1'
const root = new URL('./atlas/', document.baseURI)
const url = (file: string) => new URL(file, root).href
let manifest: Promise<Index> | undefined

// On a first visit WebKit can deliver a truncated HTTP 200 response when
// the page and the installing worker request the same large JSON file.
// Prefer the worker's integrity-checked copy on retry. Do not block users
// whose browser has disabled service workers or cannot install the shell.
function waitForController() {
  const workers = navigator.serviceWorker
  if (!workers || workers.controller) return
  return new Promise<void>((resolve) => {
    const finish = () => {
      clearTimeout(timer)
      workers.removeEventListener('controllerchange', finish)
      resolve()
    }
    const timer = setTimeout(finish, 2000)
    workers.addEventListener('controllerchange', finish)
    if (workers.controller) finish()
  })
}

async function readIndex(): Promise<Index> {
  for (const cache of ['default', 'reload'] as const) {
    const r = await fetch(url('index.json'), { cache })
    if (!r.ok) throw Error('Mapa · HTTP ' + r.status)
    const m: Index | undefined = await r.json().catch(() => undefined)
    if (
      m?.tiles && Array.isArray(m.chunks) && m.chunks.length &&
      m.chunks.every((item) => Array.isArray(item) && /^[a-f0-9]{20}\.bin$/.test(item[0]) &&
        Number.isSafeInteger(item[1]) && item[1] > 0)
    ) return m
    if (cache === 'default') await waitForController()
  }
  throw Error('Zoznam častí mapy je neúplný. Skontrolujte pripojenie a skúste mapu otvoriť znova.')
}

export function atlasIndex() {
  return (manifest ??= readIndex().catch((e) => {
    manifest = undefined
    throw e
  }))
}
// Parsing the already installed index while the input is being opened saves
// a round trip on the first frame. This never fetches regional map files.
export function warmIndex() {
  if (navigator.serviceWorker?.controller) void atlasIndex().catch(() => {})
}

let generation = 0
export const mapGeneration = () => generation
const memory = new Map<string, Uint8Array>()
const busy = new Map<string, Promise<Uint8Array>>()
async function validate(bytes: Uint8Array<ArrayBuffer>, key: string, len: number) {
  if (bytes.length !== len) return false
  if (!globalThis.crypto?.subtle) return true
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))
  return key.startsWith(Array.from(hash.slice(0, 10), (b) => b.toString(16).padStart(2, '0')).join(''))
}
async function load(key: string, len: number, version: number) {
  const uri = url(key)
  let storage: Cache | undefined
  let repair = false
  try {
    storage = await globalThis.caches?.open(name)
    const cached = await storage?.match(uri)
    if (cached) {
      repair = true
      const data = new Uint8Array(await cached.arrayBuffer())
      if (await validate(data, key, len)) return data
      await storage?.delete(uri)
    }
  } catch {
    // Even accessing Cache Storage may be denied. Online viewing still works.
  }
  const resp = await fetch(uri, repair ? { cache: 'reload' } : undefined)
  if (!resp.ok) throw Error('Časť mapy · HTTP ' + resp.status)
  const bytes = new Uint8Array(await resp.arrayBuffer())
  if (!(await validate(bytes, key, len))) throw Error('Časť podkladu je neúplná.')
  if (storage && version === generation)
    await storage
      .put(uri, new Response(bytes, { headers: { 'Content-Type': 'application/octet-stream' } }))
      .catch(() => {})
  return bytes
}
export function bundle([key, size]: [string, number]) {
  const cached = memory.get(key)
  if (cached) {
    memory.delete(key)
    memory.set(key, cached)
    return Promise.resolve(cached)
  }
  const pending = busy.get(key)
  if (pending) return pending
  const version = generation
  const p = load(key, size, version)
    .then((data) => {
      if (version !== generation) return data
      if (memory.size >= 20) memory.delete(memory.keys().next().value!)
      memory.set(key, data)
      return data
    })
    .finally(() => {
      if (version === generation) busy.delete(key)
    })
  busy.set(key, p)
  return p
}
export async function saved() {
  const m = await atlasIndex()
  const keys = new Set((await (await caches.open(name)).keys()).map((q) => q.url))
  const parts = m.chunks.filter(([key]) => keys.has(url(key)))
  const size = (items: [string, number][]) => items.reduce((sum, [, n]) => sum + n, 0)
  return { bytes: size(parts), total: size(m.chunks), done: parts.length === m.chunks.length, count: parts.length }
}
export async function storeMap(progress: (percent: number) => void, cancel: AbortSignal) {
  const m = await atlasIndex()
  const cache = await caches.open(name)
  let next = 0,
    done = 0,
    failed = false
  async function part() {
    try {
      while (!failed && next < m.chunks.length) {
        cancel.throwIfAborted()
        const chunk = m.chunks[next++]
        const data = await bundle(chunk)
        if (!(await cache.match(url(chunk[0])))) await cache.put(url(chunk[0]), new Response(new Uint8Array(data)))
        progress((++done / m.chunks.length) * 100)
      }
    } catch (e) {
      failed = true
      throw e
    }
  }
  const jobs = await Promise.allSettled(Array.from({ length: 4 }, part))
  for (const job of jobs) if (job.status === 'rejected') throw job.reason
  if (!(await saved()).done)
    throw Error('Prehliadač neuložil všetky časti mapy. Skontrolujte voľný priestor a skúste znova.')
}
export async function dropMap() {
  generation++
  memory.clear()
  busy.clear()
  return caches.delete(name)
}
