import * as workflow from './navigation'
import { Engine, InputProblem, reader } from './compute'
import type { Progress } from './compute'
import { Job, createSource, preview } from './model'
import { friendly, nice, tasks } from './types'
import type { Evaluation, Page, Params, Review, Role, Scope, Source, Task, Tech, WindowTime } from './types'
import { MapData } from './map/data'
import { warmIndex } from './map/cache'
import type { MapScreen } from './map/data'

export type ExportFile = { blob: Blob; name: string }
export type Preset = { task: Task; params: Params }
export function localGet(key: string) {
  try {
    return localStorage.getItem('100mscript:' + key)
  } catch {
    return null
  }
}
function localPut(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem('100mscript:' + key)
    else localStorage.setItem('100mscript:' + key, value)
    return true
  } catch {
    return false
  }
}
function readPreset(): Preset | undefined {
  try {
    const p = JSON.parse(localGet('params') || 'null')
    if (p && Object.hasOwn(tasks, p.task) && p.params?.thresholds?.lte && typeof p.params.geometry === 'string')
      return p
  } catch {
    /* an unavailable browser preference must never block start-up */
  }
}

export class Result {
  map: MapData
  indoor = false
  saved = false
  output: ExportFile[] = []
  pdf?: ExportFile
  names: string[]
  scope: Scope = 'operators'
  explicit = false
  columns: [string[] | null, string[] | null] = [null, null]
  form = {
    scope: 'both' as Scope,
    choice: 'all' as 'all' | 'current' | 'off',
    organization: '',
    reference: '',
    author: '',
    location: '',
    measured: '',
    sources: false,
    name: '',
  }
  constructor(
    public source: Job,
    public engine: Engine,
    public value: Evaluation,
  ) {
    this.map = new MapData(source, this)
    this.names = value.paths.map(nice)
    this.form.location = source.place
    this.form.measured = source.main[0]?.scans[0]?.schema.sample_date || ''
    this.form.name = this.names[0].replace(/(_zones|_frequencies_5g)?\.(csv|xlsx)$/i, '_protokol.pdf')
    if (!value.layers.length) this.form.choice = 'off'
  }
  suggest(combined: boolean) {
    const next = workflow.suggest(this.scope, this.explicit, this.source.coverage, combined)
    if (next !== this.scope) this.setScope(next, false)
  }
  setScope(scope: Scope, explicit = true) {
    this.explicit = explicit
    if (scope === this.scope) return
    this.scope = scope
    this.columns = this.columns.map(
      (list, i) => list?.filter((k) => this.headings(i).includes(k)) ?? null,
    ) as Result['columns']
    this.output = []
  }
  headings(i: number) {
    const h = this.value.headers[i]
    return this.scope === 'operators' ? h.simple : h.extended
  }
  close() {
    this.map.dispose()
    this.engine.stop()
  }
}

