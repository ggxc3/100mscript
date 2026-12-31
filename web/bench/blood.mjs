// Alternate between two builds of the exact same entry points. Confirm
// exported bytes on every run before including its time in the report.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { cpus, release, totalmem } from 'node:os'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { build as bundle } from 'esbuild'
import { chromium, firefox, webkit } from 'playwright-core'
import { build, browserOptions, dispose, generate, root, temp } from '../tests/fixtures.mjs'
import { serve } from '../tests/serve.mjs'
import { cases } from './workloads.mjs'
import { reference, refdir as ref, targetDir as dir } from './snapshot.mjs'
import { verifyWorkbook } from './workbook.mjs'
import { driveCases } from './drive.mjs'
import { compareReferenceHosts } from './platform.mjs'

const env = process.env
const nativeOnly = process.argv.includes('--native')
const local = process.argv.includes('--drive')
const ruleSet = env.MEASURE_RULES || 'none'
const withRules = ruleSet === 'synthetic'
const rounds = Number(env.MEASURE_RUNS || 7)
const rows = Number(env.MEASURE_ROWS || 250000)
const fixes = Number(env.MEASURE_FIXES || 50000)
const target = env.MEASURE_BROWSER || 'chromium'
const save = env.MEASURE_BENCH_OUT || join(dir, local ? 'blood-drive.json' : 'blood-results.json')
const extension = process.platform === 'win32' ? '.exe' : ''
const exe = join(dir, 'release/compare_web' + extension)
const paths = {
  baseline: { cli: join(ref, 'compare_web' + extension), wasm: join(ref, 'measure.wasm') },
  blood: { cli: exe, wasm: join(build, 'measure.wasm') },
}
const runtime = {}
const round = (v) => +v.toFixed(3)
function median(values) {
  const x = values.slice().sort((a, b) => a - b)
  return round((x[Math.floor(x.length / 2)] + x[Math.ceil(x.length / 2) - 1]) / 2)
}
function sizes(key) {
  const bytes = readFileSync(paths[key].cli)
  const files = { cli: bytes.length, cliDigest: createHash('sha256').update(bytes).digest('hex') }
  if (!nativeOnly) {
    const wasm = readFileSync(paths[key].wasm)
    Object.assign(files, { wasm: wasm.length, gzip: gzipSync(wasm, { level: 9 }).length,
      digest: createHash('sha256').update(wasm).digest('hex') })
  }
  return files
}
// The app never reports device memory. Instrument only the local test worker.
// Linear memory grows monotonically, so the final byte length is the high
// water mark for the calculation instance (not total browser RSS).
const workerProbe = `{
  let linearMemory
  const instantiate = WebAssembly.instantiate.bind(WebAssembly)
  WebAssembly.instantiate = async (...args) => {
    const instance = await instantiate(...args)
    linearMemory = instance.exports.memory
    return instance
  }
  const post = self.postMessage.bind(self)
  self.postMessage = (data, ...args) => {
    if (data.chunks) data.memoryBytes = linearMemory.buffer.byteLength
    post(data, ...args)
  }
}\n`
function native(key, work) {
  const cmd = paths[key].cli
  const settings = { cwd: temp, input: JSON.stringify(work), encoding: 'utf8' }
  if (process.platform !== 'darwin') return JSON.parse(execFileSync(cmd, [], settings))
  const child = spawnSync('/usr/bin/time', ['-l', cmd], settings)
  assert.equal(child.status, 0, child.stderr)
  const rss = child.stderr.match(/(\d+)\s+maximum resident set size/)
  if (!rss) throw Error(child.stderr)
  return { ...JSON.parse(child.stdout), memoryBytes: Number(rss[1]) }
}
function quartiles(times) {
  const values = times.map((row) => row[4]).sort((a, b) => a - b)
  return [0.25, 0.75].map((p) => {
    const n = (values.length - 1) * p
    const a = Math.floor(n)
    return round(values[a] + (values[Math.ceil(n)] - values[a]) * (n - a))
  })
}
const versions = ['baseline', 'blood']
const file = (p) => join(temp, p)
let server, browser
const data = {
  cpu: cpus()[0]?.model, arch: process.arch, platform: process.platform, os: release(), ram: totalmem(),
  node: process.version, reuse: !process.argv.includes('--reparse'),
  reference, compiler: 'Blood 0.0.28',
  rounds, ...(local ? { local: true } : { rows, fixes }), rules: ruleSet, binaries: {}, cases: [],
  columnsMs: ['preview', 'inspect', 'calculate', 'export', 'total'],
  warmups: 1,
  order: 'alternating, Blood first after warmup',
}
try {
  assert.ok(['synthetic', 'none'].includes(ruleSet), 'Expected MEASURE_RULES=synthetic or none')
  assert.ok(Number.isInteger(rounds) && rounds >= 1 && rounds <= 100)
  assert.ok(Number.isInteger(rows) && rows > 0 && rows <= 1000000)
  assert.ok(Number.isInteger(fixes) && fixes > 0 && fixes <= 250000)
  if (local) {
    assert.ok(!existsSync(save), 'Choose a new MEASURE_BENCH_OUT before timing another local drive.')
    assert.ok(!withRules && !process.argv.includes('--verify-rounding'),
      'Local drives require MEASURE_RULES=none and strict file comparison.')
  } else generate()
  // Use the same four tasks as the original desktop/web benchmark for
  // additional browsers. The default exercises all nine workflows.
  const workloads = local ? driveCases() : cases(rows, fixes, !process.argv.includes('--core'), withRules)
  assert.ok(workloads.length)
  for (const key of versions) data.binaries[key] = sizes(key)
  assert.notEqual(data.binaries.baseline.cliDigest, data.binaries.blood.cliDigest)
  if (!nativeOnly) {
    assert.notEqual(data.binaries.baseline.digest, data.binaries.blood.digest)
    const host = await serve()
    server = host.server
    const code = await bundle({
      entryPoints: [join(root, 'web/bench/browser.mjs')], write: false, bundle: true,
      target: 'es2022', format: 'iife', globalName: 'bench',
    })
    browser = await { chromium, firefox, webkit }[target].launch(browserOptions(target))
    data.browser = target + ' ' + browser.version()
    for (const key of versions) {
      const page = await browser.newPage()
      if (local) {
        await page.route('**/*', route =>
          route.request().url().startsWith(host.address) ? route.continue() : route.abort())
      }
      await page.route('**/__bench', (r) =>
        r.fulfill({ contentType: 'text/html', body: '<!doctype html><input type="file" multiple>' }))
      await page.route('**/compute.js', (r) => r.fulfill({
        contentType: 'text/javascript', body: workerProbe + readFileSync(join(key === 'blood' ? build : ref, 'compute.js'), 'utf8'),
      }))
      let fetched = 0
      await page.route('**/measure.wasm', (r) => {
        fetched++
        return r.fulfill({ path: paths[key].wasm, contentType: 'application/wasm' })
      })
      await page.goto(host.address + '__bench')
      await page.addScriptTag({ content: code.outputFiles[0].text })
      await page.evaluate(() => window.bench.load())
      assert.equal(fetched, 1)
      runtime[key] = page
    }
  }
  console.log(data.cpu, data.browser || 'native only', rounds, 'rounds')
  for (const work of workloads) {
    const name = work.name
    const checked = {}
    work.reuse = data.reuse
    const ruleFiles = work.config.filter_paths.length
    assert.equal(ruleFiles, withRules ? 2 : 0)
    const entry = { name, ruleFiles }
    if (!local) entry.bytes = work.all.reduce((n, k) => n + statSync(file(k)).size, 0)
    for (const host of (nativeOnly ? ['native'] : ['native', 'web'])) {
      if (host === 'web') {
        for (const page of Object.values(runtime)) await page.locator('input').setInputFiles(work.all.map(file))
      }
      const timing = { baseline: [], blood: [] }
      const memory = { baseline: [], blood: [] }
      for (let i = 0; i <= rounds; i++) {
        for (const key of i % 2 ? ['blood', 'baseline'] : versions) {
          const { times, memoryBytes, ...output } =
            host === 'native' ? native(key, work) : await runtime[key].evaluate((q) => window.bench.run(q), work)
          if (host === 'web' || process.platform === 'darwin') {
            assert.ok(memoryBytes > 0)
            if (i !== 0) memory[key].push(memoryBytes)
          }
          checked[host] ??= {}
          checked[host][key] ??= output
          assert.deepEqual(output, checked[host][key], [name, host, key, i, 'unstable output'].join(' '))
          if (i !== 0) timing[key].push(times.map(round))
        }
      }
      const med = (k) => timing[k][0].map((_, i) => median(timing[k].map((v) => v[i])))
      const baseline = med('baseline'), blood = med('blood')
      const pct = round((blood[4] / baseline[4] - 1) * 100)
      const iqr = { baseline: quartiles(timing.baseline), blood: quartiles(timing.blood) }
      const bytes = memory.baseline.length ? { baseline: median(memory.baseline), blood: median(memory.blood) } : null
      entry[host] = { baseline, blood, pct, iqr, bytes, memory, timing }
      console.log(name, host, baseline[4], blood[4], pct + '%')
    }
    const report = record => ({ ...record, files: record.files.map(hash => Buffer.from(hash).toString('hex')) })
    const before = report(checked.native.baseline)
    entry.result = report(checked.native.blood)
    if (work.protocol) {
      assert.deepEqual({ ...entry.result, files: [] }, { ...before, files: [] })
      entry.workbook = {
        verifiedCells: await verifyWorkbook(work, {
          baseline: { wasm: paths.baseline.wasm, hashes: before.files },
          blood: { wasm: paths.blood.wasm, hashes: entry.result.files },
        }),
        baselineFiles: before.files,
      }
    } else assert.deepEqual(entry.result, before, name + ' native output mismatch')
    if (!nativeOnly) {
      const actual = report(checked.web.blood)
      const webBefore = report(checked.web.baseline)
      if (!work.protocol) assert.deepEqual(actual, webBefore, name + ' web output mismatch')
      if (process.argv.includes('--verify-rounding') && !work.protocol && actual.files[0] !== entry.result.files[0]) {
        assert.deepEqual({ ...actual, files: [] }, { ...entry.result, files: [] })
        entry.referenceRounding = await compareReferenceHosts(
          work, temp, ref, extension, entry.result.files, actual.files,
        )
        console.log('Verified old Mac versus WASI rounding:', entry.referenceRounding.changes.length, 'values')
      } else {
        assert.deepEqual(actual, entry.result, name + ' cross-platform mismatch')
        assert.deepEqual(webBefore, before, name + ' reference cross-platform mismatch')
      }
    }
    if (local) {
      assert.equal(entry.result.files.length, 2)
      assert.ok(entry.result.read > 0 && entry.result.rows > 0, 'No exported measurements')
      entry.result = { verified: true }
    }
    data.cases.push(entry)
  }
  writeFileSync(save, JSON.stringify(data, null, 2) + '\n', local ? { flag: 'wx', mode: 0o600 } : {})
  console.log('Verified', data.cases.length, 'workloads')
} finally {
  await browser?.close()
  server?.close()
  dispose()
}
