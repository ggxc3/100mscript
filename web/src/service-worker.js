// Cache only public application assets. Input files and exported reports never
// reach the service worker. Let an in-progress job finish on the old version.
const name = '100mscript-shell-__BUILD__'
// Static hosts can redirect /index.html to /. A redirected response cannot
// reliably satisfy an offline navigation, so cache the canonical URL directly.
const home = self.registration.scope
const index = new URL('./index.html', home).href
const assets = __FILES__.map((path) => (path === 'index.html' ? home : new URL('./' + path, home).href))
self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(name).then((cache) => cache.addAll(assets)))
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
  if (assets.includes(key))
    event.respondWith(caches.open(name).then(async (c) => (await c.match(key)) || fetch(request)))
})
