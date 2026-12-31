import { test, after } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import { readFileSync } from 'node:fs'
import { unzipSync, zipSync } from 'fflate'
import { makeRuntime } from '../src/runtime.mjs'
import {
  root,
  temp,
  build,
  bin,
  generate,
  fonts,
  dispose,
  load,
  config,
  protocol,
  sample,
  fixture,
  syntheticRules,
} from './fixtures.mjs'

after(dispose)
generate()
const module = await WebAssembly.compile(readFileSync(join(build, 'measure.wasm')))
const rules = syntheticRules()
const filters = Object.keys(rules)
const inputs = { ...load(), ...rules }
const blobBytes = async (blob) => Buffer.from(await blob.arrayBuffer())
for (const [name, selected] of ['zony', 'pokrytie', 'frekvencie'].flatMap((n) => [[n, []], [n, filters]])) {
  test('CLI and browser export the same CSV bytes · ' + name + ' · ' + selected.length + ' TXT', async () => {
    const run = await makeRuntime(module)
    const c = config(name)
    c.filter_paths = selected
    const a = join(temp, name + '-1.csv'),
      b = join(temp, name + '-2.csv')
    const native = {
      ...c,
      filter_paths: selected.map((path) => join(temp, path)),
      progress_enabled: false,
      ...(name === 'frekvencie'
        ? { frequency_5g_output_path: a, frequency_lte_output_path: b }
        : { output_zones_file_path: a, output_stats_file_path: b }),
    }
    const summary = JSON.parse(execFileSync(bin, ['-'], { cwd: root, input: JSON.stringify(native) }))
    const { result: check } = run({ cmd: 'inspect', config: c }, inputs)
    assert.equal(check.blocked, null)
    assert.equal(check.filters, selected.length)
    assert.ok(check.read > 0)
    const { result: result } = run({ cmd: 'calculate', config: c }, inputs)
    assert.equal(summary.exported_rows, result.summary.exported_rows)
    assert.deepEqual(result.summary.coverage_stats, summary.coverage_stats)
    assert.deepEqual(result.summary.frequency_stats, summary.frequency_stats)
    assert.deepEqual(result.summary.operator_stats, summary.operator_stats)
    for (const l of result.layers) {
      const { chunks } = run({ cmd: 'layer', index: l.id })
      assert.equal(
        chunks.reduce((n, x) => n + x.byteLength / 8, 0),
        15 * l.size,
      )
      const xy = chunks.flatMap((buf) => Array.from(new Float64Array(buf)))
      if (name === 'frekvencie') {
        // Both views of an unchecked channel are "Measured", never "Good".
        for (let i = 0; i < xy.length; i += 15) {
          assert.equal(xy[i + 3] === 4, !selected.length)
          assert.equal(xy[i + 4] === 4, !selected.length)
        }
      }
      const x = xy.filter((_, idx) => idx % 15 === 0),
        y = xy.filter((_, idx) => idx % 15 === 1)
      assert.deepEqual(l.extent, [Math.min(...x), Math.min(...y), Math.max(...x), Math.max(...y)])
      const detail = run({ cmd: 'detail', index: l.id, point: 0 }).result
      assert.equal(detail.coordinates.length, 2)
      const locate = (place) => run({ cmd: 'place', index: l.id, place }).result
      if ((c.zone_mode || 'segments') === 'segments') {
        assert.equal(locate(String(detail.cell[0])), 0)
        assert.throws(() => locate('1.5'), /celé číslo/)
        assert.throws(() => locate('9223372036854775807'), /nenachádza/)
      } else assert.throws(() => locate('0'), /priamo na mape/)
    }
    const { outputs } = run({ cmd: 'export' })
    assert.equal(outputs.length, 2)
    for (const [i, file] of [a, b].entries()) assert.deepEqual(await blobBytes(outputs[i]), readFileSync(file))
    assert.ok(
      (await run({ cmd: 'pdf', info: { reference: 'Skúšobný protokol' }, maps: [] }, fonts())
        .outputs[0].slice(0, 5)
        .text()) === '%PDF-',
    )
  })
}
for (const mode of ['points', 'area']) {
  test('Real SQC reader, both scanners and native XLSX parity · ' + mode, async () => {
    const run = await makeRuntime(module)
    const c = protocol(mode)
    const scans = run({ cmd: 'preview', path: c.input_file_paths[0] }, inputs).result
    assert.deepEqual(
      scans.map((x) => x.schema.technology),
      ['lte', '5g'],
    )
    assert.equal(run({ cmd: 'inspect', config: c }, inputs).result.blocked, null)
    const { result } = run({ cmd: 'calculate', config: c, protocol: true }, inputs)
    const settings = { ...c, progress_enabled: false, coverage: { ...c.coverage, workbook_path: 'result-' + mode + '.xlsx' } }
    const expected = JSON.parse(execFileSync(bin, ['-'], { cwd: fixture, input: JSON.stringify(settings).replaceAll('"in/', '"') }))
    assert.deepEqual(result.summary.coverage_stats, expected.coverage_stats)
    assert.deepEqual(result.summary.overall_coverage, expected.overall_coverage)
    assert.equal(result.layers.length, mode === 'area' ? 15 : 5)
    for (const layer of result.layers) {
      const index = layer.id
      for (let point = 0; point < layer.size; point++) {
        const detail = run({ cmd: 'detail', index, point }).result
        assert.equal(run({ cmd: 'place', index, place: String(detail.cell[0]) }).result, point)
      }
    }
    assert.ok(result.rows.length)
    const [xlsx] = run({ cmd: 'export' }).outputs
    const native = unzipSync(readFileSync(sample('result-' + mode + '.xlsx')))
    const web = unzipSync(new Uint8Array(await xlsx.arrayBuffer()))
    assert.deepEqual(Object.keys(web).sort(), Object.keys(native).sort())
    for (const part of Object.keys(web)) assert.deepEqual(Buffer.from(web[part]), Buffer.from(native[part]), part)
    const info = {
      reference: 'SK 01',
      organization: 'Test',
      location: 'Skúšobná obec',
      scope: 'both',
      sources: true,
    }
    const [pdf] = run({ cmd: 'pdf', info, maps: [] }, fonts()).outputs
    assert.ok(pdf.size > 15000)
  })
}
test('Real measurement coordinates, reference grid, and local timestamps survive transfer', async () => {
  const run = await makeRuntime(module)
  const { result, chunks } = run(
    { cmd: 'observations', path: 'in/station.sqc', tech: '5g_nsa', names: {} },
    inputs,
  )
  const points = new Float64Array(chunks[0])
  assert.equal(points.length, result.size * 12)
  assert.ok(Number.isFinite(points[3]))
  assert.equal(points[4], 231001)
  assert.ok(Math.abs(points[6] - 48.14) < 0.01)
  const q = { cmd: 'grid', path: 'in/grid.csv', code: '' }
  assert.equal(run(q, inputs).result.count, 3)
  assert.equal(run({ ...q, point: [points[0], points[1]] }).result.id, 41)
  // As on desktop the reference grid only probes local views (<=25k centres).
  const area = [
    [points[0] - 400, points[1] - 400],
    [points[0] + 400, points[1] + 400],
  ]
  assert.equal(run({ ...q, area }).chunks[0].byteLength, 3 * 10 * 8)
  const [a, b] = ['2026-10-25T00:30:00Z', '2026-10-25T01:30:00Z'].map((t) =>
    run({ cmd: 'interval', time: Date.parse(t) }).result.join(' '),
  )
  assert.match(a, /\+02:00$/)
  assert.match(b, /\+01:00$/)
  assert.equal(run({ cmd: 'validateTime', window: { start: a, end: b } }).result, null)
  assert.throws(() => run({ cmd: 'validateTime', window: { start: b, end: a } }))
})
test('Switching scope or columns keeps the original result intact after an error', async () => {
  const run = await makeRuntime(module)
  const c = config('pokrytie')
  c.filter_paths = filters
  const { result } = run({ cmd: 'calculate', config: c }, inputs)
  assert.throws(() => run({ cmd: 'export', columns: { zones: [] } }), /stĺpec/)
  const a = run({ cmd: 'export', scope: 'any_network', columns: { zones: ['ID', 'MCC', 'MNC', 'Scope'] } })
  const csv = (await a.outputs[0].text()).trim().split(/\r?\n/)
  assert.equal(csv[0], 'ID;MCC;MNC;Scope')
  assert.equal(csv.length, result.summary.exported_zones + 1)
  const all = run({ cmd: 'export', scope: 'both' })
  assert.equal(
    (await all.outputs[0].text()).trim().split(/\r?\n/).length,
    result.summary.exported_rows + csv.length,
  )
  const original = run({ cmd: 'export', scope: 'operators' })
  assert.ok(!(await original.outputs[0].text()).includes('Scope'))
})
test('Invalid data produces a localized error without preventing a later import', async () => {
  const run = await makeRuntime(module)
  const f = 'in/žltá skúška.sqc'
  assert.throws(() => run({ cmd: 'preview', path: f }, { [f]: Buffer.from([1, 2, 3]) }))
  assert.equal(run({ cmd: 'preview', path: f }, { [f]: inputs['in/station.sqc'] }).result.length, 2)
  assert.equal(run({ cmd: 'filter', path: filters[0] }, inputs).result.set.MCC[0], 231)
  assert.throws(() => run({ cmd: 'filter', path: f }, { [f]: Buffer.from('broken') }), /filtra/)
})

