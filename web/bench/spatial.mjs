import assert from 'node:assert/strict'
import { loadBoth } from './reference.mjs'

// No virtual DOM. Only the atlas module resolves a base address on import.
globalThis.document = { baseURI: 'http://localhost/' }
Object.defineProperty(globalThis, 'localStorage', { value: { getItem: () => null } })
const [original, port] = await loadBoth([
  "export * from './map/data'",
  "export * from './map/draw'",
  "export * from './map/tunnels'",
  "export * from './map/controller'",
  "export * from './map/atlas'",
].join('\n'), { 'web/src/map/atlas.ts': 'decode, addresses, texture' })
let comparisons = 0
function compare(f, label) {
  const expected = f(original)
  const actual = f(port)
  assert.deepEqual(actual, expected, label)
  comparisons++
  return expected
}
for (const n of [0, -89, -90, -90.00001, -105, -106, -120, -121, Infinity, -Infinity, NaN])
  compare(a => a.powerKey(n), 'power ' + n)

const raw = (rows, idx = 0) => {
  const data = new Float64Array(rows.length * original.RAW)
  rows.forEach((row, i) => data.set(row, i * original.RAW))
  return { data, idx, size: rows.length, tech: 'LTE', networkCounts: new Map([[231001, 4], [231002, 2]]) }
}
const view = { x: 500, y: 1, scale: 0.1, width: 900, height: 600 }
for (const box of [[Infinity, 0, 0, 0],[-400500,-1250950,-400000,-1250300],[0,0,1e8,1e8],[0,0,0,0]]) {
  for (const [width, height] of [[180, 90],[1058.45, 654.5],[1,1],[1900,1098]]) {
    for (const pad of [0, 0.1, 150]) compare(a => a.cameraFor(box,width,height,pad), 'fit ' + box)
  }
}
function controller(api) {
  const c = new api.MapController({ cut: true, data: { view } })
  c.set = (v) => { c.state = { cut: true, data: { view: v } } }
  c.fail = (e) => { c.error = String(e) }
  return c
}
for (const scale of [0.00015,0.0045,1.3,18,30]) {
  for (const amount of [0.5, 1, 1.65, 50, 0.001]) {
    const fixed = compare(api => {
      const c = controller(api)
      c.set({ ...view, scale })
      c.zoom(amount, [203.22,123.45])
      return c.view
    }, 'zoom ' + scale)
    assert.ok(fixed.scale >= 0.00015 && fixed.scale <= 30)
  }
}

const tubes = [
  {name: 'S',path: [[0,0],[1000,0]],box:[0,0,1000,0],size:1000},
  {name: 'S',path: [[1000,20],[0,20]],box:[0,20,1000,20],size:1000},
  {name: 'S',path: [[1600,1],[2500,2]],box:[1600,1,2500,2],size:900},
  {name: 'X',path: [[1015,20],[1020,20],[1020,20]],box:[1015,20,1020,20],size:5},
]
const place = (x, t, n = 231001, y = 0) => [x,y,Math.PI/4,t,n]
const visits = [place(0,100),place(1000,110),place(0,110),place(0,130,231002),place(1000,140),
  place(0,150,231002),place(1300,155),place(1000,160,231002),place(0,170),place(0,NaN,231002),
  place(1000,180,231002),place(1000,190),place(0,190),place(1000,195),place(0,192),place(1100,230)]
const tracks = [raw(visits),raw(visits.slice().reverse(),1),raw([
  ...Array(4095).fill(place(0,NaN)),place(0,300),place(1000,315),place(0,321),
  ...Array(4100).fill(place(1000,323,231002)),place(1000,340),
],2)]
for (const net of [null, 231001, 231002, 231999]) {
  for (const tube of tubes) {
    const pairs = compare(api => api.passages(tube,tubes,tracks,net)
      .map(([a,b]) => [a.raw.idx, a.index,b.index]), 'passes ' + net)
    if (tube === tubes[0] && net === 231001)
      assert.ok(pairs.find(([s,a,b]) => s === 2 && a === 4095 && b === 4096))
  }
}
for (let x = 340; x < 640; x += 2)
  for (const y of [291,294,299,301,307,309]) compare(a => a.hitTube(tubes,view,x,y), 'tube pick')

const choices = visits.map((_, index) => ({raw: tracks[0], index}))
const hundreds = raw(Array.from({ length: 17031 }, (_, i) => place(0, (i * 331) % 5000 - 20)))
compare(api => {
  const c = controller(api)
  const calls = [
    [{index: 0}, choices[9]], [choices[2],choices[1]], choices,
    [{index: 0}], choices.slice().reverse(), choices.slice(3), choices.slice(6),
    Array.from({length: hundreds.size}, (_, index) => ({raw: hundreds, index})),
  ]
  return calls.map((list, i) => {
    if (i === 4) c.replaceEnd = 0
    if (i === 5) c.replaceEnd = 1
    c.addEnd(list)
    return [c.ends.map(v => v.index),c.candidates.map(l => l.map(v => v.index)),c.error]
  })
}, 'time cuts, stable ties and replacement')

