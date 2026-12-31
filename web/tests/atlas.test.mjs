import { test } from 'node:test'
import assert from 'node:assert/strict'

const index = { chunks: [['1234567890abcdef1234.bin', 16]], tiles: { '0/0/0': [0, 0, 16] } }
const complete = JSON.stringify(index)

async function setup(t, respond, workers) {
  // Only the base URL is read at module initialization. Every request
  // below is served in memory and each case has its own module cache.
  globalThis.document = { baseURI: 'https://measure.invalid/app/' }
  if (workers) Object.defineProperty(navigator, 'serviceWorker', { value: workers, configurable: true })
  t.after(() => {
    delete globalThis.document
    if (workers) delete navigator.serviceWorker
  })
  const calls = []
  t.mock.method(globalThis, 'fetch', async (url, { cache }) => {
    assert.equal(url, 'https://measure.invalid/app/atlas/index.json')
    calls.push(cache)
    return respond(calls.length)
  })
  const { atlasIndex } = await import('../src/map/cache.ts?case=' + encodeURIComponent(t.name))
  return { atlasIndex, calls }
}

test('First offline visit retries a truncated HTTP 200 after the worker takes control', async (t) => {
  const workers = new EventTarget()
  const { atlasIndex, calls } = await setup(t, (n) => {
    if (n === 1) return new Response(complete.slice(0, -4))
    assert.ok(workers.controller)
    return new Response(complete)
  }, workers)
  const opening = atlasIndex()
  assert.equal(opening, atlasIndex())
  await new Promise((resolve) => setImmediate(resolve))
  assert.deepEqual(calls, ['default'])
  workers.controller = {}
  workers.dispatchEvent(new Event('controllerchange'))
  assert.deepEqual(await opening, index)
  assert.deepEqual(await atlasIndex(), index)
  assert.deepEqual(calls, ['default', 'reload'])
})

test('An invalid index is never retained, even when service workers are disabled', async (t) => {
  const { atlasIndex, calls } = await setup(t, (n) => {
    if (n === 1) return new Response('{"chunks":')
    if (n === 2) return Response.json({ chunks: [['../unexpected', 1]], tiles: {} })
    return new Response(complete)
  })
  await assert.rejects(atlasIndex(), /Zoznam častí mapy je neúplný/)
  assert.deepEqual(calls, ['default', 'reload'])
  assert.deepEqual(await atlasIndex(), index)
  assert.deepEqual(calls, ['default', 'reload', 'default'])
})

test('HTTP errors keep their status and a successful next visit reads the index once', async (t) => {
  const { atlasIndex, calls } = await setup(t, (n) =>
    n === 1 ? new Response(null, { status: 404 }) : new Response(complete))
  await assert.rejects(atlasIndex(), /HTTP 404/)
  assert.deepEqual(await atlasIndex(), index)
  assert.deepEqual(calls, ['default', 'default'])
})

const part = new Uint8Array([8, 29, 1, 25, 16, 40, 6])
const file = Buffer.from(await crypto.subtle.digest('SHA-256', part)).toString('hex').slice(0, 20) + '.bin'
const region = [file, part.length]
const remote = 'https://measure.invalid/app/atlas/' + file

// A fresh module owns RAM and in-flight requests. Cache Storage survives a
// new tab. Requests and storage are limited to the public content hash.
function storage(t, respond) {
  const entries = new Map(), calls = []
  globalThis.document = { baseURI: 'https://measure.invalid/app/' }
  globalThis.caches = {
    async open(name) {
      assert.equal(name, '100mscript-freemap-v1')
      return {
        match: async (uri) => entries.get(uri)?.clone(),
        delete: async (uri) => entries.delete(uri),
        put: async (uri, item) => { entries.set(uri, item) },
        keys: async () => [...entries.keys()].map((uri) => new Request(uri)),
      }
    },
    delete: async () => { entries.clear(); return true },
  }
  t.after(() => {
    delete globalThis.document
    delete globalThis.caches
  })
  t.mock.method(globalThis, 'fetch', async (uri, options) => {
    if (uri.endsWith('index.json')) return Response.json({ ...index, chunks: [region] })
    assert.equal(uri, remote)
    calls.push(options?.cache)
    return respond(calls.length)
  })
  let tab = 0
  return { entries, calls, open: () => import('../src/map/cache.ts?case=' + encodeURIComponent(t.name) + ++tab) }
}

test('Freemap shares the first request and remembers the region after a restart without the internet', async (t) => {
  const { entries, calls, open } = storage(t, (n) => {
    assert.equal(n, 1, 'Unexpected network request')
    return new Response(part)
  })
  const a = await open()
  const pending = a.bundle(region)
  assert.equal(pending, a.bundle(region))
  assert.deepEqual(await pending, part)
  assert.deepEqual(await a.bundle(region), part)
  const b = await open()
  assert.deepEqual(await b.bundle(region), part)
  assert.equal((await b.saved()).done, true)
  assert.deepEqual([...entries.keys()], [remote])
  assert.equal(calls.length, 1)
})

test('An incorrect public bundle of the expected length is repaired, never retained', async (t) => {
  const { entries, calls, open } = storage(t, (n) => new Response(n === 1 ? part.slice(1) : part))
  entries.set(remote, new Response(part.slice().reverse()))
  const map = await open()
  await assert.rejects(map.bundle(region), /neúplná/)
  assert.equal(entries.size, 0)
  assert.deepEqual(await map.bundle(region), part)
  assert.deepEqual(calls, ['reload', undefined])
  assert.deepEqual(new Uint8Array(await entries.get(remote).arrayBuffer()), part)
})

test('An in-flight download cannot put back a region deleted by the user', async (t) => {
  const started = Promise.withResolvers()
  const finish = Promise.withResolvers()
  const { entries, calls, open } = storage(t, async (n) => {
    if (n === 1) {
      started.resolve()
      await finish.promise
    }
    return new Response(part)
  })
  const map = await open()
  const pending = map.bundle(region)
  await started.promise
  await map.dropMap()
  finish.resolve()
  await pending
  assert.equal(entries.size, 0)
  assert.deepEqual(await map.bundle(region), part)
  assert.equal(entries.size, 1)
  await map.dropMap()
  assert.equal((await map.saved()).done, false)
  assert.equal(calls.length, 2)
})

test('Storage denied in private browsing still allows online use of the map', async (t) => {
  const { open, calls } = storage(t, () => new Response(part))
  Object.defineProperty(globalThis, 'caches', {
    configurable: true, get() { throw new DOMException('Denied', 'SecurityError') },
  })
  const map = await open()
  assert.deepEqual(await map.bundle(region), part)
  assert.deepEqual(await map.bundle(region), part)
  assert.equal(calls.length, 1)
})
