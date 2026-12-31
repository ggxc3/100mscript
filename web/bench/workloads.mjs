// Reproducible fixtures for the desktop, browser and Blood comparisons.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { root, temp, config, sample, protocol, syntheticRules } from '../tests/fixtures.mjs'

const file = (name) => join(temp, name)
const env = process.env
export function generateCsv(nr, csvSize) {
  const name = nr ? 'meranie_5g.csv' : 'meranie_lte.csv'
  const head = readFileSync(join(root, 'examples', name), 'utf8').split(/\r?\n/)[0]
  const pad = (i) => String(i).padStart(2, '0')
  const rows = [head]
  for (let i = 0; i < csvSize; i++) {
    const sec = Math.floor(i / 5)
    const time =
      pad((8 + Math.floor(sec / 3600)) % 24) +
      ':' +
      pad(Math.floor(sec / 60) % 60) +
      ':' +
      pad(sec % 60) +
      '.' +
      (i % 5) * 2 +
      '00'
    const lon = (17.1 + Math.abs((i % 16000) - 8000) * 0.00005).toFixed(6)
    const network = [1, 2, 3, 6][Math.floor(i / 4) % 4]
    const common = (10 + Math.floor((sec + 28800) / 86400)) + '.9.2026;' + time + ';48.14;' + lon + ';231;' + network + ';' + (i % 71) + ';'
    const signal = -74 - (i % 48) + ';' + (18 - (i % 26))
    rows.push(
      common +
        (nr
          ? '424000;2120000000;' + signal
          : '6300;806000000;' + signal + ';' + (i % 7 ? 'yes' : 'no') + ';231/0' + network),
    )
  }
  writeFileSync(file('examples/' + name), rows.join('\r\n') + '\r\n')
}
export function cases(native, csvSize, sqcSize, extended = false, withRules = true) {
  const rules = withRules ? Object.keys(syntheticRules()) : []
  const csv = ['examples/meranie_5g.csv', 'examples/meranie_lte.csv']
  mkdirSync(file('examples'))
  generateCsv(true, csvSize)
  generateCsv(false, csvSize)
  const sqc = 'in/drive.sqc'
  mkdirSync(file('in'))
  writeFileSync(file(sqc), execFileSync(native, [String(sqcSize)], { cwd: temp, maxBuffer: 160 * 1024 * 1024 }))
  for (const name of ['area.xlsx', 'station.sqc', 'gsm.csv', 'grid.csv'])
    copyFileSync(sample(name), file('in/' + name))
  const nsa = config('pokrytie')
  const lane = structuredClone(nsa)
  lane.input_file_paths = [sqc]
  lane.coverage.lte.input_file_paths = [sqc]
  if (extended) copyFileSync(sample('points.xlsx'), file('in/points.xlsx'))
  const tasks = [
    ['CSV NSA', nsa, csv],
    ['CSV LTE + NR', config('frekvencie'), csv],
    ['SQC NSA', lane, [sqc]],
    ['XLSX', protocol('area'), ['in/station.sqc', 'in/gsm.csv'], ['in/grid.csv', 'in/area.xlsx']],
  ]
  if (extended) {
    const grid = ['ID,POCET_OBYV,X_UTM,Y_UTM,KOD_OBEC']
    for (let i = 0; i < 252000; i++) {
      const x = 190000 + (i % 600) * 100
      const y = 5319000 + Math.floor(i / 600) * 100
      grid.push([i, i % 30, x, y, i % 9 === 0 ? '0010' : '0090'].join(','))
    }
    writeFileSync(file('in/large.csv'), grid.join('\n') + '\n')
    const area = structuredClone(nsa)
    area.mode = 'area'
    area.coverage.grid_file_path = 'in/large.csv'
    const points = structuredClone(nsa)
    points.mode = 'points'
    points.coverage.radius_m = 2000
    tasks.push(
      ['CSV zones', config('zony'), csv],
      ['CSV squares', { ...nsa, zone_mode: 'center', coverage_export: 'both' }, csv],
      ['CSV area 252k', area, csv, ['in/large.csv']],
      ['CSV station', points, csv],
      ['XLSX stations', protocol('points'), ['in/station.sqc'], ['in/points.xlsx']],
    )
  }
  return tasks
    .filter(([name]) => !env.MEASURE_CASE || name.includes(env.MEASURE_CASE))
    .map(([name, config, paths, extra = []]) => {
      config.filter_paths = rules
      return { name, config, paths, protocol: name.startsWith('XLSX'), all: [...paths, ...extra, ...rules] }
    })
}
