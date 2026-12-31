import { ArrowLeft, ArrowRight, Copy, Crosshair, X } from 'lucide-preact'
import { useState } from 'preact/hooks'
import { ui } from '../state'
import { friendly, networkLabel, number } from '../types'
import type { Marker } from '../types'
import { Fold, IconButton, Note, Table, Text } from '../components'
import { PL, RAW, netLabel, outcomes, samePick } from './data'
import { localTime } from './controller'
import type { MapController } from './controller'
import type { Raw } from './data'

function GPS({ value }: { value: string }) {
  return (
    <div class="row">
      <div class="grow">
        <small>GPS</small>
        <span class="coordinates">{value}</span>
      </div>
      <IconButton
        label="Skopírovať GPS súradnice"
        onClick={() =>
          navigator.clipboard
            .writeText(value)
            .then(() => ui.notify('GPS súradnice sú skopírované.'))
            .catch(ui.fail)
        }
      >
        <Copy />
      </IconButton>
    </div>
  )
}
function Rows({ values }: { values: ([string, string] | false | undefined | null)[] }) {
  return (
    <dl class="facts">
      {values.map(
        (item) =>
          item && (
            <div key={item[0]}>
              <dt>{item[0]}</dt>
              <dd>{item[1]}</dd>
            </div>
          ),
      )}
    </dl>
  )
}
function RawDetails({ raw, index }: { raw: Raw; index: number }) {
  const n = index * RAW,
    p = raw.data
  return (
    <>
      <h3>{raw.name}</h3>
      <Rows
        values={[
          ['Pôvodný riadok', number(p[n + 5])],
          ['Čas', localTime(p[n + 3])],
          ['Sieť', Number.isFinite(p[n + 4]) ? netLabel(p[n + 4]) : 'Bez identifikácie'],
          Number.isFinite(p[n + 8]) && [raw.power || 'Výkon', number(p[n + 8], 2) + ' dBm'],
          Number.isFinite(p[n + 9]) && ['SINR', number(p[n + 9], 2) + ' dB'],
          Number.isFinite(p[n + 10]) && ['PCI', String(p[n + 10])],
          Number.isFinite(p[n + 11]) && [raw.frequency || 'Frekvencia', number(p[n + 11], 0)],
        ]}
      />
      <GPS value={p[n + 6].toFixed(6) + ', ' + p[n + 7].toFixed(6)} />
    </>
  )
}
function Route({ c, marker }: { c: MapController; marker: Marker }) {
  const id = marker.cell[0],
    j = ui.job,
    m = c.m
  const allowed =
    m.origin.main.map((x) => x.path).join('/') === j.main.map((x) => x.path).join('/') &&
    j.segmented &&
    j.params.size === m.origin.params.size &&
    j.params.contiguous === m.origin.params.contiguous &&
    j.tech === m.origin.tech
  if (!allowed) return <Note>Pre výber rozsahu znovu spracujte aktuálnu trasu.</Note>
  const start = c.routeStart
  const times = Object.entries(marker.intervals || {})
  function choose(i: 0 | 1) {
    j.span[i] = id
    const [a, b] = j.span
    if (a !== null && b !== null && a > b) j.span[1 - i] = null
    ui.refresh()
  }
  return (
    <Fold title="Rozsah ďalšieho výpočtu" open>
      <div class="row wrap-row">
        <button class="minor" onClick={() => choose(0)}>
          Od úseku {j.span[0] ?? ''}
        </button>
        <button class="minor" onClick={() => choose(1)}>
          Po úsek {j.span[1] ?? ''}
        </button>
        <button class="text-btn" onClick={() => ui.edit(true)}>
          Celá trasa
        </button>
      </div>
      {j.span.some((n) => n !== null) && (
        <button class="minor" onClick={() => ui.leaveMap('settings')}>
          Prejsť na nastavenia
        </button>
      )}
      {times.map(([source, [a, b]]) => {
        const ok = !start || start.source === +source || j.params.contiguous
        return (
          <div key={source}>
            <small>
              {j.main[+source]?.file.name} · {localTime(a)}
            </small>
            <button
              class="text-btn"
              disabled={!ok}
              onClick={() => {
                if (start) void c.applyCut(Math.min(a, start.a), Math.max(b, start.b))
                else {
                  c.routeStart = { source: +source, a, b }
                  ui.refresh()
                }
              }}
            >
              {!start ? 'Začať výrez' : ok ? 'Ukončiť výrez' : 'Iný prejazd'}
            </button>
          </div>
        )
      })}
      {start && (
        <button
          class="minor"
          onClick={() => {
            c.routeStart = undefined
            ui.refresh()
          }}
        >
          Zrušiť výber času
        </button>
      )}
    </Fold>
  )
}
function ResultDetails({ c, marker }: { c: MapController; marker: Marker }) {
  const m = c.m,
    detail = marker.detail,
    job = m.origin,
    l = m.active!
  const data = marker.reading === 'Generated' ? {} : Object.values(marker.reading)[0]
  const pos = m.indoor ? 1 : 0,
    status = c.scene!.points[m.selected!.index * PL + 3 + pos]
  const power = data.power ?? data.rsrp ?? data.strongest
  const checked = job.enabled.length > 0
  const label = job.segmented
    ? 'Úsek ' + marker.cell[0]
    : job.points
      ? 'Stanovište ' + marker.cell[0]
      : job.area
        ? 'Zóna ' + marker.cell[0]
        : 'Štvorec ' + marker.cell.join(' / ')
  const source = detail.source
  const sources =
    l.technology === 'GSM' && job.needsGsm
      ? job.gsm
      : l.technology === 'LTE' && job.needsLte && !job.embedded
        ? job.lte
        : job.main
  return (
    <>
      <h3>{label}</h3>
      <span class="sm">{m.description(l)}</span>
      <Note kind={status === 0 ? 'ok' : status === 1 || status === 2 ? 'warn' : 'info'}>
        {outcomes[status]}
        {status === 3 ? ' · Silu signálu nepoznáme.' : ''}
      </Note>
      <Rows
        values={[
          detail.best_network && ['Najlepšia sieť', networkLabel(...detail.best_network)],
          typeof data.measured === 'number' && [
            'Vyhovujúce siete',
            String(m.indoor ? data.inside : data.outside) + ' z ' + data.measured,
          ],
          typeof power === 'number' && [m.result?.value.signals?.[0] || 'Výkon', number(power, 2) + ' dBm'],
          typeof data.sinr === 'number' && [m.result?.value.signals?.[1] || 'SINR', number(data.sinr, 2) + ' dB'],
          Array.isArray(data.lte) && ['Potvrdenie LTE', data.lte[pos] ? 'Áno' : 'Nie'],
          detail.nr != null && ['Príznak NR', detail.nr ? 'Áno' : 'Nie'],
          detail.pci != null && ['PCI', String(detail.pci)],
          detail.frequency_hz != null && ['Frekvencia', number(detail.frequency_hz / 1e6, 3) + ' MHz'],
          !!detail.samples && ['Vzorky', number(detail.samples)],
          detail.area && ['Obyvatelia', number(detail.area[1])],
          detail.area && ['Stred UTM', detail.area[0].join(', ')],
          detail.radius_counts && ['V polomere / mimo', detail.radius_counts.map((v) => number(v)).join(' / ')],
          source && [
            'Zdroj',
            (sources[source[0]]?.file.name || 'Vstup ' + (source[0] + 1)) + ' · riadok ' + source[1],
          ],
        ]}
      />
      {marker.channels && (
        <Table head={['MHz', 'RSRP', 'Vzorky', 'Stred', 'BW']}>
          {marker.channels.map((v, i) => (
            <tr key={i}>
              <td>{number(v.hz / 1e6, 3)}</td>
              <td>{number(v.power, 2)}</td>
              <td>{v.samples}</td>
              <td>{checked ? (v.matching ? 'Áno' : 'Nie') : '–'}</td>
              <td>{checked ? (v.matching_bw ? 'Áno' : 'Nie') : '–'}</td>
            </tr>
          ))}
        </Table>
      )}
      <GPS value={marker.coordinates.join(', ')} />
      {job.mode === 'coverage' && job.segmented && <Route c={c} marker={marker} />}
    </>
  )
}
function PlaceSearch({ c }: { c: MapController }) {
  const [term, setTerm] = useState('')
  const [error, setError] = useState('')
  const [waiting, setWaiting] = useState(false)
  const job = c.m.origin
  if (c.m.stage === 'raw' || !c.m.active || !(job.segmented || job.area || job.points)) return null
  const label = job.area ? 'Číslo zóny' : job.points ? 'Stanovište' : 'Číslo úseku'
  return (
    <form class="stack" onSubmit={async (e) => {
      e.preventDefault()
      if (waiting || c.busy) return
      const input = e.currentTarget.querySelector('input')
      setWaiting(true)
      setError('')
      try {
        if (await c.findPlace(term)) {
          setTerm('')
          input?.blur()
        }
      } catch (reason) {
        setError(friendly(reason))
      } finally {
        setWaiting(false)
      }
    }} onKeyDown={(e) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.currentTarget.querySelector('input')?.blur()
      }
    }}>
      <div class="row find-place">
        <Text class="grow" label={label} placeholder="Podľa CSV" value={term}
          disabled={waiting} set={(v) => { setTerm(v); setError('') }} />
        <button class="minor" type="submit" disabled={waiting || c.busy}>Nájsť</button>
      </div>
      {error && <Note kind="warn">{error}</Note>}
    </form>
  )
}
export function Detail({ c }: { c: MapController }) {
  const p = c.m.selected,
    g = c.gridCell
  return (
    <div class="stack">
      <div class="row">
        <h2 class="grow">Detail bodu</h2>
        <IconButton label="Predchádzajúci bod" onClick={() => c.move(-1)}>
          <ArrowLeft />
        </IconButton>
        <IconButton label="Vycentrovať vybraný bod" disabled={!p} onClick={c.center}>
          <Crosshair />
        </IconButton>
        <IconButton label="Nasledujúci bod" onClick={() => c.move(1)}>
          <ArrowRight />
        </IconButton>
      </div>
      <PlaceSearch c={c} key={c.m.index} />
      {g ? (
        <>
          <h3>Mriežka územia · ID {g.id}</h3>
          <Rows
            values={[
              ['Kód obce', g.code || '–'],
              ['Obyvatelia', number(g.residents)],
              ['UTM 34N', g.center.join(', ')],
            ]}
          />
        </>
      ) : !p ? (
        <p class="sm">Kliknite na značku alebo použite šípky na prechádzanie bodov.</p>
      ) : p.raw ? (
        <RawDetails raw={p.raw} index={p.index} />
      ) : c.focus ? (
        <ResultDetails c={c} marker={c.focus} />
      ) : (
        <p class="sm">Načítavam detail…</p>
      )}
      {p && c.options.length > 1 && (
        <button
          class="minor"
          onClick={() => {
            const at = c.options.findIndex((v) => samePick(p, v))
            c.choose(c.options[(at + 1) % c.options.length])
          }}
        >
          Ďalší v mieste · {c.options.findIndex((v) => samePick(p, v)) + 1} z {c.options.length}
        </button>
      )}
      {(p || g) && (
        <button
          class="minor"
          onClick={() => {
            c.clear()
            c.update()
          }}
        >
          <X />
          Zrušiť výber
        </button>
      )}
    </div>
  )
}
