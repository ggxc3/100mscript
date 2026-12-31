// Compare the actual form and its errors with the JS implementation in the
// pinned reference. Never run this script on a user's real settings or files.
import assert from 'node:assert/strict'
import { loadBoth } from './reference.mjs'
const models = await loadBoth("export * from './model'")
let count = 0
function compare(f, label) {
  const responses = models.map((model) => {
    try { return { ok: f(model) } } catch (e) { return { error: e.message } }
  })
  assert.deepEqual(responses[1], responses[0], label)
  count++
}

function source(app, name, tech, sqc = false) {
  const file = new File([new Uint8Array(10)], name, { lastModified: 1 })
  const s = app.createSource(file)
  s.encoding = 'cp1250'
  s.scans = (sqc ? ['lte', '5g'] : [tech]).map((technology) => ({
    schema: {technology, columns: ['Date','Time','MCC','MNC','SS-RSRP','SS-SINR','Frequency']},
    frequency: {mcc: 'MCC'}, legacy: {rsrp: 'SS-RSRP'}, lte: {}, gsm: {}, '5g_sa': {}, '5g_nsa': {},
  }))
  s.tech = sqc ? 'both' : tech
  s.hz = 'Frequency'
  return s
}

function form(app, task, tech, style, fault) {
  const j = new app.Job(task)
  const sqc = style === 'sqc'
  j.params.tech = tech
  j.params.mobile = task === 'zones' && style !== 'one'
  j.params.empty = j.params.custom = style !== 'one'
  j.params.operators = '231:1\u202f 231:02:013\n231:3:\t231:6'
  j.params.nrColumn = '\u2002 NR \u2009'
  j.params.antenna = '−2,5'
  j.params.speed = style === 'many' ? '\u00a086.\ufeff' : '\u2002'
  j.params.gsmSch = style === 'many'
  j.params.bandwidth = ['0', '1,4']
  j.params.lteQuality = j.params.checkQuality = style !== 'one'
  j.params.db = j.params.preferPassing = j.params.contiguous = true
  j.params.geometry = style === 'sqc' ? 'original' : 'segments'
  j.mapping = { '5g_nsa': {rsrp:'SS-RSRP'}, anchor: { nr: 'abc', mcc: 'MCC' }, lte: { rsrp:'r' } }
  j.span = [0, 115]
  j.main = [source(app, sqc ? 'p.sqc' : 'prvý.csv', '5g', sqc)]
  if (style === 'many') j.main.push(source(app,'ďalší.csv','lte'))
  if (!sqc) j.lte = j.main.map((_, i) => source(app,'lte' + i + '.csv','lte'))
  j.grid = source(app,'mriezka.csv','')
  j.template = source(app,'obec.xlsx','')
  j.gsm = [source(app,'gsm.csv','gsm')]
  j.code = '\uFEFF 0014 \u202f'
  j.place = '\u3000 Bratislava \u00a0'
  j.cuts = [{start:'15.09.2026 10:00:00', end:'15.09.2026 10:01:00'}]
  j.paused = style === 'sqc'
  j.rules = ['a.txt', 'b.txt'].map(path => ({ path, rule: {}, enabled: true }))
  fault?.(j)
  return j
}

