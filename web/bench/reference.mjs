// Load both versions from their sources. The pinned implementation is only
// read through Git, never copied into the port's bundle.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { extname, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'

export const root = fileURLToPath(new URL('../..', import.meta.url))
// Last revision before the first port of the UI helpers. Only JavaScript
// and TypeScript from the original front end are used in differential tests.
export const ref = '23f5d1121903ea598480834ba9e13c6beea3ea83'
export function original(path) {
  return execFileSync('git', ['show', ref + ':' + path], { cwd: root })
}

export function sources(reference, expose = {}) {
  return {
    name: 'differential',
    setup(b) {
      b.onLoad({filter: /web[\\/]src[\\/].*\.(?:mjs|css|tsx?)$/}, (args) => {
        const path = relative(root, args.path).replaceAll('\\', '/')
        if (!reference && !expose[path]) return
        const src = reference ? original(path) : readFileSync(args.path)
        const extra = expose[path] ? '\nexport { ' + expose[path] + ' }\n' : ''
        return {
          contents: src.toString() + extra,
          loader: extname(path).slice(1).replace(/^mjs$/, 'js'),
        }
      })
    },
  }
}

export async function loadBoth(code, expose) {
  return Promise.all([true, false].map(async (reference) => {
    const bundle = await build({
      absWorkingDir: root, stdin: { contents: code, resolveDir: resolve(root, 'web/src'), loader: 'ts' },
      bundle: true, write: false, format: 'esm', platform: 'node', target: 'es2022',
      loader: { '.wasm': 'binary' },
      plugins: [sources(reference, expose)],
    })
    return import('data:text/javascript;base64,' + Buffer.from(bundle.outputFiles[0].contents).toString('base64'))
  }))
}
