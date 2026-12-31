import type { Result } from '../state'
import type { Inputs, Progress } from '../compute'
import { backdrop } from './atlas'
import { paint } from './draw'
import { netLabel } from './data'
import { tunnels } from './tunnels'

function jpeg(canvas: HTMLCanvasElement) {
  return new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (b) => (b ? resolve(b) : reject(Error('Nepodarilo sa vytvoriť obraz mapy.'))),
      'image/jpeg',
      0.95,
    ),
  )
}
export async function snapshots(result: Result, dark: boolean, update: (value: Progress) => void) {
  const m = result.map,
    f = result.form
  const pages = m.pages(f.scope, f.choice)
  const inputs: Inputs = {}
  // Static, versioned shell resources, cached with the application for offline use.
  await Promise.all([440, 675].map(async (weight) => {
    const name = 'InterReport-' + weight + '.ttf'
    const response = await fetch('./' + name)
    if (!response.ok) throw Error('Písmo pre protokol sa nepodarilo načítať.')
    inputs['fonts/' + name] = await response.blob()
  }))
  const maps: object[] = []
  if (!pages.length) return { maps, inputs }
  update({ phase: 'Pripravujem výrez mapy', percent: 3 })
  await document.fonts.ready
  const view = m.savedView ?? (await m.fit(1040, 720, m.stage === 'results' ? 'results' : 'both'))
  const base = await backdrop(view, dark)
  if (base.incomplete)
    throw Error(
      'Chýba časť podkladu Freemap pre tento výrez. Pripojte sa na internet, stiahnite mapu alebo vyberte PDF bez máp.',
    )
  const tubes = m.style.tunnels ? await tunnels() : []
  const canvas = document.createElement('canvas')
  const scale = Math.min(4, 2800 / Math.max(view.width, view.height))
  canvas.width = Math.round(view.width * scale)
  canvas.height = Math.round(view.height * scale)
  const ctx = canvas.getContext('2d', { alpha: false })
  if (!ctx) throw Error('Prehliadač nedokázal pripraviť mapu.')
  ctx.scale(scale, scale)
  try {
    for (const [i, page] of pages.entries()) {
      update({ phase: 'Mapa ' + (i + 1) + ' z ' + pages.length, percent: 5 + (60 * i) / pages.length })
      const { layer, stage, series } = page
      const scene = await m.scene(view, dark, layer, stage, series)
      const { legend, info } = paint(ctx, scene, base, tubes)
      const raw = scene.showRaw
        ? scene.net !== null && scene.net >= 0
          ? 'Merania ' + netLabel(scene.net)
          : 'Pôvodné merania'
        : ''
      const description = [
        layer ? m.description(layer) : '',
        raw,
        scene.showRaw && m.rawFile >= 0 ? 'vstup č. ' + (m.rawFile + 1) : '',
      ]
        .filter(Boolean)
        .join('  ·  ')
      const title =
        stage === 'results'
          ? 'Mapa výsledkov'
          : stage === 'both'
            ? 'Mapa výsledkov a meraní'
            : 'Mapa pôvodných meraní'
      maps.push({ aspect: view.width / view.height, title, description, legend, counts: info })
      inputs['maps/' + i + '.jpg'] = await jpeg(canvas)
    }
  } finally {
    canvas.width = canvas.height = 0
  }
  return { maps, inputs }
}
