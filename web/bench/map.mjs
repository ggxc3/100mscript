// Measure the actual map screen. Zoom in and out over the same track using
// requestAnimationFrame so slow draws are included in the observed interval.
export async function measureMap(page, address, path) {
  const started = performance.now()
  await page.goto(address, { waitUntil: 'domcontentloaded' })
  const button = (name, exact = true) => page.getByRole('button', { name, exact })
  await button('Trasa alebo štvorce', false).waitFor()
  const home = performance.now() - started
  await button('Trasa alebo štvorce', false).click()
  const picker = page.waitForEvent('filechooser')
  await button('Vybrať CSV alebo SQC').click()
  await (await picker).setFiles(path)
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  const initial = performance.now()
  await button('Ukázať na mape').click()
  await page.locator('.legend canvas').first().waitFor({ timeout: 60000 })
  await page.getByText('Načítavam mapu…').waitFor({ state: 'hidden', timeout: 60000 })
  if (await page.getByRole('alert').count()) throw Error('Map failed to render')
  const map = performance.now() - initial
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
  return { home: Math.round(home), openMap: Math.round(map), ...report }
}
