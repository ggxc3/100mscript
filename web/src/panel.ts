// The cancellable worker processes files. This small, offline module handles
// form snapshots, map interactions and bounded chunks of projected points.
import binary from '../.cache/panel.wasm'

type Numeric = (...args: number[]) => number
type Panel = WebAssembly.Exports & {
  panel_fit: (...args: number[]) => void
  panel_mode: Numeric
  panel_protocol: Numeric
  panel_coverage: Numeric
  panel_gsm: Numeric
  panel_zoom: (...args: number[]) => void
  panel_step: Numeric
  panel_back: Numeric
  panel_history: Numeric
  panel_role: Numeric
  panel_combined_sqc: Numeric
  panel_change: Numeric
  panel_after_check: Numeric
  panel_calculate: Numeric
  panel_suggested_scope: Numeric
  panel_features: Numeric
  panel_texture: Numeric
  panel_ranges: Numeric
  panel_power: Numeric
  panel_rotation: Numeric
  panel_bar: Numeric
  panel_wheel: Numeric
  panel_hit: Numeric
  panel_choices: Numeric
  panel_line_distance: Numeric
  panel_same_tunnel: Numeric
  panel_passage_open: () => bigint
  panel_passage_close: (handle: bigint) => void
  panel_passages: (handle: bigint, ...args: number[]) => number
  memory: WebAssembly.Memory
  __wasm_call_ctors?: () => void
  blood_alloc: (bytes: number, alignment: number) => number
  blood_free: (p: number, bytes: number) => void
  panel_dispatch: (op: number, src: number, n: number, dest: number, max: number) => number
}
const compiled = new WebAssembly.Module(binary)
let current: Panel | undefined
const encoder = new TextEncoder()
const decoder = new TextDecoder('utf-8', { fatal: true })

export function panel(): Panel {
  if (!current) {
    const api = new WebAssembly.Instance(compiled).exports as Panel
    api.__wasm_call_ctors?.()
    current = api
  }
  return current
}

// A failed allocation or escaping Wasm trap invalidates this instance. Never
// run a destructor in a poisoned instance. No references outlive the callback.
export function scratch<T>(bytes: number, run: (api: Panel, ptr: number) => T): T {
  if (!Number.isSafeInteger(bytes) || bytes >= 0x7fff_ffff || bytes <= 0)
    throw Error('Údaje sú príliš veľké.')
  const api = panel()
  try {
    const ptr = api.blood_alloc(bytes, 16) >>> 0
    if (!ptr) throw Error('Nedostatok pamäte pri spracovaní údajov.')
    const result = run(api, ptr)
    api.blood_free(ptr, bytes)
    return result
  } catch (error) {
    current = undefined
    throw error
  }
}

// Integer ABI for panel.dispatch. Keep the public call sites descriptive.
const operations = {
  decimal: 0, validate: 1, config: 2, tracks: 3, infer: 4, paired: 5,
  pages: 6, filename: 7, basic: 8, review: 9, detect: 10, frequency: 11,
} as const

export function edit<T>(op: keyof typeof operations, value: unknown): T {
  const operation = operations[op]
  const request = encoder.encode(JSON.stringify(value))
  const offset = Math.ceil(request.length / 16) * 16
  let size = Math.max(256, request.length * 2)
  for (;;) {
    const { n, text } = scratch(offset + size, (api, ptr) => {
      new Uint8Array(api.memory.buffer, ptr, request.length).set(request)
      const n = api.panel_dispatch(operation, ptr, request.length, ptr + offset, size)
      // Memory may grow during a call. Recreate every borrowed view.
      const text = Math.abs(n) <= size
        ? decoder.decode(new Uint8Array(api.memory.buffer, ptr + offset, Math.abs(n)))
        : undefined
      return { n, text }
    })
    if (text !== undefined) {
      if (n < 0) throw Error(text)
      return JSON.parse(text) as T
    }
    size = Math.abs(n)
  }
}
