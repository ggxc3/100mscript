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
