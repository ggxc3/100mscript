import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { unzipSync } from 'fflate'
import { baselineRuntime } from './snapshot.mjs'
import { makeRuntime } from '../src/runtime.mjs'
import { root, temp } from '../tests/fixtures.mjs'

// Bind the semantic check to the files produced by every timed iteration,
// even on a native-only run. An unrelated difference in XLSX bytes cannot
// silently count as a successful comparison.
export async function verifyWorkbook(work, builds) {
  assert.ok(work.protocol && ['XLSX', 'XLSX stations'].includes(work.name))
  const paths = [join(temp, work.all.find(name => name.endsWith('.xlsx')))]
  const inputs = Object.fromEntries(work.all.map(k => [k, readFileSync(join(temp,k))]))
  for (const [factory, { wasm, hashes }] of [[baselineRuntime, builds.baseline], [makeRuntime, builds.blood]]) {
    const run = await factory(await WebAssembly.compile(readFileSync(wasm)))
    const config = work.config
    const {result: review} = run({cmd:'inspect',config,prepare:true}, inputs)
    assert.equal(review.blocked,null)
    run({cmd:'calculate',config,prepared:review.prepared,protocol:true}, inputs)
    const {outputs} = run({cmd:'export'})
    assert.equal(outputs.length,1)
    const raw = Buffer.from(await outputs[0].arrayBuffer())
    const parts = unzipSync(raw)
    const sha = createHash('sha256')
    for (const name of Object.keys(parts).sort()) sha.update(name).update(parts[name])
    assert.deepEqual([sha.digest('hex')], hashes, 'Workbook replay differs from the measured file')
    const file = join(temp,'verified-'+paths.length+'.xlsx')
    writeFileSync(file,raw)
    paths.push(file)
  }
  const python = process.env.PYTHON || (process.platform === 'win32' ? 'python' : 'python3')
  const cells = Number(execFileSync(python,[join(root,'web/bench/workbook.py'),...paths],{encoding:'utf8'}))
  assert.ok(cells > 0)
  return cells
}
