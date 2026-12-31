import { makeRuntime } from './runtime.mjs'
let engine, current
self.onmessage = async ({ data: { id, module, query, inputs } }) => {
  try {
    current = id
    engine ??= makeRuntime(module, (progress) => self.postMessage({ id: current, progress }))
    const run = await engine
    const output = run(query, inputs)
    self.postMessage({ id, ...output }, output.chunks)
  } catch (e) {
    self.postMessage({ id, error: String(e.message || e), input: e.input, fatal: e.fatal || false })
  }
}
