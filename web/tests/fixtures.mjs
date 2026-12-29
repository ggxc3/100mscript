import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export const root = fileURLToPath(new URL('../../', import.meta.url))
export const build = join(root, 'web', 'dist')
export const temp = mkdtempSync(join(tmpdir(), 'measure-web-'))
export function browserOptions(target) {
  const options = { headless: true }
  if (process.env.MEASURE_CHANNEL) options.channel = process.env.MEASURE_CHANNEL
  // Local Firefox on a Mac with no existing profiles needs an Application
  // Support directory in addition to Playwright's own temporary profile.
  if (target === 'firefox' && process.platform === 'darwin') {
    const firefoxHome = join(temp, 'firefox-home')
    // Let the test own the disposable folders from the start. Otherwise
    // the OS creates them as protected home folders during the first run.
    for (const dir of ['Library/Application Support/Firefox/Profiles', 'Documents', 'Downloads']) {
      mkdirSync(join(firefoxHome, dir), { recursive: true })
    }
    options.env = { ...process.env, CFFIXED_USER_HOME: firefoxHome }
  }
  return options
}
export const fixture = join(temp, 'cases')
export const bin = resolve(
  root,
  process.env.CARGO_TARGET_DIR || 'target',
  'debug',
  process.platform === 'win32' ? 'measure.exe' : 'measure',
)
export const example = (name) => join(root, 'examples', name)
export const sample = (name) => join(fixture, name)
export const config = (name) => JSON.parse(readFileSync(example(name + '.json')))
export function generate() {
  execFileSync(
    'cargo',
    [
      'test',
      '--quiet',
      '--locked',
      '--no-default-features',
      '--test',
      'regression',
      'web_workbook_parity_fixtures',
    ],
    {
      cwd: root,
      env: { ...process.env, MEASURE_WEB_FIXTURES: fixture },
    },
  )
}
export function dispose() {
  rmSync(temp, { recursive: true, force: true, maxRetries: 4 })
}
export function load() {
  const files = {}
  for (const [rel, base, allowed] of [
    ['examples', join(root, 'examples'), /^meranie_(5g|lte)\.csv$/],
    ['filters', join(root, 'filters'), /^Filter_pre_231-.*\.txt$/],
    ['filtre_5G', join(root, 'filtre_5G'), /^Filter_pre_231-.*\.txt$/],
    ['in', fixture, /\.(csv|sqc|xlsx)$/],
  ])
    for (const name of readdirSync(base)
      .filter((n) => allowed.test(n))
      .sort())
      files[rel + '/' + name] = readFileSync(join(base, name))
  return files
}
export function protocol(mode) {
  return {
    mode,
    input_file_paths: ['in/station.sqc'],
    filter_paths: [],
    coverage: {
      technology: '5g_nsa',
      template_path: 'in/' + mode + '.xlsx',
      radius_m: 100,
      municipality: 'Skúšobná obec',
      building_db: 10,
      ...(mode === 'area'
        ? { grid_file_path: 'in/grid.csv', gsm: { input_file_paths: ['in/gsm.csv'], power_threshold: -98 } }
        : {}),
    },
  }
}
