// Static, same-origin build. Only explicitly named resources can enter dist.
import './panel.mjs'
import { build } from 'esbuild'
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync, existsSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { homedir } from 'node:os'
import { resolve } from 'node:path'

process.chdir(fileURLToPath(new URL('../', import.meta.url)))
const fast = process.argv.includes('--ui-only')
const run = (bin, args) => execFileSync(bin, args, { stdio: 'inherit' })
const version = readFileSync('../Cargo.toml', 'utf8').match(/^version = "([^"]+)"/m)[1]
const wasm = resolve('..', process.env.CARGO_TARGET_DIR || 'target', 'wasm32-wasip1/browser/measure-web.wasm')
// Rust panics can contain absolute file! paths from dependencies. Keep local
// build directories and developer usernames out of the public binary.
const flags =
  process.env.CARGO_ENCODED_RUSTFLAGS?.split('\x1f') ?? (process.env.RUSTFLAGS || '').split(/\s+/).filter(Boolean)
for (const [dir, to] of [
  [homedir(), '/home/build'],
  [process.env.CARGO_HOME, '/cargo'],
  [resolve('..'), '/100mscript'],
]) {
  if (dir) flags.push('--remap-path-prefix=' + dir + '=' + to)
}
// WASM SIMD is available in all supported modern browsers.
flags.push('-C', 'target-feature=+simd128')
process.env.CARGO_ENCODED_RUSTFLAGS = flags.join('\x1f')
if (!fast || !existsSync(wasm)) {
  run('cargo', [
    'build',
    '--locked',
    '--target',
    'wasm32-wasip1',
    '--no-default-features',
    '--features',
    'web',
    '--bin',
    'measure-web',
    '--profile',
    'browser',
  ])
}
mkdirSync('dist', { recursive: true })
if (!fast || !existsSync('dist/atlas/index.json')) run(process.env.PYTHON || 'python3', ['build/atlas.py'])
copyFileSync(wasm, 'dist/measure.wasm')
// The tab icon does not need the 1024 px desktop artwork. Reuse its
// existing 256 px PNG from the multi-resolution app icon without resizing
// or adding another image dependency to the web build.
function favicon() {
  const ico = readFileSync('../assets/icon.ico')
  const end = 6 + 16 * ico.readUInt16LE(4)
  for (let i = 6; i < end; i += 16) {
    // A zero width or height in an ICO directory entry means 256 pixels.
    if (ico[i] !== 0 || ico[i + 1] !== 0) continue
    const offset = ico.readUInt32LE(i + 12)
    const size = ico.readUInt32LE(i + 8)
    const png = ico.subarray(offset, offset + size)
    if (png.length === size && png.readBigUInt64BE() === 0x89504e470d0a1a0an) return png
  }
  throw Error('V ikone aplikácie chýba PNG pre web s rozmermi 256 × 256.')
}
writeFileSync('dist/icon.png', favicon())
const assets = [
  'area.svg',
  'route.svg',
  'points.svg',
  'hills.svg',
  'tunely.json',
  'fonts/InterVariable.ttf',
  'fonts/Inter-LICENSE',
  'Blood-LICENSE.txt',
]
for (const name of assets) copyFileSync('../assets/' + name, 'dist/' + name.split('/').pop())
const common = {
  absWorkingDir: process.cwd(),
  external: ['./InterVariable.ttf'],
  loader: { '.wasm': 'binary' },
  bundle: true,
  format: 'esm',
  target: 'es2022',
  minify: true,
  legalComments: 'inline',
  define: { __VERSION__: JSON.stringify(version) },
  jsx: 'automatic',
  jsxImportSource: 'preact',
}
await build({ ...common, entryPoints: { app: 'src/app.tsx', compute: 'src/worker.mjs' }, outdir: 'dist' })
copyFileSync('index.html', 'dist/index.html')
const publicFiles = [
  'index.html',
  'app.js',
  'app.css',
  'compute.js',
  'measure.wasm',
  'icon.png',
  ...assets.map((path) => path.split('/').pop()),
  'atlas/index.json',
  'atlas/ODbL.txt',
]
const hash = createHash('sha256')
const manifest = publicFiles.map((name) => {
  const bytes = readFileSync('dist/' + name)
  hash.update(bytes)
  // The host can add its own browser check to the HTML. All other
  // resources, including the atlas index, must be byte-identical.
  return [name, name === 'index.html' ? '' : 'sha256-' + createHash('sha256').update(bytes).digest('base64')]
})
const sw = readFileSync('src/service-worker.js', 'utf8')
const buildId = hash.update(sw).digest('hex').slice(0, 16)
writeFileSync('dist/sw.js', sw.replace('__BUILD__', buildId).replace('__FILES__', JSON.stringify(manifest)))
const allowed = new Set([...publicFiles, 'sw.js', 'atlas', '.openai'])
for (const name of readdirSync('dist')) {
  if (!allowed.has(name)) throw Error('Neznámy súbor v dist/' + name)
}
const atlas = JSON.parse(readFileSync('dist/atlas/index.json', 'utf8'))
const parts = new Set(['index.json', 'ODbL.txt', ...atlas.chunks.map(([name]) => name)])
for (const name of readdirSync('dist/atlas')) if (!parts.delete(name)) throw Error('Neznáma časť mapy ' + name)
if (parts.size) throw Error('Chýbajú časti mapy')
console.log('100mscript ' + version + ' • ' + buildId)
