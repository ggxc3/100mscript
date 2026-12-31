// Explicit opt-in only. Use aliases in the disposable test directory, which
// is never served by the loopback HTTP server. No source path, measurement,
// output hash or operator statistic is included in the saved timing data.
import assert from 'node:assert/strict'
import { constants, copyFileSync, statSync, symlinkSync } from 'node:fs'
import { extname, join, resolve } from 'node:path'
import { config, temp } from '../tests/fixtures.mjs'

function source(key, alias) {
  const file = resolve(process.env[key])
  assert.equal(extname(file).toLowerCase(), extname(alias), 'Wrong format for ' + key)
  assert.ok(statSync(file).isFile(), 'Expected a file for ' + key)
  const dest = join(temp, alias)
  if (process.platform === 'win32') {
    // Unprivileged Windows hosts do not generally allow file symlinks.
    copyFileSync(file, dest, constants.COPYFILE_EXCL)
  } else symlinkSync(file, dest)
  return alias
}

export function driveCases() {
  const { SQC_SOURCE, SQC_LTE_CSV, SQC_NR_CSV, MEASURE_CASE } = process.env
  assert.ok(SQC_SOURCE || SQC_LTE_CSV || SQC_NR_CSV,
    'Use SQC_SOURCE or both SQC_LTE_CSV and SQC_NR_CSV with --drive.')
  assert.equal(Boolean(SQC_LTE_CSV), Boolean(SQC_NR_CSV), 'Expected two CSV inputs')
  const jobs = []
  function add(name, settings, paths) {
    if (MEASURE_CASE && !name.includes(MEASURE_CASE)) return
    jobs.push({ name, config: { ...settings, filter_paths: [] }, paths, protocol: false, all: paths })
  }
  function nsa(nr, lte) {
    const task = config('pokrytie')
    task.input_file_paths = [nr]
    task.coverage.lte.input_file_paths = [lte]
    return task
  }
  const frequency = config('frekvencie')
  if (SQC_LTE_CSV) {
    const lte = source('SQC_LTE_CSV', 'lte.csv')
    const nr = source('SQC_NR_CSV', 'nr.csv')
    add('CSV NSA', nsa(nr, lte), [nr, lte])
    add('CSV LTE + NR', {
      ...frequency,
      frequency_inputs: [
        { file_path: lte, technology: 'lte', frequency_column: 'Frequency' },
        { file_path: nr, technology: '5g', frequency_column: 'SSRef' },
      ],
    }, [nr, lte])
  }
  if (SQC_SOURCE) {
    const file = source('SQC_SOURCE', 'drive.sqc')
    add('SQC NSA', nsa(file, file), [file])
    add('SQC LTE + NR', {
      ...frequency, input_file_paths: [file], frequency_inputs: [],
    }, [file])
  }
  return jobs
}
