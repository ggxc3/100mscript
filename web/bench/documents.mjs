// Compare entire pages and map details without reading any measurement
// outside the repository fixtures. The compact JPEG is a one-block neutral
// test image. Real Canvas snapshots are exercised by tests/browser.mjs.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { makeRuntime } from '../src/runtime.mjs'
import { root, build, generate, load, dispose, protocol, config } from '../tests/fixtures.mjs'

const jpeg = Uint8Array.from([
  255,216, 255,219,0,67,0,...Array(64).fill(1),
  255,192,0,11,8,0,8,0,8,1,1,17,0,
  255,196,0,38,0,1,...Array(16).fill(0),16,1,...Array(16).fill(0),
  255,218,0,8,1,1,0,0,63,0,63,255,217,
])
const reference = resolve(root, process.env.MEASURE_BASELINE || join(process.env.CARGO_TARGET_DIR || 'target', 'baseline'))
const info = {
  organization: 'Overenie pokrytia – skúšobná prevádzka',
  author: 'Úsek meraní',
  reference: 'SK-2026-001',
  location: 'Žilina, Štefánikova ulica a okolie',
  measured: '15.09.2026',
  issued: '19.09.2026',
}
const maps = [0.61,1.52,2.95].map((aspect, i) => ({
  title: 'Mapa meraní ' + (i + 1), description: 'Meranie siete · 5G NSA',
  counts: 'Merania 18  Ťažiská 5', aspect,
  legend: ['ellipse','square','circle','diamond','triangle'].map((shape,index) => ({
    shape, label: ['Vyhovuje','Bez meraní','Nevyhovuje','Čiastočná zhoda','Merania'][index],
    value: 102 + index, color: 0x0088aa + 0x202000 * index, ratio: 0.3 + i,
  })),
}))
const images = Object.fromEntries(maps.map((_,i) => ['maps/' + i + '.jpg', jpeg]))
let count = 0, layers = 0, details = 0
try {
  generate()
  const modules = await Promise.all([reference,build].map(path =>
    WebAssembly.compile(readFileSync(join(path, 'measure.wasm')))))
  const inputs = load()
  for (const name of ['zony','pokrytie','frekvencie','area','points']) {
    const isProtocol = ['area','points'].includes(name)
    const setting = isProtocol ? protocol(name) : config(name)
    setting.filter_paths ??= []
    const runs = await Promise.all(modules.map(m => makeRuntime(m)))
    function check(query, files = {}) {
      const [was, now] = runs.map(run => run(query, files))
      assert.deepEqual(now.result, was.result, name + ' · ' + query.cmd)
      assert.deepEqual(now.chunks, was.chunks, name + ' · map data')
      return now.result
    }
    const review = check({cmd:'inspect',config:setting}, inputs)
    assert.equal(review.blocked, null)
    const result = check({cmd:'calculate',config:setting,protocol:isProtocol}, inputs)
    for (const {id,index = id,size} of result.layers) {
      check({cmd:'layer',index})
      layers++
      for (let point=0;point<size;point++) {
        check({cmd:'detail',index,point})
        details++
      }
    }
    for (const scope of ['operators','both','any_network']) {
      for (const withMaps of [false,true]) {
        const query = {cmd:'pdf', info:{...info,scope,sources:withMaps}, maps:withMaps ? maps : []}
        const [orig, port] = await Promise.all(runs.map(async run => {
          const [blob] = run(query, withMaps ? images : {}).outputs
          assert.ok(blob.size > 10000)
          return Buffer.from(await blob.arrayBuffer())
        }))
        assert.ok(orig.equals(port), [name,scope,withMaps,'pdf'].join(' '))
        count++
      }
    }
  }
  console.log('Matching PDF bytes:',count,'· layers:',layers,'· marker details:',details)
} finally {
  dispose()
}
