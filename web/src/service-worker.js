// Cache only public application assets. Input files and exported reports never
// reach the service worker. Let an in-progress job finish on the old version.
const name = '100mscript-shell-__BUILD__'
// Static hosts can redirect /index.html to /. A redirected response cannot
// reliably satisfy an offline navigation, so cache the canonical URL directly.
const home = self.registration.scope
const index = new URL('./index.html', home).href
const assets = new Map(
  __FILES__.map(([path, integrity]) => [
    path === 'index.html' ? home : new URL('./' + path, home).href,
    integrity,
  ]),
)
self.addEventListener('install', (event) => {
  // A rollout can briefly serve different revisions of individual files.
  // A failed integrity check rejects the batch and leaves the old app active.
  const requests = Array.from(assets, ([url, integrity]) => new Request(url, { integrity, cache: 'no-cache' }))
  event.waitUntil(
    caches.open(name).then(async (cache) => {
      try {
        await cache.addAll(requests)
      } catch (error) {
        await caches.delete(name)
        throw error
      }
    }),
  )
})
self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      for (const key of await caches.keys()) {
        if (key.startsWith('100mscript-shell-') && key !== name) await caches.delete(key)
      }
      await self.clients.claim()
    })(),
  )
})
self.addEventListener('fetch', (event) => {
  const request = event.request
  if (request.method !== 'GET' || !request.url.startsWith(self.registration.scope)) return
  const url = new URL(request.url)
  url.search = ''
  const key = url.href === index ? home : url.href
  if (assets.has(key))
    event.respondWith(
      caches.open(name).then(async (c) => (await c.match(key)) || fetch(request, { integrity: assets.get(key) })),
    )
})
