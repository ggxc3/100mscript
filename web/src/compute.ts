import type { Filter } from './types'

declare const __RULES__: Record<string, string>
export type Inputs = Record<string, File | Blob | Uint8Array>
export type Progress = { phase?: string; percent?: number; file?: string | null }
export type ResponseData<T> = { result: T; chunks: ArrayBuffer[]; outputs: Blob[] }
type Message = ResponseData<unknown> & { id: number; error?: string; fatal?: boolean; progress?: Progress }
export const originalRules: Filter[] = Object.keys(__RULES__)
  .sort()
  .map((path) => ({
    path,
    file: Uint8Array.from(atob(__RULES__[path]), (c) => c.charCodeAt(0)),
    manual: false,
  }))
let code: Promise<WebAssembly.Module> | undefined
export function prepare() {
  return (code ??= (async () => {
    try {
      const r = await fetch('./measure.wasm')
      if (!r.ok) throw new Error('HTTP ' + r.status)
      if (WebAssembly.compileStreaming && r.headers.get('Content-Type')?.split(';')[0] === 'application/wasm') {
        return await WebAssembly.compileStreaming(r)
      }
      return await WebAssembly.compile(await r.arrayBuffer())
    } catch (e) {
      code = undefined
      throw new Error(
        'Nepodarilo sa načítať modul výpočtov. Overte pripojenie a podporu WebAssembly. ' +
          (e instanceof Error ? e.message : ''),
      )
    }
  })())
}

// Each finished analysis retains its Rust draft, so a failed run or a cancelled
// import can never overwrite results from this or another workspace.
export class Engine {
  private worker?: Worker
  private next = 0
  private pending = new Map<
    number,
    { resolve: (r: ResponseData<unknown>) => void; reject: (e: Error) => void; progress?: (p: Progress) => void }
  >()
  private generation = 0
  stop(reason = new DOMException('Spracovanie bolo zrušené.', 'AbortError')) {
    this.generation++
    this.worker?.terminate()
    this.worker = undefined
    for (const job of this.pending.values()) job.reject(reason)
    this.pending.clear()
  }
  async request<T = unknown>(
    query: Record<string, unknown>,
    inputs: Inputs = {},
    progress?: (p: Progress) => void,
  ): Promise<ResponseData<T>> {
    const generation = this.generation
    const module = await prepare()
    if (generation !== this.generation) throw new DOMException('Spracovanie bolo zrušené.', 'AbortError')
    if (!this.worker) {
      const worker = new Worker('./compute.js', { type: 'module', name: '100mscript' })
      this.worker = worker
      worker.onmessage = ({ data: m }: { data: Message }) => {
        const job = this.pending.get(m.id)
        if (!job) return
        if (m.progress) return job.progress?.(m.progress)
        this.pending.delete(m.id)
        if (m.error) job.reject(new Error(m.error))
        else job.resolve(m)
        if (m.fatal) this.stop()
      }
      worker.onerror = (event) => {
        this.stop(
          new DOMException(
            event.message || 'Výpočet bol prerušený. Skúste menšiu skupinu súborov.',
            'OperationError',
          ),
        )
      }
    }
    const id = ++this.next
    return new Promise<ResponseData<T>>((resolve, reject) => {
      this.pending.set(id, { resolve: (r) => resolve(r as ResponseData<T>), reject, progress })
      try {
        this.worker!.postMessage({ id, module, query, inputs })
      } catch (e) {
        this.pending.delete(id)
        reject(e)
      }
    })
  }
}

// A different worker for quick previews and validation leaves long-running
// operations cancellable without touching the result worker.
export const reader = new Engine()
export async function readRule(rule: Filter) {
  if (!rule.rule)
    rule.rule = (
      await reader.request<Filter['rule']>({ cmd: 'filter', path: rule.path }, { [rule.path]: rule.file })
    ).result
  return rule.rule
}
export function joinChunks(chunks: ArrayBuffer[]) {
  if (chunks.length === 1) return new Float64Array(chunks[0])
  const array = new Float64Array(chunks.reduce((n, x) => n + x.byteLength / 8, 0))
  let offset = 0
  for (const buf of chunks) {
    array.set(new Float64Array(buf), offset)
    offset += buf.byteLength / 8
  }
  return array
}
export function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = name
  document.body.append(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(url), 120000)
}
