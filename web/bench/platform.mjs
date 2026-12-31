// Diagnostic for the old Mac vs WASI rounding difference on a long route.
// Never permit a changed byte between the old and new builds on one host.
// Only the two *original* binaries participate in this extra comparison.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { baselineRuntime } from './snapshot.mjs'

const sha = data => createHash('sha256').update(data).digest('hex')

function coordinates(mac, web, frequencies) {
  // The generated benchmark fields are unquoted ASCII. Reject any other
  // record format instead of silently consuming quoted or multiline data.
  assert.ok(!mac.includes(34) && !web.includes(34))
  const lines = mac.toString().split('\n')
  const browser = web.toString().split('\n')
  assert.equal(lines.length, browser.length)
  // Legacy frequency exports start with an empty line. Only the segment
  // position is derived. Input GPS, channel, network and all radio values
  // must be byte-identical across platforms as well as across builds.
  const at = frequencies ? 1 : 0
  if (frequencies) assert.equal(lines[0], '')
  for (let i = 0; i <= at; i++) assert.equal(lines[i], browser[i])
  const header = lines[at].split(';')
  const segment = frequencies ? header.indexOf('Usek') : 0
  assert.ok(segment >= 0)
  const digits = new Map(frequencies ? [['Usek_longitude', 6], ['Usek_latitude', 6]]
    : [['Longitude',8],['Latitude',8],['X_SJTSK',3],['Y_SJTSK',3]])
  const changes = []
  for (let i=at+1;i<lines.length;i++) {
    if (lines[i] === browser[i]) continue
    const a = lines[i].split(';')
    const b = browser[i].split(';')
    assert.equal(a.length, header.length)
    assert.equal(b.length, header.length)
    for (let j=0;j<a.length;j++) {
      if (a[j] === b[j]) continue
      const field = header[j]
      assert.ok(digits.has(field), 'Different non-coordinate column ' + field)
      const valid = new RegExp('^-?[0-9]+\\.[0-9]{' + digits.get(field) + '}$')
      assert.match(a[j], valid)
      assert.match(b[j], valid)
      const diff = BigInt(a[j].replace('.','')) - BigInt(b[j].replace('.',''))
      assert.ok(diff === 1n || diff === -1n, 'More than one unit of the last printed decimal')
      changes.push({ row: i+1, segment: a[segment], field, desktop: a[j], web: b[j] })
    }
  }
  assert.ok(changes.length > 0)
  return changes
}

export async function compareReferenceHosts(work, temp, ref, ext, nativeFiles, webFiles) {
  assert.equal(process.platform, 'darwin')
  const frequencies = work.name === 'CSV LTE + NR'
  assert.ok(work.name === 'CSV NSA' || work.name === 'SQC NSA' || frequencies)
  assert.equal(!!work.config.frequency_mode_enabled, frequencies)
  assert.equal(nativeFiles.length,2)
  assert.equal(webFiles.length,2)
  assert.equal(nativeFiles[1],webFiles[1], frequencies ? 'Different LTE file' : 'Different statistics')
  const config = {
    ...work.config,
    ...(frequencies
      ? { frequency_5g_output_path: 'reference-nr.csv', frequency_lte_output_path: 'reference-lte.csv' }
      : { output_zones_file_path:'reference-zones.csv', output_stats_file_path:'reference-stats.csv' }),
  }
  execFileSync(join(ref,'measure'+ext), ['-'], { cwd:temp, input:JSON.stringify(config), stdio:'pipe' })
  const mac = readFileSync(join(temp, frequencies ? config.frequency_5g_output_path : config.output_zones_file_path))
  const other = readFileSync(join(temp, frequencies ? config.frequency_lte_output_path : config.output_stats_file_path))
  assert.equal(sha(other), nativeFiles[1], 'Second CLI export changed')
  assert.equal(sha(mac),nativeFiles[0], 'Native CLI does not match the timed native engine')

  const run = await baselineRuntime(await WebAssembly.compile(readFileSync(join(ref,'measure.wasm'))))
  const inputs = Object.fromEntries(work.all.map(path => [path,readFileSync(join(temp,path))]))
  const {result: review} = run({cmd:'inspect',config:work.config,prepare:true}, inputs)
  assert.equal(review.blocked,null)
  run({cmd:'calculate',config:work.config,prepared:review.prepared,protocol:false}, inputs)
  const {outputs} = run({cmd:'export'})
  const web = Buffer.from(await outputs[0].arrayBuffer())
  assert.equal(sha(web),webFiles[0], 'WASM replay does not match the timed browser engine')
  assert.equal(sha(Buffer.from(await outputs[1].arrayBuffer())), webFiles[1], 'Second browser export changed')
  return { webFiles, changes: coordinates(mac,web,frequencies) }
}
