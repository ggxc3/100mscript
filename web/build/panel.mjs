import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'

const web = fileURLToPath(new URL('../', import.meta.url))
const suffix = process.platform === 'win32' ? '.exe' : ''
const local = resolve(web, '../target/toolchain/local/bin/blood' + suffix)
const compiler = process.env.BLOOD || (existsSync(local) ? local : 'blood')
const env = { ...process.env, BLOOD_TOOLCHAIN: 'local', BLOOD_OFFLINE: '1' }
const libdir = execFileSync('rustc', ['--print', 'target-libdir'], { encoding: 'utf8' }).trim()
const linker = resolve(libdir, '../bin/gcc-ld/wasm-ld' + suffix)
if (!env.BLOOD_WASM_LD && existsSync(linker)) env.BLOOD_WASM_LD = linker
if (!execFileSync(compiler, ['--version'], { encoding: 'utf8', env }).startsWith('blood 0.0.28 '))
  throw Error('Use Blood 0.0.28 for the web UI.')
mkdirSync(resolve(web, '.cache'), { recursive: true })
execFileSync(compiler, [
  'build', '--offline', '--release', '--emit', 'cdylib',
  '--target', 'wasm32-unknown-unknown', '-o', resolve(web, '.cache/panel.wasm'),
], { cwd: resolve(web, 'panel'), stdio: 'inherit', env })