test('Only selected TXT files affect assignments, even if stale files are present', async () => {
  const run = await makeRuntime(module)
  const files = { ...inputs, 'filters/old.txt': Buffer.from('broken'), 'filtre_5G/old.txt': Buffer.from('broken') }
  const c = config('pokrytie')
  const inspect = (filter_paths) => run({ cmd: 'inspect', config: { ...c, filter_paths } }, files).result
  for (const empty of [undefined, null, []]) {
    const r = inspect(empty)
    assert.equal(r.filters, 0)
    assert.deepEqual(r.networks, [[231, 1, 4]])
  }
  const custom = inspect(filters)
  assert.equal(custom.filters, 2)
  assert.deepEqual(custom.networks, [[231, 2, 4]])
  assert.deepEqual(inspect([]).networks, [[231, 1, 4]])
})

test('Single-use checked input yields fresh thresholds and exactly the same maps and CSV', async () => {
  const journey = {
    ...config('pokrytie'),
    input_file_paths: ['in/station.sqc'],
    coverage: { technology: '5g_nsa' },
  }
  const grid = {
    mode: 'area',
    input_file_paths: ['in/gsm.csv'],
    coverage: { technology: 'gsm', grid_file_path: 'in/grid.csv' },
  }
  for (const initial of [config('zony'), config('pokrytie'), config('frekvencie'), journey, grid]) {
    const run = await makeRuntime(module)
    initial.filter_paths = filters
    const reviewed = run({ cmd: 'inspect', config: initial, prepare: true }, inputs).result
    assert.ok(reviewed.prepared)
    const changed = { ...initial, rsrp_threshold: -88, sinr_threshold: 7 }
    if (initial.coverage) changed.coverage = { ...initial.coverage, building_db: 16, antenna_db: -1 }
    const q = { cmd: 'calculate', config: changed }
    const fresh = await makeRuntime(module)
    const direct = fresh(q, inputs).result
    const cached = run({ ...q, prepared: true }, inputs).result
    assert.deepEqual(cached, direct)
    for (const layer of cached.layers) {
      const cmd = { cmd: 'layer', index: layer.id }
      assert.deepEqual(run(cmd).chunks, fresh(cmd).chunks)
    }
    const files = async (f) => Promise.all(f({ cmd: 'export' }).outputs.map(blobBytes))
    assert.deepEqual(await files(run), await files(fresh))
    assert.throws(() => run({ ...q, prepared: true }, inputs), /znova vstupy/)
  }
})
test('Identify the invalid workbook without asking for the other inputs again', async () => {
  const run = await makeRuntime(module)
  for (const mode of ['points', 'area']) {
    const c = protocol(mode)
    c.coverage.template_path = mode === 'points' ? 'in/area.xlsx' : 'in/points.xlsx'
    for (const cmd of ['inspect', 'calculate']) {
      assert.throws(() => run({ cmd, config: c, protocol: true }, inputs), {
        input: 'template', message: /Šablóna XLSX/,
      })
    }
    assert.ok(run({ cmd: 'inspect', config: protocol(mode) }, inputs).result)
  }
})

