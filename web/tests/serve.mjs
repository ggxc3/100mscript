import { createHash } from 'node:crypto'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { extname, resolve, sep } from 'node:path'
import { readFile } from 'node:fs/promises'
import { build } from './fixtures.mjs'

const types = {
  '.html': 'text/html',
  '.css': 'text/css',
  '.js': 'text/javascript',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.json': 'application/json',
  '.png': 'image/png',
  '.ttf': 'font/ttf',
}

// Serve the deployable directory only, never the temporary input folder.
export async function serve(previous) {
  let update, serial = 0
  let folder = previous ? resolve(previous) : build
  const sha = (bytes) => 'sha256-' + createHash('sha256').update(bytes).digest('base64')
  const original = await readFile(resolve(build, 'compute.js'))
  // Simulate real, byte-distinct updates without touching the build directory.
  function stageUpdate(stale = false) {
    const id = 'a' + (++serial).toString(16).padStart(15, '0')
    const worker = original.toString() + '\nif (self.name === "verify-worker") self.postMessage("' + id + '")\n// worker ' + id
    update = { ...Promise.withResolvers(), stale, id, worker }
    return update.resolve
  }
  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://127.0.0.1')
    const file = resolve(folder, '.' + (url.pathname === '/' ? '/index.html' : url.pathname))
    try {
      if (req.method !== 'GET' || !file.startsWith(folder + sep)) throw Error()
      let data = await readFile(file)
      if (update && url.pathname === '/sw.js') {
        data = data.toString()
          .replace(/100mscript-shell-[0-9a-f]{16}/, '100mscript-shell-' + update.id)
          .replace(sha(original), sha(update.worker))
      }
      if (update && url.pathname === '/compute.js') data = update.worker
      if (update && file.endsWith('index.html') && update.stale !== 'html')
        data = data.toString().replace(/data-build="[0-9a-f]{16}"/, 'data-build="' + update.id + '"')
      if (update?.stale === 'js' && url.pathname === '/app.js') data = data.toString() + '\n// stale asset'
      if (update && url.pathname === '/measure.wasm') await update.promise
      res.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream' })
      res.end(data)
    } catch {
      res.writeHead(404)
      res.end()
    }
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const upgrade = () => { folder = build }
  return { server, upgrade, address: 'http://127.0.0.1:' + server.address().port + '/', stageUpdate }
}
