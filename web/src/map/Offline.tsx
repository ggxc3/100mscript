import { useEffect, useState } from 'preact/hooks'
import { HardDriveDownload, Trash2 } from 'lucide-preact'
import { ui } from '../state'
import { Note, Panel } from '../components'
import { friendly, number } from '../types'
import { saved, storeMap, dropMap } from './cache'

type Stored = Awaited<ReturnType<typeof saved>>
export function Offline() {
  const [stored, set] = useState<Stored>()
  const [error, setError] = useState('')
  const [ready, setReady] = useState(navigator.serviceWorker?.controller?.state === 'activated')
  const check = () =>
    saved()
      .then(set)
      .catch((e) => setError(friendly(e)))
  useEffect(() => {
    if (!('caches' in globalThis) || !navigator.serviceWorker) {
      setError('Prehliadač nepodporuje offline úložisko na tejto adrese.')
      return
    }
    void check()
    const workers = navigator.serviceWorker
    let controller: ServiceWorker | null = null
    const changed = () => {
      if (controller !== workers.controller) {
        controller?.removeEventListener('statechange', changed)
        controller = workers.controller
        controller?.addEventListener('statechange', changed)
      }
      setReady(controller?.state === 'activated')
    }
    workers.addEventListener('controllerchange', changed)
    // An installation can finish between render and this effect.
    changed()
    return () => {
      workers.removeEventListener('controllerchange', changed)
      controller?.removeEventListener('statechange', changed)
    }
  }, [])
  async function install() {
    const stop = new AbortController()
    await ui.work(
      'Ukladám Freemap Slovenska',
      async (update) => {
        await storeMap(
          (percent) => update({ phase: Math.round(percent) + ' % · verejné mapové podklady', percent }),
          stop.signal,
        )
        ui.notify('Podklady Freemap Slovenska sú uložené v tomto prehliadači.')
      },
      () => stop.abort(),
    )
    await check()
  }
  async function clear() {
    if (!confirm('Odstrániť uložené mapové podklady z tohto prehliadača?')) return
    try {
      await dropMap()
      await check()
      ui.notify('Uložené podklady boli odstránené.')
    } catch (e) {
      ui.fail(e)
    }
  }
  return (
    <Panel title="Mapa offline · Freemap Slovenska">
      <p>
        Pri pripojení sa priebežne ukladajú časti mapy pre zobrazenú oblasť. Ak chcete pracovať bez internetu alebo
        bez ďalších požiadaviek na podklady, najprv stiahnite celú mapu.
      </p>
      {ready ? (
        <Note kind="ok">Aplikácia je pripravená na prácu offline.</Note>
      ) : (
        <Note kind="warn">
          Dostupnosť aplikácie offline zatiaľ nie je potvrdená. Pri prvom otvorení počkajte na uloženie programu.
        </Note>
      )}
      {error && <Note kind="warn">{error}</Note>}
      {stored && (
        <>
          <p class="sm">
            Uložené podklady · {number(stored.bytes / 1e6, 1)} z {number(stored.total / 1e6, 1)} MB
          </p>
          <progress value={stored.bytes} max={stored.total} />
          <div class="row wrap-row">
            <button class="primary" onClick={install}>
              <HardDriveDownload />
              {stored.done ? 'Overiť uloženú mapu' : stored.count ? 'Doplniť celú mapu' : 'Stiahnuť celú mapu'}
            </button>
            {!!stored.count && (
              <button onClick={clear}>
                <Trash2 />
                Odstrániť podklady
              </button>
            )}
          </div>
        </>
      )}
      <p class="sm">
        Použite tú istú adresu a profil prehliadača. V súkromnom okne, po vymazaní dát stránky alebo pri nedostatku
        miesta môžu uložené podklady zmiznúť.
      </p>
      <p class="sm">
        Freemap Slovakia · © OpenStreetMap contributors ·{' '}
        <a href="./atlas/ODbL.txt" target="_blank" rel="noopener">
          Zdroj dát a licencia ODbL 1.0
        </a>
      </p>
    </Panel>
  )
}
