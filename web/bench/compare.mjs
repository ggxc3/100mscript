// npm --prefix web run bench   (after the production web build)
// Values are measured in a real browser with File inputs and the same Worker
// used by the app. No benchmark or input file is published to the website.
import { build as bundle } from 'esbuild'
import { chromium, firefox, webkit } from 'playwright-core'
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync, readFileSync, readdirSync, statSync, copyFileSync } from 'node:fs'
import { cpus } from 'node:os'
import { join, resolve } from 'node:path'
import assert from 'node:assert/strict'
import { root, temp, build, generate, dispose, config, sample, protocol } from '../tests/fixtures.mjs'
import { serve } from '../tests/serve.mjs'
import { measureMap } from './map.mjs'

const env = process.env
const csvSize = Number(env.MEASURE_ROWS || 50000)
const sqcSize = Number(env.MEASURE_FIXES || 10000)
const rounds = Number(env.MEASURE_RUNS || 5)
const target = env.MEASURE_BROWSER || 'chromium'
const native = resolve(
  root,
  env.CARGO_TARGET_DIR || 'target',
  'release',
  'examples',
  process.platform === 'win32' ? 'compare_web.exe' : 'compare_web',
)
const file = (p) => join(temp, p)
const round = (n) => +n.toFixed(2)
function median(values) {
  const v = values.slice().sort((a, b) => a - b)
  return round((v[Math.floor(v.length / 2)] + v[Math.ceil(v.length / 2) - 1]) / 2)
}
function generateCsv(nr) {
  const name = nr ? 'meranie_5g.csv' : 'meranie_lte.csv'
  const head = readFileSync(join(root, 'examples', name), 'utf8').split(/\r?\n/)[0]
  const pad = (i) => String(i).padStart(2, '0')
  const rows = [head]
  for (let i = 0; i < csvSize; i++) {
    const sec = Math.floor(i / 5)
    const time =
      pad(8 + Math.floor(sec / 3600)) +
      ':' +
      pad(Math.floor(sec / 60) % 60) +
      ':' +
      pad(sec % 60) +
      '.' +
      (i % 5) * 2 +
      '00'
    const lon = (17.1 + Math.abs((i % 16000) - 8000) * 0.00005).toFixed(6)
    const network = [1, 2, 3, 6][Math.floor(i / 4) % 4]
    const common = '10.9.2026;' + time + ';48.14;' + lon + ';231;' + network + ';' + (i % 71) + ';'
    const signal = -74 - (i % 48) + ';' + (18 - (i % 26))
    rows.push(
      common +
        (nr
          ? '424000;2120000000;' + signal
          : '6300;806000000;' + signal + ';' + (i % 7 ? 'yes' : 'no') + ';231/0' + network),
    )
  }
  writeFileSync(file('examples/' + name), rows.join('\r\n') + '\r\n')
}
function cases() {
  const rules = []
  for (const path of ['filters', 'filtre_5G']) {
    mkdirSync(file(path))
    for (const name of readdirSync(join(root, path))
      .filter((n) => /^Filter_pre_231-.*\.txt$/.test(n))
      .sort()) {
      const key = path + '/' + name
      copyFileSync(join(root, key), file(key))
      rules.push(key)
    }
  }
  const csv = ['examples/meranie_5g.csv', 'examples/meranie_lte.csv']
  mkdirSync(file('examples'))
  generateCsv(true)
  generateCsv(false)
  const sqc = 'in/drive.sqc'
  mkdirSync(file('in'))
  writeFileSync(file(sqc), execFileSync(native, [String(sqcSize)], { cwd: temp, maxBuffer: 160 * 1024 * 1024 }))
  for (const name of ['area.xlsx', 'station.sqc', 'gsm.csv', 'grid.csv'])
    copyFileSync(sample(name), file('in/' + name))
  const nsa = config('pokrytie')
  const lane = structuredClone(nsa)
  lane.input_file_paths = [sqc]
  lane.coverage.lte.input_file_paths = [sqc]
  const tasks = [
    ['CSV NSA', nsa, csv],
    ['CSV LTE + NR', config('frekvencie'), csv],
    ['SQC NSA', lane, [sqc]],
    ['XLSX', protocol('area'), ['in/station.sqc', 'in/gsm.csv'], ['in/grid.csv', 'in/area.xlsx']],
  ]
  return tasks
    .filter(([name]) => !env.MEASURE_CASE || name.includes(env.MEASURE_CASE))
    .map(([name, config, paths, extra = []]) => {
      config.filter_paths = rules
      return { name, config, paths, protocol: name === 'XLSX', all: [...paths, ...extra, ...rules] }
    })
}
let browser, server
try {
  assert.ok(Number.isInteger(csvSize) && csvSize > 0 && csvSize <= 280000)
  assert.ok(Number.isInteger(sqcSize) && sqcSize > 0 && sqcSize <= 250000)
  assert.ok(Number.isInteger(rounds) && rounds >= 1 && rounds <= 100)
  execFileSync('cargo', ['build', '--locked', '--release', '--no-default-features', '--example', 'compare_web'], {
    cwd: root,
    stdio: 'inherit',
  })
  generate()
  const workloads = cases()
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
    define: { __RULES__: '{}' },
  })
  browser = await { chromium, firefox, webkit }[target].launch({
    headless: true,
    ...(env.MEASURE_CHANNEL ? { channel: env.MEASURE_CHANNEL } : {}),
  })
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