test('Prevent stale reuse after a changed rule, changed recording or multi-radio template', async () => {
  const run = await makeRuntime(module)
  const c = { ...config('pokrytie'), filter_paths: filters }
  const stage = () => assert.ok(run({ cmd: 'inspect', config: c, prepare: true }, inputs).result.prepared)
  stage()
  assert.throws(
    () => run({ cmd: 'calculate', config: { ...c, filter_paths: [] }, prepared: true }, inputs),
    /pravidlá/,
  )
  stage()
  assert.throws(
    () =>
      run(
        { cmd: 'calculate', config: c, prepared: true },
        { ...inputs, [c.input_file_paths[0]]: Buffer.from('x') },
      ),
    /Zmenil sa vstup/,
  )
  assert.equal(run({ cmd: 'inspect', config: protocol('area'), prepare: true }, inputs).result.prepared, false)
})

test('SQC headers share bounded reads and no page survives another scan', async () => {
  const calls = []
  class Traced extends Uint8Array {
    subarray(from, to) {
      calls.push([from, to])
      return super.subarray(from, to)
    }
  }
  const path = 'in/station.sqc'
  const run = await makeRuntime(module)
  const archive = new Traced(inputs[path])
  const preview = (file) => run({ cmd: 'preview', path }, { [path]: file }).result
  const scans = preview(archive)
  assert.equal(scans.length, 2)
  assert.deepEqual(calls, [[0, archive.length]])
  calls.length = 0
  assert.throws(() => preview(new Traced(archive.length)), /SQC/)
  assert.deepEqual(calls, [[0, archive.length]])
  // The RSCMD lives between unrelated members, well away from the end
  // record. The preview should not read the entire archive into RAM.
  calls.length = 0
  const members = unzipSync(inputs[path])
  const padding = new Uint8Array(2 * 1024 * 1024)
  const large = new Traced(zipSync({ before: padding, ...members, after: padding }, { level: 0 }))
  assert.deepEqual(preview(large), scans)
  assert.ok(calls.length <= 4 && calls.every(([a, b]) => b - a <= 65557))
})

