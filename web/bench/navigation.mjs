// Compare snapshots of the public job and controller APIs, including
// dialogs, paused jobs, workspace changes and explicit CSV choices.
import assert from 'node:assert/strict'
import { loadBoth } from './reference.mjs'
globalThis.window = {}
globalThis.document = { baseURI:'http://localhost/', querySelector:() => null }
Object.defineProperty(globalThis,'localStorage',{ value:{ getItem:() => null } })
const impl = await loadBoth("export {Controller,Result} from './state'; export {Job} from './model'")
const tasks = ['coverage', 'area', 'points', 'zones', 'frequencies', 'areaReport', 'stationReport']
const pages = ['home', 'files', 'check', 'settings', 'results', 'columns', 'time', 'rules',
  'map', 'export', 'pdf', 'help', 'log', 'reset', 'about']
const radio = ['gsm','lte','5g_sa','5g_nsa']
const bool = [false,true]
let cases = 0

function check(run, explanation) {
  const values = impl.map(run)
  assert.deepEqual(values[1],values[0],JSON.stringify(explanation))
  cases++
}
for (const from of pages) for (const to of pages) for (const remember of bool) for (const busy of bool) {
  check(({Controller}) => {
    const c = new Controller()
    c.page = from
    c.resume = ['check','time','help']
    c.step = 3
    c.progress = busy ? {} : undefined
    c.error = 'message'
    c.go(to, remember)
    const result = () => [c.page, c.resume.slice(), c.step, c.error]
    const before = result()
    if (c.page !== 'map') c.back()
    const after = result()
    c.resume = []
    if (c.page !== 'map') c.back()
    return [before,after,result()]
  }, [from,to,remember,busy])
}

for (const task of tasks) for (const tech of radio) for (const db of bool) for (const mobile of bool) {
  for (const present of bool) for (const next of radio) for (const nextDb of bool) {
    check(({Job}) => {
      const job = new Job(task)
      Object.assign(job.params,{tech,db,mobile})
      job.main = [{ sqc:true, scans:[{ schema:{technology:'lte'} }] }]
      job.template = present ? {path:'sheet'} : undefined
      job.span = [5,7]
      job.mapping = { nr:{rsrp:'SS-RSRP'} }
      const state = () => [job.mode, job.needsLte, job.needsGsm, job.embedded, job.tech, job.params.db,
                           !!job.template, job.span.slice(), job.mapping]
      const a = state()
      const reset = job.changeTechnology(next,nextDb)
      const b = state()
      job.lte = [{}]
      return [a,reset,b,state()]
    },[task,tech,db,mobile,present,next,nextDb])
  }
}
for (const scope of ['operators','any_network','both']) for (const explicit of bool) {
  for (const combined of bool) for (const coverage of bool) {
    check(({Result}) => {
      const view = Object.assign(Object.create(Result.prototype),{
        source:{coverage}, value:{headers:[{simple:['a'],extended:['a','b']},{simple:['x'],extended:['x']}]},
        explicit,scope,columns:[['a','b'],null],output:['original'],
      })
      view.suggest(combined)
      return [view.scope,view.explicit,view.output,view.columns]
    },[scope,explicit,combined,coverage])
  }
}
console.log('Matching workflow transitions, file requirements, template resets and CSV scope:',cases)