const points = new Float64Array(4 * original.PL)
for (let i=0; i<4; i++) points.set([475+i*19, i*3, i===1? NaN : i*0.9, i, 4-i], i*original.PL)
const rawPoints = raw([place(448,2),place(480,4),place(525,11),place(530,9,231002)])
for (const shape of ['auto','circle','ellipse','diamond','triangle','square']) {
  for (const orientation of ['fixed','across','along']) {
    for (const origin of [{segmented:true},{points:true},{}]) {
      const style = original.initialStyle()
      Object.assign(style.results, {shape,orientation,width:42,height:57,border:2})
      Object.assign(style.raw, {shape,orientation,width:38,height:31,border:1})
      const scene = {rasters:[rawPoints],net:null,points,view:{...view,scale:1},data:{style,origin,size:50}}
      for (let k=0;k<200;k++) {
        scene.cutMode = k%7 === 0
        scene.net = k%4 === 3 ? 231001 : null
        const x = 380+(k*53)%140+0.12, y=265+(k*7)%73+0.01
        compare(api => api.hits(scene,x,y).map(p => [p.index,!!p.raw]), 'symbol ' + shape + ' ' + k)
      }
    }
  }
}
const layers = []
for (const name of ['LTE', 'NR z LTE', '5G NSA']) {
  for (const mnc of ['1','2','3','6','']) {
    layers.push({id: 20 + layers.length*2, technology: name, mcc: mnc ? '231' : '', mnc, combined: !mnc})
  }
}
const summary = {
  overall_coverage: ['5G NSA','LTE','NR z LTE'].map(technology => ({ technology })),
  coverage_stats: layers.filter(l => !l.combined).map(l => ({ technology:l.technology, mcc:231, mnc:+l.mnc })),
}
for (const coverage of [true,false]) {
  for (const stage of ['raw','results','both']) {
    for (const scope of ['operators','any_network','both']) {
      for (const choice of ['all','off','current']) {
        for (const items of [layers, layers.slice().reverse(), layers.slice(3,10), []]) {
          compare(api => {
            const m = new api.MapData({ coverage }, { value: { layers:items, summary } })
            m.stage = stage
            m.index = layers[7].id
            return m.pages(scope, choice)
          }, [coverage,stage,scope,choice,'print maps'].join(' '))
        }
      }
    }
  }
}
console.log('Matching reference map interactions:', comparisons)

const { readFileSync } = await import('node:fs')
const { inflateRawSync } = await import('node:zlib')
const file = name => readFileSync(new URL('../dist/atlas/' + name, import.meta.url))
const index = JSON.parse(file('index.json'))
for (const scale of [0.00015,0.005999,0.006,0.01,0.0105,0.026,0.0649,0.065,0.219,0.22,0.32,1,18,30]) {
  for (const [x,y] of [[-400000,-1250000],[-655000,-1403000],[-95000,-1082000],[5000000,700000]]) {
    const box = port.bounds({ ...view,x,y,scale })
    compare(api => api.addresses(box,scale,index),'tiles in viewport')
  }
}

// Capture the exact Canvas instructions, including move/line distinctions
// and path closure. Compact typed arrays allow checking the whole atlas.
globalThis.Path2D = class {
  data = new Float64Array(64)
  length = 0
  add(command, x, y) {
    if (this.length + 3 > this.data.length) {
      const next = new Float64Array(this.data.length * 2)
      next.set(this.data)
      this.data = next
    }
    const p = this.length
    this.data[p] = command
    this.data[p + 1] = x
    this.data[p + 2] = y
    this.length += 3
  }
  moveTo(x, y) { this.add(1, x, y) }
  lineTo(x, y) { this.add(2, x, y) }
  closePath() { this.add(3, 0, 0) }
}
globalThis.document.createElement = () => ({
  getContext() {
    return {
      createImageData: (w,h) => ({ data: new Uint8ClampedArray(w*h*4) }),
      putImageData: image => { this.pixels = image.data },
    }
  },
})
const exhaustive = process.argv.includes('--all')
const counts = Array(9).fill(0)
let cached, bytes
for (const [id, [part, offset, length]] of Object.entries(index.tiles).sort((a,b) => a[1][0] - b[1][0])) {
  const [z,x,y] = id.split('/').map(Number)
  if (!exhaustive && counts[z] >= 16) continue
  if (part !== cached) {
    cached = part
    bytes = file(index.chunks[part][0])
  }
  const inflated = inflateRawSync(bytes.subarray(offset, offset + length))
  const key = { z,x,y,id }
  if (z >= 5) {
    compare(api => api.texture(key, inflated, false).image.pixels,id + ' texture')
    if (z === 8) compare(api => api.texture(key, inflated, true).image.pixels,id + ' dark texture')
  } else {
    compare(api => api.decode(key, inflated),id + ' paths and labels')
  }
  counts[z]++
}
assert.ok(counts.every(n => n > 0))
if (exhaustive) assert.equal(counts.reduce((a,b) => a + b),Object.keys(index.tiles).length)
console.log('Matching reference map tiles by level:',counts.join(', '))
