// Browser smoke and end-to-end checks using only synthetic inputs. Point
// MEASURE_TEST_URL at a deployed build to repeat the checks without a server.
import { test, before, after } from 'node:test'
import assert from 'node:assert/strict'
import { serve } from './serve.mjs'
import { join } from 'node:path'
import { readFile, mkdir } from 'node:fs/promises'
import { chromium, firefox, webkit } from 'playwright-core'
import { unzipSync } from 'fflate'
import { example, generate, dispose, sample, root, browserOptions } from './fixtures.mjs'

let address = process.env.MEASURE_TEST_URL,
  browser,
  server,
  stageUpdate
const target = process.env.MEASURE_BROWSER || 'chromium'
const output = process.env.MEASURE_COMPARE_OUTPUT || join(root, 'output', 'playwright', target)
const offline = process.env.MEASURE_TEST_OFFLINE === 'full'
const legacyReference = process.env.MEASURE_LEGACY_REFERENCE === '1' && !!process.env.MEASURE_TEST_BUILD && !process.env.MEASURE_TEST_URL
// Public shell, license files and content-addressed map chunks only. Never
// permit arbitrary query strings, paths or names derived from the input.
const assets = new Set([
  '',
  'index.html',
  'sw.js',
  'app.css',
  'app.js',
  'compute.js',
  'measure.wasm',
  'area.svg',
  'route.svg',
  'points.svg',
  'hills.svg',
  'icon.png',
  'tunely.json',
  'InterVariable.ttf',
  'InterReport-440.ttf',
  'InterReport-675.ttf',
  'geographiclib.txt',
  'zony-app.txt',
  'Inter-LICENSE',
  'Blood-LICENSE.txt',
  'atlas/index.json',
  'atlas/ODbL.txt',
])
function staticRequest(url) {
  const base = new URL('.', address)
  if (url.search || url.origin !== base.origin || !url.pathname.startsWith(base.pathname)) return false
  const path = url.pathname.slice(base.pathname.length)
  return assets.has(path) || /^atlas\/[a-f0-9]{20}\.bin$/.test(path)
}
before(async () => {
  generate()
  await mkdir(output, { recursive: true })
  if (!address) ({ server, address, stageUpdate } = await serve())
  const options = browserOptions(target)
  // Pin the renderer for byte comparisons. GPU rasterization can vary by
  // a few color levels on rounded corners even across identical frames.
  // Normal browser tests and performance measurements use the default GPU.
  if (target === 'chromium' && process.env.MEASURE_COMPARE_PIXELS === '1')
    options.args = ['--disable-gpu', '--disable-partial-raster', '--num-raster-threads=1']
  browser = await { chromium, webkit, firefox }[target].launch(options)
})
after(async () => {
  await browser?.close()
  server?.close()
  dispose()
})

