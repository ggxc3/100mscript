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

function coordinates(mac, web) {
  // The generated benchmark fields are unquoted ASCII. Reject any other
  // record format instead of silently consuming quoted or multiline data.
  assert.ok(!mac.includes(34) && !web.includes(34))
  const lines = mac.toString().split('\n')
  const browser = web.toString().split('\n')
  assert.equal(lines.length, browser.length)
  assert.equal(lines[0], browser[0])
  const header = lines[0].split(';')
  const digits = new Map([['Longitude',8],['Latitude',8],['X_SJTSK',3],['Y_SJTSK',3]])
  const changes = []
  for (let i=1;i<lines.length;i++) {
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
      changes.push({ row: i+1, segment: a[0], field, desktop: a[j], web: b[j] })
    }
  }
  assert.ok(changes.length > 0)
  return changes
}

export async function compareReferenceHosts(work, temp, ref, ext, nativeFiles, webFiles) {
  assert.equal(process.platform, 'darwin')
  assert.equal(work.name,'CSV NSA')
  assert.equal(nativeFiles.length,2)
  assert.equal(webFiles.length,2)
  assert.equal(nativeFiles[1],webFiles[1], 'Different statistics')
  const config = {
    ...work.config,
    output_zones_file_path:'reference-zones.csv',
    output_stats_file_path:'reference-stats.csv',
  }
  execFileSync(join(ref,'measure'+ext), ['-'], { cwd:temp, input:JSON.stringify(config), stdio:'pipe' })
  const mac = readFileSync(join(temp,config.output_zones_file_path))
  assert.equal(sha(mac),nativeFiles[0], 'Native CLI does not match the timed native engine')

  const run = await baselineRuntime(await WebAssembly.compile(readFileSync(join(ref,'measure.wasm'))))
  const inputs = Object.fromEntries(work.all.map(path => [path,readFileSync(join(temp,path))]))
  const {result: review} = run({cmd:'inspect',config:work.config,prepare:true}, inputs)
  assert.equal(review.blocked,null)
  run({cmd:'calculate',config:work.config,prepared:review.prepared,protocol:false}, inputs)
  const {outputs} = run({cmd:'export'})
  const web = Buffer.from(await outputs[0].arrayBuffer())
  assert.equal(sha(web),webFiles[0], 'WASM replay does not match the timed browser engine')
  return { webFiles, changes: coordinates(mac,web) }
}