for (const mode of ['area', 'points']) {
  test('Reuse checked ' + mode + ' LTE anchors only for the same effective limits', async () => {
    let reads = 0
    class MeasuredFile extends Uint8Array {
      subarray(...args) {
        reads++
        return super.subarray(...args)
      }
    }
    const source = 'in/station.sqc'
    const files = { ...inputs, [source]: new MeasuredFile(inputs[source]) }
    const initial = {
      mode,
      input_file_paths: [source],
      filter_paths: [],
      coverage: {
        technology: '5g_nsa',
        radius_m: 100,
        ...(mode === 'area' ? { grid_file_path: 'in/grid.csv' } : {}),
        lte: { input_file_paths: [source] },
      },
    }
    for (const [which, fresh] of [
      ['unchanged', false], ['export', false], ['correction', true], ['threshold', true],
      ['quality', true], ['ignored', false], ['primary', false],
    ]) {
      const job = structuredClone(initial)
      if (which === 'primary') job.coverage.lte.power_threshold = -109
      if (which === 'ignored') job.coverage.lte.use_sinr = false
      const checked = await makeRuntime(module)
      const review = checked({ cmd:'inspect', config:job, prepare:true }, files).result
      assert.equal(review.blocked, null)
      assert.ok(review.prepared && reads > 0)
      reads = 0
      if (which === 'threshold') job.coverage.lte.power_threshold = -40
      if (which === 'primary') job.rsrp_threshold = -80
      if (which === 'quality' || which === 'ignored') job.coverage.lte.sinr_threshold = 20
      if (which === 'export') job.coverage_export = 'both'
      if (which === 'correction') job.coverage.building_db = 25
      const query = { cmd:'calculate', config:job }
      const result = checked({ ...query, prepared:true }, files).result
      assert.equal(reads > 0, fresh, which + ' should only read SQC again if anchors can change')
      const separate = await makeRuntime(module)
      assert.deepEqual(result, separate(query, inputs).result, which)
      for (const layer of result.layers) {
        const get = { cmd:'layer', index:layer.id }
        assert.deepEqual(checked(get).chunks, separate(get).chunks, which)
      }
      const bytes = r => Promise.all(r({ cmd:'export' }).outputs.map(blobBytes))
      assert.deepEqual(await bytes(checked), await bytes(separate), which)
    }
    const changed = await makeRuntime(module)
    assert.ok(changed({ cmd:'inspect', config:initial, prepare:true }, files).result.prepared)
    assert.throws(() => changed({ cmd:'calculate', config:initial, prepared:true },
      { ...files, [source]: inputs[source].subarray(1) }), /Zmenil sa vstup/)
  })
}
