// Trusted local release, prepared by scripts/blood_reference.py. Each worker
// must use its own host bindings because its WebAssembly ABI can change.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { root } from './reference.mjs'

const env = process.env
export const targetDir = resolve(root, env.MEASURE_TARGET_DIR || 'target')
export const refdir = resolve(root, env.MEASURE_BASELINE || join(targetDir, 'baseline'))
const info = JSON.parse(readFileSync(join(refdir,'reference.json'),'utf8'))
export const reference = info.ref
assert.match(reference,/^[a-f0-9]{40}$/)
const ext = process.platform === 'win32' ? '.exe' : ''
const required = ['app.js','app.css','index.html','compute.js','measure.wasm','runtime.mjs','measure'+ext,'compare_web'+ext]
if (Object.hasOwn(info.sha256,'wasi.mjs')) required.push('wasi.mjs')
for (const name of required) {
  const digest = info.sha256[name]
  assert.ok(digest, 'Missing ' + name + '. Prepare a complete reference with scripts/blood_reference.py')
  assert.equal(createHash('sha256').update(readFileSync(join(refdir,name))).digest('hex'), digest,
    'Changed reference file: ' + name)
}
export const baselineRuntime = (await import(pathToFileURL(join(refdir,'runtime.mjs')).href)).makeRuntime