export class Workspace {
  job: Job
  last?: Result
  previewMap?: MapData
  constructor(task: Task) {
    this.job = new Job(task)
  }
  close() {
    this.last?.close()
    this.previewMap?.dispose()
  }
}
type TaskProgress = { title: string; info: Progress; cancel?: () => void }
export class Controller {
  page: Page = 'home'
  spaces = new Map<Task, Workspace>()
  current: Workspace
  dark = localGet('appearance') === 'dark'
  preset = readPreset()
  webUpdate?: 'installing' | 'ready'
  error = ''
  failedInput?: Role
  message = ''
  logs: string[] = []
  progress?: TaskProgress
  map?: MapScreen
  // Keep only the most recent validated input. Release it when the user
  // changes dataset or workspace, or when the calculation takes ownership.
  private staged?: { job: Job; key: string; engine: Engine }
  private discardStaged() {
    this.staged?.engine.stop()
    this.staged = undefined
  }
  resume: Page[] = []
  repaint = () => {}
  step = 1
  constructor() {
    this.current = this.getSpace('coverage')
  }
  get job() {
    return this.current.job
  }
  get last() {
    return this.current.last
  }
  get result() {
    if (!this.last) throw Error('Chýba výsledok.')
    return this.last
  }
  get pending() {
    return [...this.spaces.values()].filter((s) => s.last && !s.last.saved)
  }
  get outdated() {
    return this.last && this.last.source.key !== this.job.key
  }
  getSpace(task: Task) {
    let w = this.spaces.get(task)
    if (!w) {
      w = new Workspace(task)
      this.spaces.set(task, w)
    }
    return w
  }
  log(message: string) {
    this.logs.unshift(new Date().toLocaleTimeString('sk-SK') + '  ' + message)
    if (this.logs.length > 400) this.logs.length = 400
  }
  refresh = () => {
    this.repaint()
  }
  clear() {
    this.failedInput = undefined
    this.error = ''
    this.message = ''
  }
  edit = (resetSpan = false) => {
    this.clear()
    if (resetSpan) this.job.span = [null, null]
    if (this.staged && this.staged.key !== this.job.reviewKey) this.discardStaged()
    this.refresh()
  }
  notify = (text: string) => {
    this.clear()
    this.message = text
    this.log(text)
    this.refresh()
  }
  fail = (e: unknown) => {
    if (e instanceof DOMException && e.name === 'AbortError') return
    this.failedInput = undefined
    if (e instanceof InputProblem && !this.progress) {
      const page = e.input === 'filter' ? 'rules' : 'files'
      if (this.page !== page) this.go(page)
      this.failedInput = e.input
    }
    this.error = friendly(e)
    this.message = ''
    this.log(this.error)
    this.refresh()
  }
  toggleDark = () => {
    this.dark = !this.dark
    localPut('appearance', this.dark ? 'dark' : 'light')
    this.refresh()
  }
  go = (p: Page, remember = true) => {
    const step = workflow.navigate(this.page, p, this.resume, remember, !!this.progress)
    if (step === undefined) return
    this.clear()
    if (step) this.step = step
    this.page = p
    this.refresh()
    queueMicrotask(() => {
      if (!this.failedInput) document.querySelector('.scroll')?.scrollTo(0, 0)
    })
  }
  back = () => {
    if (this.progress) return
    if (this.page === 'map') {
      this.leaveMap()
      return
    }
    const p = this.resume.pop() || workflow.previous(this.step)
    this.go(p, false)
  }
  select = (task: Task, results = false) => {
    if (this.job.task !== task) this.discardStaged()
    this.current = this.getSpace(task)
    this.go(results ? 'results' : 'files')
  }
  restart = (keep: boolean, preset?: Preset) => {
    const task = preset?.task || this.job.task
    const old = this.getSpace(task)
    const p = keep ? old.job.preset.params : preset?.params
    if (
      old.last &&
      !old.last.saved &&
      !confirm('Rozpracované výsledky úlohy „' + tasks[task] + '“ sa zavrú. Pokračovať?')
    )
      return
    this.discardStaged()
    old.close()
    this.spaces.delete(task)
    if (this.job.task !== task) this.discardStaged()
    this.current = this.getSpace(task)
    if (p) this.job.params = structuredClone(p)
    if (this.page === 'files') this.edit()
    else this.go('files')
  }
  savePreset = (remove = false) => {
    const value = remove ? undefined : this.result.source.preset
    if (!localPut('params', value ? JSON.stringify(value) : null))
      return this.fail('Prehliadač nepovolil uložiť nastavenia.')
    this.preset = value
    this.notify(
      remove
        ? 'Zapamätané parametre boli odstránené.'
        : 'Parametre si môžete zvoliť pri ďalšom meraní na úvodnej stránke.',
    )
  }
  setTech = (tech: Tech, db = this.job.params.db) => {
    const reset = this.job.changeTechnology(tech, db)
    this.edit()
    if (reset) this.notify('Vyberte šablónu pre nový typ protokolu. Predchádzajúca šablóna bola odpojená.')
  }
  async work(title: string, fn: (change: (p: Progress) => void) => Promise<void>, cancel?: () => void) {
    if (this.progress) return
    this.clear()
    const active: TaskProgress = { title, info: { percent: 0 }, cancel }
    this.progress = active
    this.log(title)
    this.refresh()
    const update = (p: Progress) => {
      if (active !== this.progress) return
      if (p.phase && p.phase !== active.info.phase) this.log(p.phase)
      active.info = { ...active.info, ...p }
      this.refresh()
    }
    try {
      await fn(update)
    } catch (e) {
      if (this.progress === active) this.progress = undefined
      this.fail(e)
    } finally {
      if (this.progress === active) this.progress = undefined
      this.refresh()
    }
  }
  cancel = () => {
    this.progress?.cancel?.()
    this.notify('Spracovanie bolo zrušené. Pôvodné súbory ostali nezmenené.')
  }
  add = async (role: Role, list: File[], replace?: number) => {
    if (!list.length || this.progress) return
    if (role === 'main') warmIndex()
    const j = this.job
    await this.work('Načítavam podklady', async (update) => {
      let i = 0
      for (const file of list) {
        update({ file: file.name, percent: Math.round((100 * i++) / list.length) })
        if (role === 'filter') {
          const duplicate = j.rules.some(
            (r) => r.file.name === file.name && r.file.lastModified === file.lastModified && r.file.size === file.size,
          )
          if (duplicate) {
            this.notify(file.name + ' je už pridaný.')
            continue
          }
          await j.addRule(file)
          continue
        }
        const s = createSource(file)
        if (role === 'template' || role === 'grid') {
          j[role] = s
        } else {
          const sources = j[role]
          const duplicate = sources.some(
            (x, n) =>
              n !== replace &&
              x.file.name === file.name &&
              x.file.lastModified === file.lastModified &&
              x.file.size === file.size,
          )
          if (duplicate) {
            this.notify(file.name + ' je už pridaný.')
            continue
          }
          if (replace !== undefined) {
            sources[replace] = s
            replace = undefined
          } else sources.push(s)
        }
        await preview(s, role)
        this.log(file.name + (s.error ? ' · ' + s.error : ' · načítané'))
        if (role === 'template' || role === 'grid') break
      }
      if (role === 'main') j.infer()
      this.invalidatePreview()
    })
  }
  invalidatePreview() {
    this.discardStaged()
    this.current.previewMap?.dispose()
    this.current.previewMap = undefined
    this.job.span = [null, null]
  }
  reload = async (s: Source, role: Role) => {
    await this.work('Načítavam súbor', async () => {
      await preview(s, role)
      if (role === 'main') this.job.infer()
      this.invalidatePreview()
    })
  }
  swap = async () => {
    const j = this.job
    if (!j.grid || j.main.length !== 1) return
    const grid = j.grid
    await this.work('Zamieňam vstupy', async () => {
      j.grid = j.main[0]
      j.main = [grid]
      await preview(j.grid, 'grid')
      await preview(grid, 'main')
      j.infer()
      this.invalidatePreview()
    })
  }
  remove(role: Role, s: Source) {
    if (role === 'template' || role === 'grid') this.job[role] = undefined
    else if (role !== 'filter') {
      this.job[role] = this.job[role].filter((f) => f !== s)
      if (role === 'main') this.job.infer()
    }
    this.invalidatePreview()
    this.edit()
  }
  check = async (auto = false) => {
    this.discardStaged()
    const j = this.job
    const engine = new Engine()
    let ok = false
    await this.work(
      'Kontrolujem dáta',
      async (update) => {
        j.validate()
        const { result } = await engine.request<Review>(
          { cmd: 'inspect', config: j.config(), inactive: j.inactive, prepare: true },
          j.inputs(),
          update,
        )
        j.checked = { data: result, key: j.reviewKey, accepted: false }
        ok = true
      },
      () => engine.stop(),
    )
    if (!ok || !j.checked) {
      engine.stop()
      return
    }
    const action = workflow.checked(auto, !!j.checked.data.blocked, j.checked.data.needsConfirmation)
    if (action === 0) engine.stop()
    else this.staged = { job: j, key: j.checked.key, engine }
    if (action === 2) {
      j.checked.accepted = true
      return this.calculate(true)
    }
    this.go('check')
  }
  accept = () => {
    if (!this.job.reviewed) {
      void this.check()
      return
    }
    if (this.job.checked && !this.job.checked.data.blocked) {
      this.job.checked.accepted = true
      this.go('settings')
    }
  }
  calculate = async (confirmed = false): Promise<void> => {
    const j = this.job
    if (
      !confirmed &&
      this.last &&
      !this.last.saved &&
      !confirm('Nový úspešný výpočet nahradí neuložené výsledky tejto úlohy. Pokračovať?')
    )
      return
    if (!j.checked || !workflow.ready(j.reviewed, j.checked.accepted)) {
      await this.check(true)
      return
    }
    const staged = this.staged
    const useStaged = staged?.job === j && staged.key === j.reviewKey
    const engine = useStaged ? staged.engine : new Engine()
    const prepared = useStaged && j.checked.data.prepared
    if (useStaged) this.staged = undefined
    else this.discardStaged()
    let next: Result | undefined
    await this.work(
      j.protocol ? 'Pripravujem protokol' : 'Vyhodnocujem merania',
      async (update) => {
        j.validate()
        const { result } = await engine.request<Evaluation>(
          { cmd: 'calculate', protocol: j.protocol, config: j.config(), prepared },
          j.inputs(),
          update,
        )
        next = new Result(j.snapshot(), engine, result)
      },
      () => engine.stop(),
    )
    if (!next) {
      engine.stop()
      return
    }
    this.current.last?.close()
    this.current.last = next
    this.go('results')
  }
  time = async (interval: WindowTime, index?: number) => {
    await reader.request({ cmd: 'validateTime', window: interval })
    if (index === undefined) this.job.cuts.push(interval)
    else this.job.cuts[index] = interval
    this.job.paused = false
    this.edit(true)
  }
  openMap = (useResults: boolean, index?: number, cut = false, editIndex?: number) => {
    if (this.progress) return
    const result = useResults ? this.result : undefined
    let data = result?.map
    if (!data) {
      const key = this.job.key
      if (!this.current.previewMap || this.current.previewMap.origin.key !== key) {
        this.current.previewMap?.dispose()
        this.current.previewMap = new MapData(this.job.snapshot())
      }
      data = this.current.previewMap
    }
    if (index !== undefined) data.choose(index)
    this.map = { data, cut, returnTo: this.page, editIndex }
    this.go('map')
  }
  leaveMap = (target?: Page) => {
    const state = this.map
    if (!state) return
    const { result } = state.data
    const layer = state.data.active
    if (result && layer && state.data.stage !== 'raw') result.suggest(layer.combined)
    state.data.remember()
    const back = this.resume.pop() || state.returnTo
    this.map = undefined
    this.go(back, false)
    if (target && target !== back) this.go(target)
  }
}
export const ui = new Controller()
