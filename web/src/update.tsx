import { useLayoutEffect, useRef, useState } from 'preact/hooks'
import { RefreshCw } from 'lucide-preact'
import { ui } from './state'

const revision = document.documentElement.dataset.build
let available = ''
let deferred = ''
let reloading = false

function changed(phase?: 'installing' | 'ready') {
  if (ui.webUpdate === phase) return
  ui.webUpdate = phase
  ui.refresh()
}

export function watchUpdates() {
  if (!revision || !('serviceWorker' in navigator)) return
  const workers = navigator.serviceWorker
  const ask = () => workers.controller?.postMessage({ type: '100mscript:version', revision })
  workers.addEventListener('message', (e) => {
    if (e.source !== workers.controller || e.data?.type !== '100mscript:active') return
    const next = e.data.revision
    if (typeof next !== 'string' || !/^[0-9a-f]{16}$/.test(next)) return
    if (next === revision) {
      available = ''
      if (ui.webUpdate === 'ready') changed()
    } else if (available !== next) {
      available = next
      if (ui.webUpdate === 'ready') ui.refresh()
      else changed('ready')
    }
  })
  workers.addEventListener('controllerchange', ask)
  window.addEventListener('pageshow', ask)
  ask()
  workers.register('./sw.js', { updateViaCache: 'none' }).then((registration) => {
    const observe = () => {
      const job = registration.installing
      if (!job || !registration.active || available) return
      changed('installing')
      job.addEventListener('statechange', () => {
        if (job.state === 'redundant' && !available && !registration.installing) changed()
        if (job.state === 'activated') ask()
      })
    }
    registration.addEventListener('updatefound', observe)
    observe()
    ask()
    // Long-running tabs also check when the user returns or reconnects.
    let last = Date.now()
    const check = () => {
      if (document.hidden || !navigator.onLine || Date.now() - last < 5 * 60_000) return
      last = Date.now()
      void registration.update().catch(() => {})
    }
    document.addEventListener('visibilitychange', check)
    window.addEventListener('online', check)
  }).catch(() => ui.log('Prehliadač nepovolil prípravu aplikácie na prácu offline.'))
}

export function allowUpdateReload() {
  return reloading && !ui.progress
}

export function UpdateButton() {
  if (!available || deferred !== available) return null
  return (
    <button class="text-btn reopen-update" aria-label="Nová verzia" title="Aktualizovať aplikáciu"
      onClick={() => { deferred = ''; ui.refresh() }}>
      <RefreshCw /><span>Nová verzia</span>
    </button>
  )
}

export function UpdatePrompt() {
  if (ui.progress || !available || deferred === available) return null
  return <UpdateDialog key={available} />
}

function UpdateDialog() {
  const box = useRef<HTMLDialogElement>(null)
  const [confirmLoss, setConfirmLoss] = useState(false)
  const pending = ui.pending
  const dirty = pending.length > 0
  const loaded = [...ui.spaces.values()].some(({ job: j }) =>
    j.main.length || j.grid || j.template || j.lte.length || j.gsm.length || j.rules.length)
  useLayoutEffect(() => {
    const dialog = box.current!
    dialog.showModal()
    return () => dialog.close()
  }, [])
  const later = () => {
    deferred = available
    ui.refresh()
  }
  const save = () => {
    if (ui.progress) return
    later()
    if (ui.map) ui.leaveMap()
    const next = pending.find((space) => space === ui.current) || pending[0]
    if (next !== ui.current) ui.select(next.job.task, true)
    ui.go('export')
  }
  const reload = () => {
    if (ui.progress || reloading) return
    if (ui.pending.length && !confirmLoss) {
      setConfirmLoss(true)
      box.current?.querySelector<HTMLButtonElement>('.update-later')?.focus()
      return
    }
    reloading = true
    location.reload()
  }
  return (
    <dialog ref={box} class="update-dialog" aria-labelledby="update-heading" aria-describedby="update-detail"
      onCancel={(e) => { e.preventDefault(); later() }}>
      <div class="update-icon"><RefreshCw /></div>
      <h2 id="update-heading">{confirmLoss && dirty ? 'Zahodiť neuložené výsledky?' : 'Nová verzia je pripravená'}</h2>
      <p id="update-detail">
        {dirty
          ? 'V tejto karte sú neuložené výsledky. Po aktualizácii ich stratíte. Ostatné karty zostanú otvorené.'
          : loaded
            ? 'Obnoví sa iba táto karta. Súbory v nej budete musieť načítať znova. V ostatných kartách môžete ďalej pracovať.'
            : 'Obnoví sa iba táto karta. V ostatných kartách môžete ďalej pracovať.'}
      </p>
      <div class="update-actions">
        <button class="update-later" onClick={later}>Neskôr</button>
        {dirty && !confirmLoss && <button class="primary" onClick={save}>Najprv uložiť</button>}
        <button class={dirty ? (confirmLoss ? 'danger' : 'text-btn') : 'primary'} onClick={reload}>
          {dirty && confirmLoss ? 'Zahodiť a aktualizovať' : 'Aktualizovať teraz'}
        </button>
      </div>
    </dialog>
  )
}
