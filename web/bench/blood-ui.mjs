// Launch the real app twice from a loopback-only server. Use fresh contexts
// (no service worker or shared file cache), identical CSS and real File inputs.
import { build as bundle } from 'esbuild'
import { chromium, firefox, webkit } from 'playwright-core'
import { readFileSync, writeFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { cpus } from 'node:os'
import { createHash } from 'node:crypto'
import { gzipSync } from 'node:zlib'
import assert from 'node:assert/strict'
import { sources, original, ref } from './reference.mjs'
import { root, temp, build, generate, dispose, browserOptions } from '../tests/fixtures.mjs'
import { serve } from '../tests/serve.mjs'
import { cases } from './workloads.mjs'
import { measureMap } from './map.mjs'

const env = process.env
const platform = env.MEASURE_BROWSER || 'chromium'
const dir = resolve(root, env.CARGO_TARGET_DIR || 'target')
const refdir = resolve(root, env.MEASURE_BASELINE || join(dir, 'baseline'))
const rounds = Number(env.MEASURE_RUNS || 6)
const rows = Number(env.MEASURE_ROWS || 150000)
const labels = ['rust', 'blood']
const file = name => readFileSync(join(build, name))
const digest = x => createHash('sha256').update(x).digest('hex')

async function reference() {
  const version = original('Cargo.toml').toString().match(/^version = "([^"]+)"/m)[1]
  const { outputFiles } = await bundle({
    absWorkingDir: join(root,'web'), write: false, plugins: [sources(true)],
    external: ['./InterVariable.ttf'], bundle: true, format: 'esm',
    target: 'es2022', minify: true, legalComments: 'inline',
    define: { __VERSION__: JSON.stringify(version) },
    jsx: 'automatic', jsxImportSource: 'preact',
    entryPoints: { app: 'src/app.tsx', compute: 'src/worker.mjs' }, outdir: 'dist',
  })
  const parts = Object.fromEntries(outputFiles.map(f => [basename(f.path), Buffer.from(f.contents)]))
  assert.ok(parts['app.css'].equals(file('app.css')), 'Unexpected change to styles')
  assert.ok(parts['compute.js'].equals(file('compute.js')), 'Unexpected change to worker host')
  return parts['app.js']
}
function median(values) {
  const v = values.slice().sort((a,b) => a-b)
  return +((v[Math.floor(v.length/2)] + v[Math.ceil(v.length/2)-1])/2).toFixed(2)
}
let server, browser
try {
  assert.ok(Number.isInteger(rounds) && rounds >= 1 && rounds <= 100)
  assert.ok(Number.isInteger(rows) && rows > 0 && rows <= 1000000)
  const app = { rust: await reference(), blood: file('app.js') }
  const wasm = { rust: readFileSync(join(refdir,'measure.wasm')), blood: file('measure.wasm') }
  assert.notEqual(digest(app.rust),digest(app.blood))
  assert.notEqual(digest(wasm.rust),digest(wasm.blood))
  generate()
  cases(join(refdir, process.platform === 'win32' ? 'compare_web.exe' : 'compare_web'),rows,30,false,false)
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
        report.pixels ??= value
        assert.equal(value,report.pixels,'Map raster mismatch')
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
