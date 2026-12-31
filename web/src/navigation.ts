// Typed host adapter for the same workspace and review state machine used
// on the desktop. Only numeric identifiers and the dialog stack enter this module.
import { panel, scratch } from './panel'
import type { Mode, Page, Scope, Task, Tech } from './types'

const pages: Page[] = [
  'home', 'files', 'check', 'settings', 'results', 'columns', 'time', 'rules',
  'map', 'export', 'pdf', 'help', 'log', 'reset', 'about',
]
const modes: Mode[] = ['zones', 'frequencies', 'coverage', 'area', 'points']
const tasks: Task[] = [...modes, 'areaReport', 'stationReport']
const radio: Record<Tech, number> = { gsm: 0, lte: 1, '5g_sa': 2, '5g_nsa': 3 }
const scopes: Scope[] = ['operators', 'any_network', 'both']

export function navigate(source: Page, target: Page, stack: Page[], remember: boolean, busy: boolean) {
  return scratch(Math.max(1, stack.length), (api, ptr) => {
    const parents = new Uint8Array(api.memory.buffer, ptr, stack.length)
    for (let i = 0; i < stack.length; i++) parents[i] = pages.indexOf(stack[i])
    const page = pages.indexOf(target)
    const length = api.panel_history(pages.indexOf(source), page, ptr, stack.length, +remember, +busy)
    if (length < 0) return
    if (length > stack.length) stack.push(source)
    else stack.length = length
    return api.panel_step(page)
  })
}
export const previous = (step: number) => pages[panel().panel_back(step)]
export const mode = (task: Task) => modes[panel().panel_mode(tasks.indexOf(task))]
export const protocol = (task: Task) => !!panel().panel_protocol(tasks.indexOf(task))
export const coverage = (task: Task) => !!panel().panel_coverage(tasks.indexOf(task))
export const needsGsm = (task: Task) => !!panel().panel_gsm(tasks.indexOf(task))
export const needsLte = (task: Task, tech: Tech, mobile: boolean) =>
  !!panel().panel_role(tasks.indexOf(task), radio[tech], +mobile)
export const embedded = (needed: boolean, count: number, inputs: number, equipped: number) =>
  !!panel().panel_combined_sqc(+needed, count, inputs, equipped)
export function changeTechnology(present: boolean, old: Tech, tech: Tech, wasDb: boolean, db: boolean) {
  const action = panel().panel_change(+present, radio[old], radio[tech], +wasDb, +db)
  return { reset: !!(action & 1), db: !!(action & 2) }
}
export const checked = (automatic: boolean, blocked: boolean, confirm: boolean) =>
  panel().panel_after_check(+automatic, +blocked, +confirm)
export const ready = (valid: boolean, accepted: boolean) => !!panel().panel_calculate(+valid, +accepted)
export const suggest = (scope: Scope, manual: boolean, coverage: boolean, combined: boolean) =>
  scopes[panel().panel_suggested_scope(scopes.indexOf(scope), +manual, +coverage, +combined)]