async function task(t, width = 1360, height = 850) {
  const ctx = await browser.newContext({
    viewport: { width, height },
    // For pixel parity, use the app's own reduced-motion stylesheet so
    // a button is never captured halfway through its 120 ms transition.
    reducedMotion: process.env.MEASURE_COMPARE_PIXELS === '1' ? 'reduce' : 'no-preference',
    acceptDownloads: true,
    timezoneId: 'America/New_York',
    locale: 'en-US',
  })
  const page = await ctx.newPage()
  const origin = new URL(address).origin
  const sites = process.env.MEASURE_TEST_URL && new URL(address).hostname.endsWith('.chatgpt.site')
  // Sites injects a browser check into the hosted HTML. Its own script
  // cannot load during the offline restart. Keep app traffic GET-only.
  const hostCheck = (url) =>
    sites && url.origin === origin && url.pathname.startsWith('/cdn-cgi/challenge-platform/')
  const errors = [],
    traffic = [],
    downloads = []
  let disconnected = false
  let hostCookies = 0
  const disconnect = async () => {
    await ctx.setOffline(true)
    disconnected = true
  }
  page.setDefaultTimeout(process.env.MEASURE_TEST_URL ? 30000 : 9500)
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => {
    if (m.type() !== 'error') return
    // Firefox reports this rejected host cookie on individual asset responses.
    // Report it separately without accepting any other cookie or script error.
    if (
      sites &&
      target === 'firefox' &&
      m
        .text()
        .startsWith(
          '[JavaScript Error: "Cookie “__cf_bm” has been rejected for invalid domain." {file: "' + origin + '/',
        )
    ) {
      hostCookies++
      return
    }
    const source = new URL(m.location().url || '', address)
    if (
      disconnected &&
      hostCheck(source) &&
      source.pathname.endsWith('/main.js') &&
      (m.text().includes('ERR_INTERNET_DISCONNECTED') ||
        (target === 'webkit' && m.text() === 'Failed to load resource: WebKit encountered an internal error'))
    )
      return
    errors.push(m.text().slice(0, 350))
  })
  page.on('dialog', (dialog) => dialog.accept())
  page.on('download', (d) => downloads.push(d))
  ctx.on('request', (req) => {
    const url = new URL(req.url())
    if (!['http:', 'https:'].includes(url.protocol)) return
    const payload = req.postData() || ''
    const check =
      hostCheck(url) &&
      /^\/cdn-cgi\/challenge-platform\/h\/[a-z]\/jsd\/oneshot\//.test(url.pathname) &&
      req.method() === 'POST' &&
      req.resourceType() === 'xhr' &&
      req.headers()['content-type']?.startsWith('text/plain')
    const data = new URLSearchParams(
      'data=' + (url.pathname + url.search + ' ' + payload).replaceAll('&', '%26'),
    ).get('data')
    if (
      url.origin !== origin ||
      (!hostCheck(url) && !staticRequest(url)) ||
      (!check && (req.method() !== 'GET' || payload)) ||
      /\.(sqc|csv|xlsx|pdf)\b|meranie_|station\.|Skúšobná|SS_PBCH|Frequency;RSRP/i.test(data)
    )
      traffic.push(req.method() + ' ' + url.origin + (hostCheck(url) ? '/cdn-cgi/…' : url.pathname.slice(0, 80)))
  })
  const screenshot = async (name) => {
    if (process.env.MEASURE_COMPARE_PIXELS === '1') {
      // The detail text may already exist when its canvas invalidation is
      // still waiting for the next animation frame. Capture after paint.
      await page.evaluate(async () => {
        await document.fonts.ready
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
      })
    }
    return page.screenshot({ path: join(output, name + '.png'), fullPage: false })
  }
  t.after(async () => {
    try {
      if (hostCookies)
        t.diagnostic('Firefox rejected the hosting provider’s __cf_bm cookie on ' + hostCookies + ' responses.')
      if (
        (!t.passed || errors.length || traffic.length) &&
        !page.isClosed() &&
        new URL(page.url()).origin === origin
      ) {
        await screenshot('failed-' + t.name.replace(/\W+/g, '-')).catch(() => {})
        console.error(
          'Browser state',
          JSON.stringify((await page.locator('body').innerText()).slice(-790)),
          errors.slice(-3),
          traffic.slice(-3),
        )
      }
      assert.deepEqual(errors, [])
      assert.deepEqual(traffic, [])
    } finally {
      await ctx.close()
    }
  })
  const button = (name, exact = true) => page.getByRole('button', { name, exact })
  const click = (name, exact = true) => button(name, exact).click()
  const heading = (name) => page.getByRole('heading', { name, exact: true }).first().waitFor()
  const end = async () => page.getByRole('dialog').waitFor({ state: 'hidden', timeout: 45000 })
  const pick = async (label, files) => {
    const chooser = page.waitForEvent('filechooser')
    await click(label)
    await (await chooser).setFiles(files)
    await end()
    const alert = page.getByRole('alert')
    if (await alert.count()) throw Error(await alert.first().innerText())
  }
  const main = (files) => pick('Vybrať CSV alebo SQC', files)
  const check = async (report = false) => {
    await click(report ? 'Skontrolovať podklady' : 'Skontrolovať dáta')
    await end()
    const blocked = page.getByRole('alert')
    if (await blocked.count()) throw Error(await blocked.first().innerText())
    await heading(report ? 'Kontrola podkladov' : 'Kontrola dát')
  }
  const settings = async () => {
    await page.locator('footer .primary').click()
    await page.getByText('Krok 4 z 5', { exact: true }).waitFor()
  }
  const compute = async () => {
    await page.locator('footer .primary').click()
    await end()
    if (await page.getByText('Krok 3 z 5', { exact: true }).isVisible()) {
      await settings()
      await page.locator('footer .primary').click()
      await end()
    }
    const err = page.getByRole('alert')
    if (await err.count()) throw Error(await err.first().innerText())
    await page.getByText('Krok 5 z 5', { exact: true }).waitFor()
  }
  const run = async (report = false) => {
    await check(report)
    await settings()
    await compute()
  }
  const download = async (label, n, stem) => {
    const from = downloads.length
    const event = page.waitForEvent('download', { timeout: 45000 })
    await click(label)
    await end()
    await event
    await page.getByText('Pripravené súbory', { exact: true }).waitFor()
    // Browsers may block a second automatic download until another gesture.
    if (n === 2 && downloads.length === from + 1) {
      const other = page.waitForEvent('download')
      await button('Stiahnuť').nth(1).click()
      await other
    }
    const list = downloads.slice(from)
    const result = []
    for (const d of list) {
      const file = join(output, stem + '-' + d.suggestedFilename())
      await d.saveAs(file)
      const bytes = await readFile(file)
      assert.ok(bytes.length > 0)
      result.push({ name: d.suggestedFilename(), bytes })
    }
    assert.equal(new Set(result.map((f) => f.name)).size, n)
    return result
  }
  const map = async () => {
    await page.locator('canvas.map-canvas').waitFor()
    await page.getByText('Načítavam mapu…').waitFor({ state: 'hidden', timeout: 22000 })
    if (await page.locator('.map-canvas.cut').count())
      await page.getByRole('combobox', { name: 'Meranie', exact: true }).waitFor()
    else await page.locator('.legend canvas').first().waitFor({ timeout: 18000 })
    assert.equal(await page.getByRole('alert').count(), 0)
    assert.equal(await page.getByText(/Časť mapy nie je/).count(), 0)
  }
  const response = await page.goto(address, { waitUntil: 'domcontentloaded', timeout: 35000 })
  assert.equal(response?.status(), 200)
  assert.equal(new URL(page.url()).origin, origin)
  await heading('Čo chcete vytvoriť?')
  return {
    page,
    disconnect,
    button,
    click,
    heading,
    end,
    pick,
    main,
    check,
    settings,
    compute,
    run,
    map,
    download,
    screenshot,
  }
}
async function homeArt(page) {
  const illustrations = await page.evaluate(async () => {
    await document.fonts.ready
    const images = Array.from(document.images)
    await Promise.all(images.map((i) => i.decode()))
    return images
      .filter((i) => i.naturalWidth && i.naturalHeight)
      .map((i) => new URL(i.src).pathname.split('/').pop())
      .sort()
  })
  assert.deepEqual(illustrations, ['area.svg', 'hills.svg', 'points.svg', 'route.svg'])
}
const reportFiles = async (a, area) => {
  await a.click(area ? 'Protokol obce' : 'Protokol stanovíšť', false)
  await a.click('5G NSA')
  await a.main(sample('station.sqc'))
  await a.page.getByText('LTE zo SQC', { exact: true }).waitFor()
  if (area) {
    await a.pick('Vybrať merania GSM', sample('gsm.csv'))
    await a.pick('Vybrať mriežku CSV', sample('grid.csv'))
  }
  await a.pick('Vybrať šablónu XLSX', sample(area ? 'area.xlsx' : 'points.xlsx'))
}
for (const mode of ['area', 'points']) {
  test('XLSX from SQC - ' + mode, async (t) => {
    const a = await task(t)
    await reportFiles(a, mode === 'area')
    await a.screenshot('inputs-' + mode)
    await a.click('5G SA')
    assert.ok(await a.button('Vybrať šablónu XLSX').isVisible())
    await a.click('5G NSA')
    await a.pick('Vybrať šablónu XLSX', sample(mode + '.xlsx'))
    await a.run(true)
    await a.heading('Náhľad protokolu')
    await a.screenshot('report-' + mode)
    await a.click('Uložiť protokol')
    const [{ bytes, name }] = await a.download('Uložiť XLSX', 1, mode)
    assert.match(name, /\.xlsx$/)
    assert.ok(unzipSync(bytes)['xl/worksheets/sheet1.xml'])
  })
}
test('Route - map, symbols, all PDF maps and projected CSV', async (t) => {
  const a = await task(t)
  const { click, page } = a
  await homeArt(page)
  await a.screenshot('home')
  await click('Trasa alebo štvorce', false)
  await click('5G NSA')
  await a.main(example('meranie_5g.csv'))
  await a.pick('Vybrať merania LTE', example('meranie_lte.csv'))
  await a.check()
  await a.screenshot('check')
  await a.settings()
  await page.getByRole('textbox', { name: 'Útlm budovy', exact: false }).fill('20')
  await a.screenshot('settings')
  await a.compute()
  await page.getByText('40,00 %', { exact: true }).first().waitFor()
  await a.screenshot('results')
  await click('Aspoň jedna sieť')
  await click('Pozrieť na mape')
  await a.map()
  await click('Vzhľad')
  await page.getByRole('combobox', { name: 'Značky výsledkov' }).selectOption('ellipse')
  await click('Kolmo 90°')
  await page.getByRole('slider', { name: /Šírka/ }).press('End')
  await click('Vrstvy')
  await click('Oboje')
  await a.map()
  await click('Vynechať časový úsek')
  await click('Zrušiť výber úseku')
  assert.equal(await a.button('Oboje').getAttribute('aria-pressed'), 'true')
  await a.map()
  await a.screenshot('map')
  await click('Protokol PDF')
  await page.getByText('5 máp', { exact: true }).waitFor()
  await page.getByPlaceholder('Obec, trasa alebo lokalita').fill('Skúšobná trasa')
  const [{ bytes }] = await a.download('Uložiť PDF', 1, 'route')
  assert.equal(bytes.subarray(0, 5).toString(), '%PDF-')
  assert.ok(bytes.length > 120000)
  await click('Späť')
  await click('Uložiť výsledky')
  assert.equal(await a.button('Najlepší operátor').getAttribute('aria-pressed'), 'true')
  await page.locator('summary').first().click()
  await a.button('Žiadne').first().click()
  await page.getByLabel('ID', { exact: true }).first().check()
  await page.getByLabel('MNC', { exact: true }).first().check()
  await a.screenshot('export')
  const csv = await a.download('Uložiť súbory', 2, 'route')
  const text = csv
    .find((f) => f.name.endsWith('zones.csv'))
    .bytes.toString()
    .replace(/^\uFEFF/, '')
    .trim()
  assert.equal(text.split(/\r?\n/)[0], 'ID;MNC')
  assert.equal(text.split(/\r?\n/).length, 6)
})
test('Time exclusion from actual map pixels, edit it and recalculate', async (t) => {
  const a = await task(t, 1280, 720)
  await a.click('Trasa alebo štvorce', false)
  await a.main(example('meranie_5g.csv'))
  await a.click('Ukázať na mape')
  await a.map()
  await a.click('Vynechať časový úsek')
  const canvas = a.page.locator('canvas.map-canvas')
  const bounds = await canvas.boundingBox()
  // Endpoints are known from the four synthetic fixes, current centre and padding.
  const touch = async (x, y) => canvas.click({ position: { x: x * bounds.width, y: y * bounds.height } })
  await touch(0.36, 0.48)
  await touch(0.076, 0.44)
  await a.screenshot('selection')
  await a.click('Pridať úsek')
  await a.heading('Úsek 1')
  await a.click('Zmeniť na mape')
  await a.map()
  await a.click('Zrušiť výber úseku')
  await a.heading('Úsek 1')
  await a.click('Zmeniť na mape')
  await a.map()
  await touch(0.076, 0.44)
  await touch(0.36, 0.48)
  await a.click('Zmeniť úsek')
  await a.heading('Úsek 1')
  assert.equal(await a.page.getByRole('heading', { name: 'Úsek 2' }).count(), 0)
  await a.page.getByText(/14:00:00\.000.*14:00:12\.000/).waitFor()
  await a.click('Hotovo')
  await a.run()
  await a.heading('Výsledky merania')
})
test('Dense tracks keep every time and network while drawing overlapping markers once', async (t) => {
  const a = await task(t, 1280, 720)
  await a.click('Trasa alebo štvorce', false)
  const [head, first, , middle, last] = (await readFile(example('meranie_5g.csv'), 'utf8')).trim().split(/\r?\n/)
  const repeat = (line) =>
    Array.from({ length: 1000 }, (_, ms) =>
      line.replace(/14:00:\d\d/, (time) => time + '.' + String(ms).padStart(3, '0')),
    )
  const rows = [head, ...repeat(first), ...repeat(middle), ...repeat(last), last.replace(';231;1;', ';231;2;')]
  await a.main({ name: 'repeated.csv', mimeType: 'text/csv', buffer: Buffer.from(rows.join('\r\n')) })
  await a.click('Ukázať na mape')
  await a.map()
  const net = a.page.getByRole('combobox', { name: 'Sieť merania', exact: true })
  const info = a.page.locator('.legend small')
  await info.getByText(/3\s*001\s*\/\s*3\s*001/).waitFor()
  await net.selectOption('231002')
  await info.getByText(/1\s*\/\s*1$/).waitFor()
  await net.selectOption('')
  await info.getByText(/3\s*001\s*\/\s*3\s*001/).waitFor()
  await a.click('Vynechať časový úsek')
  await a.map()
  const canvas = a.page.locator('canvas.map-canvas')
  const size = await canvas.boundingBox()
  await canvas.click({ position: { x: size.width * 0.076, y: size.height * 0.44 } })
  const pick = (name) => a.page.getByRole('combobox', { name, exact: true })
  const from = pick('A · prvý bod')
  await from.waitFor()
  assert.equal(await from.locator('option').count(), 1000)
  await from.selectOption('123')
  await canvas.click({ position: { x: size.width * 0.36, y: size.height * 0.48 } })
  const to = pick('B · druhý bod')
  await to.waitFor()
  assert.equal(await to.locator('option').count(), 1000)
  await to.selectOption('876')
  // Count actual canvas operations on a redraw, independently of machine speed.
  const marks = await canvas.evaluate(async (el) => {
    const ctx = el.getContext('2d')
    const ellipse = ctx.ellipse
    let stamps = 0
    try {
      ctx.ellipse = function (...args) {
        if (args[0] === 0 && args[1] === 0 && args[2] === 4) stamps++
        return ellipse.apply(this, args)
      }
      el.dispatchEvent(
        new WheelEvent('wheel', { clientX: 240, clientY: 240, deltaY: -5, bubbles: true, cancelable: true }),
      )
      await new Promise((resolve) => requestAnimationFrame(resolve))
      return stamps
    } finally {
      ctx.ellipse = ellipse
    }
  })
  assert.ok(marks > 0 && marks < 32, 'Expected a few visible stamps for 3 positions, got ' + marks)
  await a.click('Pridať úsek')
  await a.page
    .getByText(/14:00:00\.123.*14:00:12\.876/)
    .first()
    .waitFor()
})
test('Municipality - grid details, raw and aggregate, PDF maps per technology', async (t) => {
  const a = await task(t)
  await reportFiles(a, true)
  await a.run(true)
  await a.click('Pozrieť na mape')
  await a.map()
  await a.click('Oboje')
  await a.map()
  await a.click('Celá mriežka')
  await a.map()
  await a.screenshot('municipality')
  await a.click('Protokol PDF')
  await a.page.getByText('15 máp', { exact: true }).waitFor()
  const [{ bytes }] = await a.download('Uložiť PDF', 1, 'area')
  assert.ok(bytes.length > 180000)
})
test('Look up a zone on the current map and step to the next result', { skip: legacyReference }, async (t) => {
  const a = await task(t, 1180, 710)
  await a.click('Obec alebo územie', false)
  await a.main(sample('lte.csv'))
  await a.pick('Vybrať mriežku CSV', sample('grid.csv'))
  await a.run()
  await a.click('Pozrieť na mape')
  await a.map()
  await a.click('Detail')
  const box = a.page.getByRole('textbox', { name: 'Číslo zóny' })
  await box.fill('999')
  await a.click('Nájsť')
  await a.page.getByText(/Také číslo sa medzi výsledkami/).waitFor()
  assert.equal(await box.inputValue(), '999')
  await box.fill('41')
  await box.press('Enter')
  await a.heading('Zóna 41')
  assert.equal(await box.inputValue(), '')
  await a.page.getByText('Načítavam mapu…').waitFor({ state: 'hidden' })
  await a.click('Nasledujúci bod')
  await a.heading('Zóna 42')
  await a.page.keyboard.press('0')
  await a.page.getByText('Načítavam mapu…').waitFor({ state: 'hidden' })
  await a.page.screenshot({ path: join(output, 'lookup', 'zone.png') })
  await a.click('Vrstvy')
  await a.click('Merania')
  await a.map()
  await a.click('Detail')
  assert.equal(await box.count(), 0)
})
test('Area CSV - GSM totals, code and resident count', async (t) => {
  const a = await task(t)
  await a.click('Obec alebo územie', false)
  await a.click('GSM')
  await a.main(sample('gsm.csv'))
  await a.pick('Vybrať mriežku CSV', sample('grid.csv'))
  await a.page.getByPlaceholder('Všetky navštívené zóny').fill('0010')
  await a.run()
  await a.page.getByText('90 / 90', { exact: true }).first().waitFor()
})
test('Stations - CSV mapping, dark mode and detailed results', async (t) => {
  const a = await task(t)
  await a.click('Tmavý vzhľad')
  await a.click('Stanovištia', false)
  await a.click('5G SA')
  await a.main(sample('nr.csv'))
  await a.page.getByRole('textbox', { name: /Polomer stanovišťa/ }).fill('100')
  await a.click('Stĺpce a kódovanie')
  await a.page.getByRole('combobox', { name: 'RSRP', exact: true }).selectOption('SS_PBCH-RSRP')
  assert.equal(await a.page.getByRole('combobox', { name: 'SINR', exact: true }).inputValue(), 'SS_PBCH-SINR')
  await a.click('Použiť stĺpce')
  await a.run()
  await a.click('Pozrieť na mape')
  await a.map()
  await a.page.keyboard.press('ArrowRight')
  await a.page.getByText(/GPS/).first().waitFor()
  await a.heading('Stanovište 1')
  const detail = a.page.locator('.map-scroll')
  for (const value of ['SS_PBCH-RSRP', '-92,00 dBm', 'SS_PBCH-SINR', '2,00 dB', 'nr.csv · riadok 2'])
    await detail.getByText(value, { exact: true }).waitFor()
  if (!legacyReference) await detail.getByRole('textbox', { name: 'Stanovište' }).waitFor()
  await a.screenshot('stations-dark')
})
test('Network assignment uses only selected, valid TXT uploads', async (t) => {
  const a = await task(t)
  const { page, click } = a
  await click('Trasa alebo štvorce', false)
  await click('5G SA')
  await a.main(example('meranie_5g.csv'))
  await click('Filtre sietí', false)
  await a.heading('Vlastné filtre')
  await page.getByText('Zapnuté · 0', { exact: true }).waitFor()
  assert.equal(await page.getByRole('checkbox').count(), 0)
  await a.screenshot('filters-empty')
  const file = (name, value) => ({ name, buffer: Buffer.from(value), mimeType: 'text/plain' })
  const chooser = page.waitForEvent('filechooser')
  await click('Pridať TXT')
  await (await chooser).setFiles([
    file('Pravidlo A.TXT', '"MCC"=231 AND "MNC"=2; ("Frequency"=2120000000)'),
    file('Pravidlo B.txt', '"MCC"=231 AND "MNC"=3; ("PCI"=999)'),
    file('Chyba.txt', 'broken'),
  ])
  await a.end()
  await page.getByRole('alert').getByText(/Filter sa nepoužije/).waitFor()
  const invalid = page.getByRole('checkbox', { name: 'Chyba.txt' })
  assert.ok(await invalid.isDisabled())
  await click('Vypnúť všetky')
  await page.getByText('Zapnuté · 0', { exact: true }).waitFor()
  await click('Zapnúť všetky')
  await page.getByText('Zapnuté · 2', { exact: true }).waitFor()
  assert.equal(await invalid.isChecked(), false)
  await click('Odobrať filter · Chyba.txt')
  await page.getByRole('checkbox', { name: 'Pravidlo B.txt' }).uncheck()
  await a.button('Pravidlá').first().click()
  await page.getByText(/Priradí MCC 231/).waitFor()
  await a.screenshot('filters-custom')
  await click('Použiť filtre')
  await a.check()
  await page.getByText('Filtre · 1', { exact: true }).waitFor()
  await page.getByText('Telekom (231/2)', { exact: true }).waitFor()
  await click('Filtre sietí', false)
  await click('Odobrať filter · Pravidlo A.TXT')
  await click('Pokračovať bez filtrov')
  await page.locator('footer .primary').click()
  await a.end()
  await page.getByText('Filtre · 0', { exact: true }).waitFor()
  await page.getByText('Orange (231/1)', { exact: true }).waitFor()
})
test('Legacy and frequency calculations with separate workspaces', async (t) => {
  const a = await task(t)
  await a.click('Pôvodné zóny', false)
  await a.main(example('meranie_5g.csv'))
  await a.run()
  await a.click('Uložiť výsledky')
  await a.download('Uložiť súbory', 2, 'legacy')
  await a.page.getByRole('button', { name: /Výber úlohy/ }).click()
  await a.click('Frekvencie LTE + 5G', false)
  await a.main(sample('station.sqc'))
  await a.run()
  await a.page.getByText(/Bez filtrov sa zhoda neposudzuje/).waitFor()
  await a.click('Uložiť výsledky')
  const csv = await a.download('Uložiť súbory', 2, 'frequency')
  assert.equal(csv.filter((f) => f.name.includes('_frequencies_')).length, 2)
  for (const { bytes } of csv) {
    const [header, ...records] = bytes.toString().trim().split(/\r?\n/)
    const source = header.split(';').indexOf('Zdrojovy_subor')
    assert.ok(source >= 0 && records.length)
    for (const row of records) assert.equal(row.split(';')[source], 'station.sqc')
  }
  await a.page.getByRole('button', { name: /Výber úlohy/ }).click()
  await a.click('Späť na výsledky · Pôvodné zóny')
  await a.heading('Podľa operátora')
})
test('Narrow viewport, input error recovery and invalid template', async (t) => {
  const a = await task(t, 390, 844)
  await a.screenshot('phone')
  await a.click('Protokol obce', false)
  await a.click('Skontrolovať podklady')
  await a.page.getByRole('alert').waitFor()
  await a.click('5G NSA')
  await a.main(sample('station.sqc'))
  await a.pick('Vybrať merania GSM', sample('gsm.csv'))
  await a.pick('Vybrať mriežku CSV', sample('grid.csv'))
  await a.pick('Vybrať šablónu XLSX', sample('points.xlsx'))
  await a.click('Skontrolovať podklady')
  await a.end()
  const failed = a.page.locator('[data-input="template"][aria-invalid=true]')
  const alert = legacyReference ? a.page.getByRole('alert') : failed.getByRole('alert')
  await alert.waitFor()
  assert.match(await alert.innerText(), /Šablóna XLSX/)
  if (!legacyReference) assert.equal(await failed.evaluate((el) => el === document.activeElement), true)
  assert.equal(await a.page.getByRole('alert').count(), 1)
  await a.screenshot('error')
  await a.pick('Vymeniť · points.xlsx', sample('area.xlsx'))
  assert.equal(await failed.count(), 0)
  await a.run(true)
  await a.heading('Náhľad protokolu')
})
test('Cancel the file check, then process a CSV across multiple read windows', async (t) => {
  const a = await task(t)
  await a.click('Trasa alebo štvorce', false)
  const [head, ...lines] = (await readFile(example('meranie_5g.csv'), 'utf8')).trim().split(/\r?\n/)
  const payload = [head, ...lines.map((row) => (row + '\r\n').repeat(4000).trim())].join('\r\n')
  assert.ok(Buffer.byteLength(payload) > 4 * 256 * 1024)
  await a.main({ name: 'veľká jazda.csv', mimeType: 'text/csv', buffer: Buffer.from(payload) })
  // Cancel as soon as the modal mounts, independent of the host CPU speed.
  await a.page.evaluate(() => {
    const observer = new MutationObserver(() => {
      const cancel = document.querySelector('[role="dialog"] button')
      if (cancel) {
        observer.disconnect()
        cancel.click()
      }
    })
    observer.observe(document.body, { childList: true, subtree: true })
  })
  await a.click('Skontrolovať dáta')
  await a.page
    .getByText(/Spracovanie bolo zrušené/)
    .first()
    .waitFor()
  await a.run()
  await a.heading('Výsledky merania')
})
test('Offline restart and new calculation' + (offline ? ' with full Freemap' : ''), async (t) => {
  const a = await task(t)
  await a.click('Mapa offline a informácie o aplikácii')
  await a.page.getByText('Aplikácia je pripravená na prácu offline.').waitFor({ timeout: 35000 })
  // The cache inventory reads the atlas index on this page. Let it finish
  // before disconnecting so Firefox does not cancel an in-flight response.
  await a.page
    .getByText(/Uložené podklady ·/)
    .first()
    .waitFor({ timeout: 35000 })
  if (offline) {
    await a.page.getByRole('button', { name: /Stiahnuť celú mapu|Doplniť celú mapu/ }).click()
    await a.page.getByText(/Podklady Freemap Slovenska sú uložené/).waitFor({ timeout: 240000 })
  }
  await a.disconnect()
  await a.page.reload({ waitUntil: 'domcontentloaded' })
  await a.heading('Čo chcete vytvoriť?')
  assert.ok(
    await a.page.evaluate(async () => {
      const response = await fetch('./atlas/index.json')
      return response.ok && (await response.json()).chunks.length > 0
    }),
  )
  await homeArt(a.page)
  await a.click('Trasa alebo štvorce', false)
  await a.main(example('meranie_5g.csv'))
  await a.run()
  if (offline) {
    await a.click('Pozrieť na mape')
    await a.map()
    await a.click('Protokol PDF')
    await a.page.getByText('5 máp', { exact: true }).waitFor()
    const [{ bytes }] = await a.download('Uložiť PDF', 1, 'offline')
    assert.equal(bytes.subarray(0, 5).toString(), '%PDF-')
    assert.ok(bytes.length > 120000)
  }
})

