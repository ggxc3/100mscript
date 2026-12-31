// Compare TXT group boundaries, assignments and Slovak error diagnostics
// through the same filter import endpoint as the browser's file picker.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { makeRuntime } from '../src/runtime.mjs'
import { root } from './reference.mjs'

const baseline = resolve(root, process.env.MEASURE_BASELINE || join(process.env.CARGO_TARGET_DIR || 'target', 'baseline'))
const runtimes = await Promise.all([baseline, join(root, 'web/dist')].map(async (dir) =>
  makeRuntime(await WebAssembly.compile(readFileSync(join(dir, 'measure.wasm'))))))
const path = 'rules/1/Skúšobný.txt'
let accepted = 0, rejected = 0

function check(text) {
  const versions = runtimes.map((run) => {
    try {
      return { rule: run({ cmd: 'filter', path }, { [path]: Buffer.from(text) }).result }
    } catch (error) {
      return { error: error.message }
    }
  })
  assert.deepEqual(versions[1], versions[0], JSON.stringify(text))
  if (versions[0].rule) accepted++
  else rejected++
}

for (const value of [
  '123', '-9,1', '-0.1234', '-0', '-0,', '-.13', '11.', '1-2', '-2 - -44,0', '1 ---1', '1 - 2+',
  '1-2-3', '1--', '1, 2', '2 3', '4_E', ' ', '', '-', '00', '.5-1', '1.-2', '1.25 -1.5', '+-2',
  '1e10', '١', '²', '１２', '1;', '1\u00a0-\u00a02', '1\v-\v2', '1\t -\n-6', '5.0000000000000001111',
  '9'.repeat(350), '0.' + '0'.repeat(325) + '1', '١-24', '10-٢',
]) {
  for (const key of ['MCC', 'RSRP', 'q(x)', 'x y', 'Žilina', 'a"b', 'X(;', '-', '']) {
    check('"MNC"=3; ("' + key + '" = ' + value + ')')
    check('"' + key + '"=' + value + '; "MCC"=123')
  }
}
for (const field of ['a','Frequency','freq','MNC','MCC','X (Test)','Y)','{}','X;Y','A"B','Šírka']) {
  for (const op of ['AND',';',' OR ',' \tAnd  ','aNd','-','AND OR','ANDOR','OrAnd',' AND ; OR','','\v','\u0085','\u202f','\uFEFF']) {
    for (const [a, b, c] of [
      ['','',''], ['(',')(',')'], ['((','(', '))'], ['((',')',' )'], ['(',') OR (',')'],
      ['(;(','); OR; (','); )'], ['(','()',')'], ['','()',''], ['[',')',']'],
    ]) check('"MNC"=6; ' + a + '"MCC"=231' + b + op + '"' + field + '"=806000000' + c)
  }
}
check('<query>"MNC"=3; ' + Array.from({length: 100}, (_, i) => '("PCI"=' + i + ')').join(' OR ') + '</query>')
assert.ok(accepted && rejected)
console.log('Matching TXT imports:', accepted, 'accepted,', rejected, 'rejected')
