// Launch the real app twice from a loopback-only server. Use fresh contexts
// (no service worker or shared file cache) and real File inputs.
import { chromium, firefox, webkit } from 'playwright-core'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { cpus } from 'node:os'
import { createHash } from 'node:crypto'
import { gzipSync } from 'node:zlib'
import assert from 'node:assert/strict'
import { reference as ref, targetDir as dir, refdir } from './snapshot.mjs'
import { temp, build, dispose, browserOptions } from '../tests/fixtures.mjs'
import { serve } from '../tests/serve.mjs'
import { generateCsv } from './workloads.mjs'
import { measureMap } from './map.mjs'

const env = process.env
const platform = env.MEASURE_BROWSER || 'chromium'
const rounds = Number(env.MEASURE_RUNS || 6)
const rows = Number(env.MEASURE_ROWS || 150000)
const labels = ['baseline', 'blood']
const file = name => readFileSync(join(build, name))
const digest = x => createHash('sha256').update(x).digest('hex')

function median(values) {
  const v = values.slice().sort((a,b) => a-b)
  return +((v[Math.floor(v.length/2)] + v[Math.ceil(v.length/2)-1])/2).toFixed(2)
}
let server, browser, originalRaster

// Drawing the public Freemap background onto an intermediate bitmap changes
// subpixel edge blending in Chromium. Compare every channel to the first
// original render. A shifted symbol, line or label must still fail the test.
async function compareRaster(canvas, report) {
  const blob = await canvas.evaluate(c => c.toDataURL('image/png'))
  if (!originalRaster) originalRaster = blob
  const delta = await canvas.evaluate(async (c, data) => {
    const original = new Image()
    original.src = data
    await original.decode()
    if (original.width !== c.width || original.height !== c.height) throw Error('Map dimension change')
    const scratch = document.createElement('canvas')
    scratch.width = c.width
    scratch.height = c.height
    const ctx = scratch.getContext('2d')
    ctx.drawImage(original, 0, 0)
    const a = ctx.getImageData(0,0,c.width,c.height).data
    const b = c.getContext('2d').getImageData(0,0,c.width,c.height).data
    let peak = 0, sum = 0, edges = 0
    for (let i=0; i<a.length; i+=4) {
      let high = 0
      for (let j=i; j<i+3; j++) {
        const d = Math.abs(a[j]-b[j])
        high = Math.max(high,d)
        sum += d
      }
      peak = Math.max(peak,high)
      if (high > 8) edges++
    }
    const size = c.width * c.height
    return { peak, mean: sum / (size * 3 * 255), edges: edges / size }
  }, originalRaster)
  assert.ok(delta.peak <= 32 && delta.mean < 0.00003 && delta.edges < 0.0002, JSON.stringify(delta))
  report.rasterChecks ??= []
  report.rasterChecks.push(delta)
}
try {
  assert.ok(Number.isInteger(rounds) && rounds >= 1 && rounds <= 100)
  assert.ok(Number.isInteger(rows) && rows > 0 && rows <= 1000000)
  const app = { baseline: readFileSync(join(refdir,'app.js')), blood: file('app.js') }
  const wasm = { baseline: readFileSync(join(refdir,'measure.wasm')), blood: file('measure.wasm') }
  assert.notEqual(digest(app.baseline),digest(app.blood))
  assert.notEqual(digest(wasm.baseline),digest(wasm.blood))
  mkdirSync(join(temp,'examples'))
  generateCsv(true,rows)
  const host = await serve()
  server = host.server
  browser = await { chromium, firefox, webkit }[platform].launch(browserOptions(platform))
  const report = {
    cpu: cpus()[0]?.model, browser: platform + ' ' + browser.version(), reference: ref,
    rows, rounds, warmups: 1, viewport: { width: 1440, height: 900 }, versions: {},
    clock: 'page performance.now to second animation frame after ready, from navigation or actual click',
  }
  for (const name of labels) {
    const bytes = app[name]
    report.versions[name] = {
      bytes: bytes.length, gzip: gzipSync(bytes, {level:9}).length, js: digest(bytes), wasm: digest(wasm[name]),
      timing: [],
    }
  }
  for (let i=0; i<=rounds; i++) {
    for (const name of i%2 ? labels.slice().reverse() : labels) {
      const page = await browser.newPage({ viewport:report.viewport, serviceWorkers:'block' })
      let apps = 0, modules = 0
      const errors = []
      page.on('pageerror', err => errors.push(err.message))
      if (name === 'baseline') {
        for (const [asset, contentType] of [['app.css','text/css'], ['compute.js','text/javascript']]) {
          await page.route('**/' + asset, r => r.fulfill({ contentType, path:join(refdir,asset) }))
        }
        await page.route(host.address, r => r.fulfill({ contentType:'text/html', path:join(refdir,'index.html') }))
      }
      await page.route('**/app.js', route => {
        apps++
        return route.fulfill({ contentType:'text/javascript', body:app[name] })
      })
      await page.route('**/measure.wasm', route => {
        modules++
        return route.fulfill({ contentType:'application/wasm', body:wasm[name] })
      })
      const sample = await measureMap(page,host.address,join(temp,'examples/meranie_5g.csv'), async () => {
        await page.evaluate(() => document.fonts.ready.then(() => undefined))
        const hash = await page.locator('canvas.map-canvas').evaluate(async c => {
          const image = c.getContext('2d').getImageData(0,0,c.width,c.height)
          const data = await crypto.subtle.digest('SHA-256',image.data)
          return Array.from(new Uint8Array(data))
        })
        const value = Buffer.from(hash).toString('hex')
        report.versions[name].pixels ??= value
        if (name === 'blood') {
          report.pixels ??= value
          assert.equal(value,report.pixels,'Inconsistent current map')
        }
        await compareRaster(page.locator('canvas.map-canvas'),report)
      })
      assert.equal(apps,1)
      assert.equal(modules,1)
      assert.deepEqual(errors,[])
      await page.close()
      if (i !== 0) report.versions[name].timing.push(sample)
      console.log(i,name,sample)
    }
  }
  for (const name of labels) {
    const v = report.versions[name]
    v.median = Object.fromEntries(Object.keys(v.timing[0]).map(k => [k,median(v.timing.map(r=>r[k]))]))
    console.log(name,v.median)
  }
  writeFileSync(env.MEASURE_BENCH_OUT || join(dir,'blood-map.json'), JSON.stringify(report,null,2)+'\n')
} finally {
  await browser?.close()
  server?.close()
  dispose()
}