const faults = [
  undefined, j => {j.main = []}, j => {j.grid = undefined}, j => {j.gsm = []},
  j => {j.template = undefined}, j => {j.lte.pop()}, j => {j.main[0].error = 'Nesprávny súbor.'},
  j => {j.main[0].scans = []}, j => {j.main[0].tech = ''}, j => {j.main[0].hz = ''},
  j => {j.main.push(j.main[0])}, j => {j.rules[0] = { path: 'a.txt', enabled: false, error: 'Chyba.' }},
  j => {j.params.operators = '231'}, j => {j.params.operators = ''}, j => {j.params.size = '-1'},
  j => {j.params.bandwidth = ['-1','1']}, j => {j.params.tolerance = '0.5'},
  j => {j.params.building = 'štyri'}, j => {j.params.radius = '0'},
]
for (const task of ['coverage','area','points','zones','frequencies','areaReport','stationReport']) {
  for (const tech of ['gsm','lte','5g_sa','5g_nsa']) {
    for (const style of ['sqc','one','many']) {
      for (const [i, fault] of faults.entries()) {
        const label = [task,tech,style,i].join(' ')
        compare((app) => {
          const j = form(app,task,tech,style,fault)
          j.setRules(style === 'sqc', 'b.txt')
          j.setRules(style !== 'one', 'a.txt')
          j.setRules(true, 'discarded.txt')
          const tracks = j.scans().map(({src,tech,names}) => [src.path,tech,names])
          const enabled = j.enabled.map(r => r.path), inactive = j.inactive
          j.infer()
          j.setColumn(j.mapKey,'rsrp','SS-RSRP')
          const pair = { ...j.mapping[j.mapKey] }
          j.setColumn(j.mapKey,'rsrp','RSRP')
          const missing = { ...j.mapping[j.mapKey] }
          return { tracks,enabled,inactive,tech:j.tech,stream:j.params.stream,pair,missing }
        }, label + ' import and mapping')
      }
      for (const [i, fault] of faults.entries()) {
        const label = [task,tech,style,i].join(' ')
        compare((app) => form(app,task,tech,style,fault).validate(), label + ' validate')
        compare((app) => form(app,task,tech,style,fault).config(), label + ' config')
        compare((app) => {
          const j = form(app,task,tech,style,fault)
          j.setRules(false, 'b.txt')
          const first = j.reviewKey
          j.params.antenna = '3'
          j.params.power = '-119'
          j.params.thresholds.lte.quality = '-13'
          j.place = 'Pezinok'
          const second = j.reviewKey
          j.setRules(true, 'b.txt')
          const third = j.reviewKey
          // The pre-port UI inserted "nr" before "mcc" in some mappings.
          // Compare all fields, and test the exact equality used by the UI.
          return [j.mode, j.protocol, j.coverage, j.needsGsm, first === second, second === third,
            ...[first, second, third].map((s) => s && JSON.parse(s))]
        }, label + ' review and companion files')
      }
    }
  }
}
for (const raw of ['12',' −10,5 ','+.12','0.', '0', '00.10', '1,2.3', '1e10', '1 2', '', '+', ',',
                   '\ufeff\u00a0−12,5\u2003','03\u2029','\u0085-2.5','-0','-.00','0x42','−','abc','NaN','Infinity','9007199254740991','9007199254740992','9'.repeat(500)]) {
  for (const min of [undefined,0,Number.MIN_VALUE]) {
    for (const integer of [true,false])
      compare((app) => app.decimal(raw,'Hodnota',min,integer), raw)
  }
}
console.log('Matching original web form configs, validation and decimal cases:', count)

// The browser owns Unicode normalization. The panel checks collisions,
// legal extensions, path boundaries and byte limits after normalization.
globalThis.window = {}
globalThis.document = { baseURI: 'http://localhost/' }
Object.defineProperty(globalThis, 'localStorage', { value: { getItem: () => null } })
const versions = await loadBoth("export {nameFor} from './exports'; export {ui} from './state'", {
  'web/src/exports.tsx': 'nameFor',
})
let filenames = 0
for (const name of ['', '.', '..', '.hidden', 'a;b', '\u0000', 'údaj', 'údaj.CSV', 'ÚDAJ', 'u\u0301daj',
                    'Záznam (1)', 'správa.XLSX', 'foo.bar', 'x'.repeat(251), 'x'.repeat(252), 'ľ'.repeat(126),
                    'čo/čo', '  a b  ', 'a:b', 'a?b','\\server\\file', 'síť.PdF', '|', 'a<b>c', 'a"b', 'foo*']) {
  for (const ext of ['csv', 'xlsx', 'pdf']) {
    const actual = versions.map(({ ui, nameFor }) => {
      ui.current.last = { source: { files: [{ file: { name: 'údaj.csv' } }] } }
      try { return { result: nameFor(name,ext) } } catch (e) { return { error:e.message } }
    })
    assert.deepEqual(actual[1],actual[0],name)
    filenames++
  }
}
console.log('Matching reference export filenames:',filenames)
