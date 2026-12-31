// Measure the actual map screen. Zoom in and out over the same track using
// requestAnimationFrame so slow draws are included in the observed interval.
export async function measureMap(page, address, path, check) {
  // Measure on the page clock. Playwright's locator retries can be hundreds
  // of ms apart, so a waitFor() return time isn't a first-frame timestamp.
  await page.addInitScript(() => {
    const clock = window.__mapClock = {}
    const afterPaint = (ready, start, key) => {
      let scheduled = false
      const observer = new MutationObserver(() => {
        if (scheduled || !ready()) return
        scheduled = true
        requestAnimationFrame(() => requestAnimationFrame(() => {
          if (ready()) {
            clock[key] = performance.now() - start
            observer.disconnect()
          } else scheduled = false
        }))
      })
      observer.observe(document, { childList: true, subtree: true })
    }
    afterPaint(() => Array.from(document.querySelectorAll('button'))
      .some(b => b.textContent.includes('Trasa alebo štvorce')), 0, 'home')
    document.addEventListener('click', event => {
      if (event.target.closest('button')?.textContent.trim() !== 'Ukázať na mape') return
      afterPaint(() => document.querySelector('.legend canvas')
        && document.querySelector('.map-canvas')
        && !document.querySelector('.map-status .loading'), performance.now(), 'openMap')
    }, true)
  })
  await page.goto(address, { waitUntil: 'domcontentloaded' })
  const button = (name, exact = true) => page.getByRole('button', { name, exact })
  await button('Trasa alebo štvorce', false).waitFor()
  await page.waitForFunction(() => window.__mapClock.home > 0)
  await button('Trasa alebo štvorce', false).click()
  const picker = page.waitForEvent('filechooser')
  await button('Vybrať CSV alebo SQC').click()
  await (await picker).setFiles(path)
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  await button('Ukázať na mape').click()
  await page.locator('.legend canvas').first().waitFor({ timeout: 60000 })
  await page.getByText('Načítavam mapu…').waitFor({ state: 'hidden', timeout: 60000 })
  if (await page.getByRole('alert').count()) throw Error('Map failed to render')
  await page.waitForFunction(() => window.__mapClock.openMap > 0)
  const { home, openMap } = await page.evaluate(() => window.__mapClock)
  if (check) await check()
  const report = await page.locator('canvas.map-canvas').evaluate(async (canvas) => {
    const { x, y, width, height } = canvas.getBoundingClientRect()
    const samples = []
    const next = () => new Promise((resolve) => requestAnimationFrame(() => resolve(performance.now())))
    let last = await next()
    for (let i = 0; i < 64; i++) {
      canvas.dispatchEvent(
        new WheelEvent('wheel', {
          clientX: x + width / 2,
          clientY: y + height / 2,
          deltaY: i % 16 < 8 ? -12 : 12,
          bubbles: true,
          cancelable: true,
        }),
      )
      const t = await next()
      if (i >= 4) samples.push(t - last)
      last = t
    }
    samples.sort((a, b) => a - b)
    const p = (q) => +samples[Math.floor(samples.length * q)].toFixed(2)
    return { medianFrame: p(0.5), p95Frame: p(0.95) }
  })
  return { home: +home.toFixed(2), openMap: +openMap.toFixed(2), ...report }
}
