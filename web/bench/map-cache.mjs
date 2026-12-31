// Compare the first visit, another look at the same track and a new tab
// without a network connection. Only serve static files from the build.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, firefox, webkit } from 'playwright-core'
import { build, temp, dispose, browserOptions } from '../tests/fixtures.mjs'
import { serve } from '../tests/serve.mjs'
import { generateCsv } from './workloads.mjs'

const platform = process.env.MEASURE_BROWSER || 'chromium'
const rows = Number(process.env.MEASURE_ROWS || 150000)
const runs = Number(process.env.MEASURE_RUNS || 5)
const viewport = { width: 1440, height: 900 }
assert(Number.isInteger(rows) && rows > 0 && rows <= 1000000)
assert(Number.isInteger(runs) && runs > 0 && runs <= 100)
mkdirSync(join(temp, 'examples'), { recursive: true })
generateCsv(true, rows)
const { address, server } = await serve()
let browser, raster
const chunks = []
const diagnostics = process.env.MAP_DIAG
if (diagnostics) mkdirSync(diagnostics, { recursive: true })
server.on('request', (req) => {
  if (req.url.endsWith('.bin')) chunks.push(req.url)
})
const measure = async (page, reload = true) => {
  const button = (name, exact = true) => page.getByRole('button', { name, exact })
  const before = chunks.length
  if (reload) {
    await page.goto(address, { waitUntil: 'domcontentloaded' })
    await button('Trasa alebo štvorce', false).click()
    const picker = page.waitForEvent('filechooser')
    await button('Vybrať CSV alebo SQC').click()
    await (await picker).setFiles(join(temp, 'examples/meranie_5g.csv'))
    await page.getByRole('dialog').waitFor({ state: 'hidden' })
    await page.evaluate(async () => {
      await document.fonts.ready
    })
  }
  await button('Ukázať na mape').waitFor()
  await page.evaluate(() => {
    window.mapReady = new Promise((resolve) => {
      const now = () => performance.now()
      const frame = () => new Promise(requestAnimationFrame)
      document.addEventListener('click', async () => {
        const start = now()
        while (!document.querySelector('.legend canvas') || !document.querySelector('.map-canvas')
          || document.querySelector('.map-status .loading')) await frame()
        const ready = now()
        await frame()
        resolve({ ready: ready - start, frame: now() - start })
      }, { once: true, capture: true })
    })
  })
  await button('Ukázať na mape').click()
  await page.locator('.legend canvas').first().waitFor({ timeout: 60000 })
  await page.getByText('Načítavam mapu…').waitFor({ state: 'hidden', timeout: 60000 })
  assert.equal(await page.getByRole('alert').count(), 0)
  assert.equal(await page.getByText(/Časť mapy nie je/).count(), 0)
  const metrics = await page.evaluate(() => window.mapReady)
  const pixels = await page.locator('.map-canvas').evaluate(async c => {
    const data = c.getContext('2d').getImageData(0,0,c.width,c.height).data
    return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', data)))
  })
  const value = Buffer.from(pixels).toString('hex')
  raster ??= value
  if (diagnostics) {
    // Older builds can draw slightly different antialiased edges on a
    // second visit. Save both synthetic images in optional comparison mode.
    const base = join(diagnostics, value.slice(0, 10))
    writeFileSync(base + '.png',Buffer.from((await page.locator('.map-canvas').evaluate(c => c.toDataURL())).split(',')[1], 'base64'))
    console.error(JSON.stringify({ value, metrics, reload, requests: chunks.length-before, box: await page.locator('.map-canvas').boundingBox() }))
  } else assert.equal(value, raster, 'Rendering differs between visits')
  await page.locator('.topbar .back').click()
  return { ready: +metrics.ready.toFixed(3), frame: +metrics.frame.toFixed(3), requests: chunks.length - before, pixels: value }
}

try {
  browser = await { chromium, firefox, webkit }[platform].launch(browserOptions(platform))
  const hash = file => createHash('sha256').update(readFileSync(join(build, file))).digest('hex')
  const report = {
    platform, version: browser.version(), rows, viewport,
    js: hash('app.js'), wasm: hash('measure.wasm'), sw: hash('sw.js'),
    diagnostics: Boolean(diagnostics), samples: [],
  }
  for (let run = 0; run < runs; run++) {
    const context = await browser.newContext({ viewport })
    try {
      const page = await context.newPage()
      const cold = await measure(page)
      assert(cold.requests > 0)
      const reopen = await measure(page, false)
      assert.equal(reopen.requests, 0)
      await page.waitForFunction(() => !!navigator.serviceWorker?.controller, undefined, { timeout: 30000 })
      await page.close()
      await context.setOffline(true)
      const offline = await measure(await context.newPage())
      assert.equal(offline.requests, 0)
      const sample = { cold, reopen, offline }
      report.samples.push(sample)
      console.error(JSON.stringify(sample))
    } finally { await context.close() }
  }
  const median = (key) => {
    const a = report.samples.map((s) => s[key].frame).sort((a,b) => a-b)
    return +((a[Math.floor(runs/2)] + a[Math.ceil(runs/2)-1])/2).toFixed(3)
  }
  console.log(JSON.stringify({ ...report, raster, median: {
    cold: median('cold'), reopen: median('reopen'), offline: median('offline'),
  }}))
} finally {
  if (browser) await browser.close()
  server.close()
  dispose()
}