if (!process.env.MEASURE_TEST_URL && !legacyReference) {
  const identity = (page) => page.evaluate(() => document.documentElement.dataset.build)
  const prompt = (page) => page.getByRole('dialog', { name: 'Nová verzia je pripravená' })
  const worker = (page) => page.evaluate(() => fetch('./compute.js').then((r) => r.text()))
  const spawn = (page) => page.evaluate(() => new Promise((resolve, reject) => {
    const w = new Worker('./compute.js', { type: 'module', name: 'verify-worker' })
    const timeout = setTimeout(() => { w.terminate(); reject(Error('Worker did not start')) }, 7000)
    w.onmessage = ({ data }) => { clearTimeout(timeout); w.terminate(); resolve(data) }
    w.onerror = () => { clearTimeout(timeout); w.terminate(); reject(Error('Failed to launch worker')) }
  }))
  const upgrade = async (page) => {
    await Promise.all([
      page.waitForEvent('load', { timeout: 30000 }),
      page.getByRole('button', { name: 'Aktualizovať teraz', exact: true }).click(),
    ])
    await page.getByRole('heading', { name: 'Čo chcete vytvoriť?' }).waitFor()
    assert.equal(await prompt(page).count(), 0)
  }
  async function oneShell(page) {
    await page.evaluate(async () => {
      const expected = '100mscript-shell-' + document.documentElement.dataset.build
      const deadline = performance.now() + 12000
      while (true) {
        const reg = await navigator.serviceWorker.getRegistration()
        const keys = (await caches.keys()).filter((key) => key.startsWith('100mscript-shell-'))
        if (reg?.active?.state === 'activated' && !reg.waiting && navigator.serviceWorker.controller === reg.active &&
            keys.length === 1 && keys[0] === expected) return
        if (performance.now() > deadline) throw Error('Expected only ' + expected + ', got ' + keys.join(', '))
        await new Promise((resolve) => setTimeout(resolve, 50))
      }
    })
  }
  const trigger = (page) => page.evaluate(async () => {
    const reg = await navigator.serviceWorker.ready
    await reg.update()
  })
  test('A slow web update preserves another tab across two revisions and works offline', async (t) => {
    const a = await task(t)
    await a.click('Trasa alebo štvorce', false)
    await a.main(example('meranie_5g.csv'))
    await a.run()
    // A user who visited one area should not have to save the whole atlas
    // before updating. Keep this track offline through both worker changes.
    const fetched = []
    a.page.on('request', (req) => {
      if (/\/atlas\/[a-f0-9]{20}\.bin$/.test(req.url())) fetched.push(req.url())
    })
    await a.click('Pozrieť na mape')
    await a.map()
    const visited = fetched.slice()
    assert.ok(visited.length > 0)
    assert.equal(new Set(visited).size, visited.length)
    await a.click('Späť')
    await a.click('Pozrieť na mape')
    await a.map()
    assert.deepEqual(fetched, visited)
    await a.click('Späť')
    const ctx = a.page.context()
    const second = await ctx.newPage()
    await second.goto(address)
    await second.getByRole('heading', { name: 'Čo chcete vytvoriť?' }).waitFor()
    await second.waitForFunction(() => navigator.serviceWorker.controller !== null)
    const first = await identity(second)
    const priorWorker = await worker(a.page)
    // Reject both an old JavaScript file and stale HTML on a partial rollout.
    for (const invalid of ['js', 'html']) {
      stageUpdate(invalid)()
      const status = await second.evaluate(async () => {
        const reg = await navigator.serviceWorker.ready
        const result = new Promise((resolve) => {
          const timer = setTimeout(() => resolve('timed out'), 15000)
          reg.addEventListener('updatefound', () => {
            const worker = reg.installing
            const state = () => {
              if (worker.state !== 'installing') {
                clearTimeout(timer)
                resolve(worker.state)
              }
            }
            worker.addEventListener('statechange', state)
            state()
          }, { once: true })
        })
        await reg.update()
        return result
      })
      assert.equal(status, 'redundant')
      await oneShell(second)
      await second.getByText(/Sťahuje sa nová verzia/).waitFor({ state:'hidden' })
      assert.equal(await prompt(second).count(), 0)
    }
    const release = stageUpdate()
    try {
      await trigger(second)
      await second.getByText(/Sťahuje sa nová verzia/).waitFor({ timeout: 18000 })
    } finally {
      release()
    }
    await prompt(second).waitFor({ timeout: 30000 })
    await prompt(a.page).waitFor({ timeout: 30000 })
    const shots = join(output, 'updates')
    await mkdir(shots, { recursive: true })
    await second.screenshot({ path: join(shots, 'ready.png') })
    await a.page.screenshot({ path: join(shots, 'pending.png') })
    await a.click('Aktualizovať teraz')
    await a.heading('Zahodiť neuložené výsledky?')
    await a.page.keyboard.press('Escape')
    await prompt(a.page).waitFor({ state: 'hidden' })
    await a.button('Nová verzia').waitFor()
    await a.page.getByText('Krok 5 z 5', { exact: true }).waitFor()
    await upgrade(second)
    const newer = await identity(second)
    assert.notEqual(newer, first)
    assert.ok((await worker(second)).endsWith(newer))
    assert.ok((await worker(a.page)) === priorWorker)
    assert.equal(await identity(a.page), first)
    await second.setViewportSize({ width: 375, height: 700 })
    stageUpdate()()
    await trigger(second)
    await prompt(second).waitFor({ timeout: 30000 })
    await second.screenshot({ path: join(shots, 'mobile.png') })
    assert.ok(await prompt(second).evaluate((d) => d.scrollWidth === d.clientWidth && d.contains(document.activeElement)))
    await prompt(a.page).waitFor({ timeout: 30000 })
    await a.disconnect()
    assert.equal(await spawn(second), newer)
    await upgrade(second)
    const latest = await identity(second)
    assert.notEqual(latest, newer)
    assert.equal(await spawn(second), latest)
    assert.ok((await worker(second)).endsWith(latest))
    assert.ok((await worker(a.page)) === priorWorker)
    await a.click('Najprv uložiť')
    const files = await a.download('Uložiť súbory', 2, 'update')
    assert.ok(files.every((f) => f.bytes.length > 0))
    await a.click('Nová verzia')
    await upgrade(a.page)
    assert.equal(await identity(a.page), latest)
    await oneShell(a.page)
    await homeArt(a.page)
    await a.page.reload({ waitUntil: 'domcontentloaded' })
    await a.heading('Čo chcete vytvoriť?')
    assert.equal(await prompt(a.page).count(), 0)
    await a.click('Trasa alebo štvorce', false)
    await a.main(example('meranie_5g.csv'))
    await a.run()
    await a.click('Pozrieť na mape')
    await a.map()
    assert.deepEqual(fetched, visited)
  })

  if (process.env.MEASURE_PREVIOUS_BUILD) test('Legacy tabs upgrade with one refresh without closing the other tab', async (t) => {
    const legacy = await serve(process.env.MEASURE_PREVIOUS_BUILD)
    const ctx = await browser.newContext()
    t.after(async () => { await ctx.close(); legacy.server.close() })
    const a = await ctx.newPage()
    await a.goto(legacy.address)
    await a.waitForFunction(() => navigator.serviceWorker.controller !== null)
    const b = await ctx.newPage()
    await b.goto(legacy.address)
    const previous = await worker(b)
    assert.equal(await identity(a), undefined)
    legacy.upgrade()
    await a.evaluate(async () => {
      const complete = new Promise((resolve) => navigator.serviceWorker.addEventListener('controllerchange', () => resolve(true), { once: true }))
      await (await navigator.serviceWorker.ready).update()
      await Promise.race([complete, new Promise((_, reject) => setTimeout(() => reject(Error('Legacy activation failed')), 30000))])
    })
    await ctx.setOffline(true)
    await a.reload({ waitUntil: 'domcontentloaded' })
    await a.getByRole('heading', { name: 'Čo chcete vytvoriť?' }).waitFor()
    assert.match(await identity(a), /^[a-f0-9]{16}$/)
    assert.ok((await worker(b)) === previous)
    assert.equal(await identity(b), undefined)
    await b.reload({ waitUntil: 'domcontentloaded' })
    assert.equal(await identity(a), await identity(b))
    await oneShell(b)
  })
}
