// Only the public application files listed in the manifest are intercepted.
// Existing windows keep their own JS, worker, Wasm, fonts and map index until
// the user reloads them. The large, content-addressed tiles have a separate cache.
const name = '100mscript-shell-__BUILD__'
const prefix = '100mscript-shell-'
const revision = name.slice(prefix.length)
const home = self.registration.scope
const index = new URL('./index.html', home).href
const assets = new Map(
  __FILES__.map(([path, integrity]) => [
    path === 'index.html' ? home : new URL('./' + path, home).href,
    integrity,
  ]),
)

self.addEventListener('install', (event) => {
  const requests = Array.from(assets, ([url, integrity]) => new Request(url, { integrity, cache: 'no-cache' }))
  event.waitUntil((async () => {
    const existed = await caches.has(name)
    const cache = await caches.open(name)
    try {
      await cache.addAll(requests)
      // A rollout can briefly serve the old HTML even after the JS is live.
      // Sites can insert a challenge script so verify the marker instead of SRI.
      const doc = await cache.match(home)
      if (!doc || !(await doc.text()).includes('data-build="' + revision + '"')) throw Error('Mixed versions')
    } catch (error) {
      if (!existed) await caches.delete(name)
      throw error
    }
    // Older pages cannot send an activation command. Take over request routing
    // immediately but never navigate any window from the service worker.
    await self.skipWaiting()
  })())
})

// Persist only opaque window IDs and public cache names, never file paths,
// application state or measurements. The browser may stop a worker at any time.
const routesKey = new URL('./.window-versions', home).href
const readRoutes = async (cacheName) => {
  const response = await caches.match(routesKey, { cacheName })
  return response ? response.json() : {}
}
let routes
const versions = () => (routes ??= readRoutes(name))
const windows = () => self.clients.matchAll({ type: 'window', includeUncontrolled: true })
const persist = async (table) => (await caches.open(name)).put(routesKey, new Response(JSON.stringify(table)))

async function prune(table) {
  const live = new Set((await windows()).map((client) => client.id))
  const old = new Set()
  for (const [id, key] of Object.entries(table)) {
    if (live.has(id)) old.add(key)
    else delete table[id]
  }
  await persist(table)
  return old
}
self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    const older = (await caches.keys()).filter((key) => key.startsWith(prefix) && key !== name)
    const previous = older.at(-1)
    const table = {}
    if (previous) {
      const prior = await readRoutes(previous)
      for (const client of await windows()) {
        if (!client.url.startsWith(home)) continue
        table[client.id] = older.includes(prior[client.id]) ? prior[client.id] : previous
      }
    }
    routes = Promise.resolve(table)
    const keep = await prune(table)
    await self.clients.claim()
    for (const key of older) if (!keep.has(key)) await caches.delete(key)
  })())
})

let updating = Promise.resolve()
self.addEventListener('message', (event) => {
  const tab = event.source
  if (event.data?.type !== '100mscript:version' || tab?.type !== 'window' || !tab.url.startsWith(home)) return
  tab.postMessage({ type: '100mscript:active', revision })
  // Only release a previous cache after its last window is gone. Serialize
  // simultaneous startup and controllerchange messages from multiple tabs.
  updating = updating.catch(() => {}).then(async () => {
    const table = await versions()
    const previous = new Set(Object.values(table))
    if (revision === event.data.revision) delete table[tab.id]
    if (!previous.size) return
    const keep = await prune(table)
    for (const key of previous) if (!keep.has(key) && key !== name) await caches.delete(key)
  })
  event.waitUntil(updating)
})
self.addEventListener('fetch', (event) => {
  const request = event.request
  if (request.method !== 'GET' || !request.url.startsWith(home)) return
  const url = new URL(request.url)
  url.search = ''
  const key = url.href === index ? home : url.href
  if (!assets.has(key)) return
  event.respondWith((async () => {
    // Every navigation opts into the latest *complete* shell, even offline.
    const cacheName = request.mode === 'navigate' ? name : (await versions())[event.clientId] || name
    const response = await caches.match(key, { cacheName })
    if (response) return response
    // Never combine old Wasm/JS with the new runtime on eviction.
    if (cacheName !== name) return Response.error()
    return fetch(request, { integrity: assets.get(key) })
  })())
})
