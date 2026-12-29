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
export async function serve() {
  const server = createServer(async (req, res) => {
    const url = new URL(req.url, 'http://127.0.0.1')
    const file = resolve(build, '.' + (url.pathname === '/' ? '/index.html' : url.pathname))
    try {
      if (req.method !== 'GET' || !file.startsWith(build + sep)) throw Error()
      const data = await readFile(file)
      res.writeHead(200, { 'Content-Type': types[extname(file)] || 'application/octet-stream' })
      res.end(data)
    } catch {
      res.writeHead(404)
      res.end()
    }
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  return { server, address: 'http://127.0.0.1:' + server.address().port + '/' }
}
