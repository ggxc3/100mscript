// npm --prefix web run bench   (after the production web build)
// Values are measured in a real browser with File inputs and the same Worker
// used by the app. No benchmark or input file is published to the website.
import { build as bundle } from 'esbuild'
import { chromium, firefox, webkit } from 'playwright-core'
import { execFileSync } from 'node:child_process'
import { writeFileSync, readFileSync, statSync } from 'node:fs'
import { cpus } from 'node:os'
import { join, resolve } from 'node:path'
import assert from 'node:assert/strict'
import {
  root,
  temp,
  build,
  generate,
  dispose,
  browserOptions,
} from '../tests/fixtures.mjs'
import { serve } from '../tests/serve.mjs'
import { cases } from './workloads.mjs'
import { measureMap } from './map.mjs'

const env = process.env
const csvSize = Number(env.MEASURE_ROWS || 50000)
const sqcSize = Number(env.MEASURE_FIXES || 10000)
const rounds = Number(env.MEASURE_RUNS || 5)
const target = env.MEASURE_BROWSER || 'chromium'
const native = resolve(
  root,
  env.MEASURE_TARGET_DIR || 'target',
  'release',
  process.platform === 'win32' ? 'compare_web.exe' : 'compare_web',
)
const file = (p) => join(temp, p)
const round = (n) => +n.toFixed(2)
function median(values) {
  const v = values.slice().sort((a, b) => a - b)
  return round((v[Math.floor(v.length / 2)] + v[Math.ceil(v.length / 2) - 1]) / 2)
}
let browser, server
try {
  assert.ok(Number.isInteger(csvSize) && csvSize > 0 && csvSize <= 280000)
  assert.ok(Number.isInteger(sqcSize) && sqcSize > 0 && sqcSize <= 250000)
  assert.ok(Number.isInteger(rounds) && rounds >= 1 && rounds <= 100)
  const python = env.PYTHON || (process.platform === 'win32' ? 'python' : 'python3')
  execFileSync(python, ['scripts/build.py', 'bench'], {
    cwd: root,
    stdio: 'inherit',
  })
  generate()
  const workloads = cases(csvSize, sqcSize)
  assert.ok(workloads.length)
  const host = await serve()
  server = host.server
  const bundleJs = await bundle({
    entryPoints: [join(root, 'web/bench/browser.mjs')],
    write: false,
    bundle: true,
    target: 'es2022',
    format: 'iife',
    globalName: 'bench',
  })
  browser = await { chromium, firefox, webkit }[target].launch(browserOptions(target))
  const page = await browser.newPage()
  await page.route('**/__bench', (route) =>
    route.fulfill({ contentType: 'text/html', body: '<!doctype html><input type="file" multiple>' }),
  )
  await page.goto(host.address + '__bench')
  await page.addScriptTag({ content: bundleJs.outputFiles[0].text })
  const init = await page.evaluate(() => window.bench.load())
  const results = {
    cpu: cpus()[0]?.model,
    arch: process.arch,
    browser: target + ' ' + browser.version(),
    wasm: statSync(join(build, 'measure.wasm')).size,
    build: readFileSync(join(build, 'sw.js'), 'utf8').match(/shell-([0-9a-f]{16})/)?.[1],
    init: round(init),
    rounds,
    csvSize,
    sqcSize,
    cases: [],
  }
  console.log(JSON.stringify(results))
  console.log('ms · preview, inspect, calculate with map, export, total')
  for (const workload of workloads) {
    await page.locator('input').setInputFiles(workload.all.map(file))
    let check
    const timings = { native: [], web: [] }
    for (let i = 0; i <= rounds; i++) {
      for (const runtime of i % 2 ? ['web', 'native'] : ['native', 'web']) {
        const { times, ...out } =
          runtime === 'native'
            ? JSON.parse(
                execFileSync(native, [], { cwd: temp, input: JSON.stringify(workload), encoding: 'utf8' }),
              )
            : await page.evaluate((q) => window.bench.run(q), workload)
        if (!check) check = out
        assert.deepEqual(out, check, workload.name + ' ' + runtime + ' output mismatch')
        if (i > 0) timings[runtime].push(times.map(round))
      }
    }
    const get = (k) => timings[k][0].map((_, i) => median(timings[k].map((a) => a[i])))
    const nat = get('native'),
      web = get('web')
    const report = {
      name: workload.name,
      bytes: workload.paths.reduce((n, k) => n + statSync(file(k)).size, 0),
      read: check.read,
      markers: check.markers,
      rows: check.rows,
      zones: check.zones,
      native: nat,
      web,
      ratio: round(web[4] / nat[4]),
    }
    console.log(JSON.stringify(report))
    results.cases.push({ ...report, timings })
  }
  if (process.argv.includes('--map')) {
    results.map = await measureMap(page, host.address, file('examples/meranie_5g.csv'))
    console.log(JSON.stringify(results.map))
  }
  if (env.MEASURE_BENCH_OUT) writeFileSync(env.MEASURE_BENCH_OUT, JSON.stringify(results, null, 2) + '\n')
} finally {
  await browser?.close()
  server?.close()
  dispose()
}
