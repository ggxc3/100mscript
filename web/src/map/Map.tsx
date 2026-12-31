import { UpdateButton } from '../update'
import { useLayoutEffect, useMemo, useRef } from 'preact/hooks'
import {
  ArrowLeft,
  Check,
  Clock,
  Expand,
  FileText,
  Globe,
  Layers,
  LocateFixed,
  Minus,
  Moon,
  PanelRightClose,
  PanelRightOpen,
  Plus,
  RotateCcw,
  Sun,
} from 'lucide-preact'
import { ui } from '../state'
import { IconButton, Note, Notice, Select, Tabs, Toggle, Fold } from '../components'
import { layerLabel, number } from '../types'
import { colors, netLabel, pickedTime, RAW } from './data'
import type { Stage } from './data'
import { MapController, localTime } from './controller'
import { Appearance } from './Appearance'
import { Detail } from './Detail'
import { stamp } from './draw'

function Legend({ c }: { c: MapController }) {
  const list = c.painted?.legend || []
  return (
    <div class="legend">
      {list.map((item) => (
        <div key={item.key}>
          <canvas
            width="42"
            height="42"
            aria-hidden="true"
            ref={(el) => {
              if (!el) return
              const ctx = el.getContext('2d')!
              ctx.setTransform(2, 0, 0, 2, 0, 0)
              ctx.clearRect(0, 0, 21, 21)
              stamp(
                ctx,
                { shape: item.shape, width: 13, height: 8, orientation: 'fixed', border: 0 },
                true,
                6,
                0,
                10.5,
                10.5,
                colors(ui.dark, c.m.style)[item.key],
                ui.dark,
                item.key <= 3 && c.m.style.marks ? item.key : -1,
              )
            }}
          />
          <span class="grow">{item.label}</span>
          <b>{number(item.value)}</b>
        </div>
      ))}
      {!list.length && !c.busy && c.scene && (
        <p class="sm">
          Vo výreze nie sú viditeľné body.{' '}
          <button class="text-btn" onClick={c.fit}>
            Zobraziť všetko
          </button>
        </p>
      )}
      <small>{c.painted?.info}</small>
    </div>
  )
}
function RawFilter({ c }: { c: MapController }) {
  const m = c.m,
    raw = m.rawData
  if (!raw?.length) return null
  const files: [string, string][] = [
    ['-1', 'Všetky merania'],
    ...raw.map((r): [string, string] => [String(r.idx), r.name]),
  ]
  const nets: [string, string][] = [
    ['', 'Všetky siete'],
    ...m.networks.map((key): [string, string] => [String(key), netLabel(key)]),
  ]
  const skipped = raw.reduce((n, r) => n + r.skipped, 0)
  return (
    <>
      <Select
        label="Meranie"
        choices={files}
        value={String(m.rawFile)}
        set={(v) => {
          m.rawFile = +v
          m.rawNetwork = null
          c.clear()
          void c.refresh()
        }}
      />
      <Select
        label="Sieť merania"
        choices={nets}
        value={String(m.rawNetwork ?? '')}
        set={(v) => {
          m.rawNetwork = v === '' ? null : +v
          c.clear()
          void c.refresh()
        }}
      />
      {!!skipped && <small>Bez použiteľnej polohy GPS · {number(skipped)}</small>}
    </>
  )
}
function Cut({ c }: { c: MapController }) {
  const t = c.tunnel,
    visible = c.visibleTunnels
  const start = c.ends[0],
    end = c.ends[1]
  return (
    <div class="stack">
      <h2>Vynechať časový úsek</h2>
      <Note>
        {c.replaceEnd !== undefined
          ? 'Označte nový bod ' + (c.replaceEnd ? 'B' : 'A') + ' na mape.'
          : !start
            ? 'Kliknite na prvý bod jazdy alebo na názov tunela.'
            : !end
              ? 'Teraz vyberte druhý bod jazdy.'
              : 'Skontrolujte vybrané časy. Do výpočtu sa úsek nezahrnie.'}
      </Note>
      {c.ends.map((p, i) => {
        const list = c.candidates[i]
        return (
          <div key={i}>
            {list?.length > 1 ? (
              <Select
                label={i ? 'B · druhý bod' : 'A · prvý bod'}
                value={String(list.indexOf(p))}
                choices={list.map((v, k): [string, string] => [
                  String(k),
                  localTime(pickedTime(v)) + ' · ' + v.raw.data[v.index * RAW + 5],
                ])}
                set={(v) => {
                  c.ends[i] = list[+v]
                  c.update()
                }}
              />
            ) : (
              <>
                <h3>{i ? 'B · druhý bod' : 'A · prvý bod'}</h3>
                <span>{localTime(pickedTime(p))}</span>
              </>
            )}
            <div class="row">
              <small class="grow">
                {p.raw.name} · riadok {p.raw.data[p.index * RAW + 5]}
              </small>
              <button
                class="minor"
                onClick={() => {
                  c.replaceEnd = c.replaceEnd === i ? undefined : i
                  ui.refresh()
                }}
              >
                {c.replaceEnd === i ? 'Zrušiť' : 'Zmeniť'}
              </button>
            </div>
          </div>
        )
      })}
      {start && end && (
        <p class="sm">
          Trvanie · {number(Math.abs(pickedTime(start) - pickedTime(end)) / 1000, 3)} s<br />
          Výluka zahŕňa oba okamihy a platí pre všetky spracované súbory.
        </p>
      )}
      {start && end && c.replaceEnd === undefined && (
        <button class="primary" onClick={() => c.applyCut(pickedTime(start), pickedTime(end))}>
          <Check />
          {c.state.editIndex === undefined ? 'Pridať úsek' : 'Zmeniť úsek'}
        </button>
      )}
      {start && (
        <button
          class="minor"
          onClick={() => {
            c.clear()
            c.update()
          }}
        >
          <RotateCcw />
          Vybrať znova
        </button>
      )}
      {!!visible.length && (
        <Select
          label="Tunely vo výreze"
          value={t ? String(visible.indexOf(t)) : ''}
          choices={([['', 'Vyberte tunel']] as [string, string][]).concat(
            visible.map((v, i) => [String(i), v.name]),
          )}
          set={(v) => {
            if (v !== '') c.pickTube(visible[+v])
            else {
              c.tunnel = undefined
              ui.refresh()
            }
          }}
        />
      )}
      {t && (
        <>
          <h3>{t.name}</h3>
          {!c.passes.length && (
            <p class="sm">Nenašiel sa súvislý prejazd medzi portálmi. Vyberte dva body ručne.</p>
          )}
          {c.passes.map((pair, i) => (
            <button
              class="minor"
              key={i}
              onClick={() => {
                c.ends = pair.slice()
                c.candidates = [[pair[0]], [pair[1]]]
                c.tunnel = undefined
                c.update()
              }}
            >
              {localTime(pickedTime(pair[0]))} – {localTime(pickedTime(pair[1]))}
            </button>
          ))}
        </>
      )}
      <RawFilter c={c} />
      <button class="minor" onClick={() => (c.steered ? ui.back() : c.setCut(false))}>
        Zrušiť výber úseku
      </button>
    </div>
  )
}
function LayersPanel({ c }: { c: MapController }) {
  const m = c.m,
    st = m.style
  return (
    <div class="stack">
      {m.hasPoints && (
        <Tabs
          label="Obsah mapy"
          choices={{ results: 'Výsledky', raw: 'Merania', both: 'Oboje' }}
          value={m.stage}
          set={(v: Stage) => c.change(v)}
        />
      )}
      {m.stage !== 'raw' && (
        <>
          <Select
            label="Vrstva výsledkov"
            choices={m.layers.map((l): [string, string] => [String(l.id), layerLabel(l)])}
            value={String(m.index)}
            set={(v) => c.change(m.stage, +v)}
          />
          {m.origin.coverage && (
            <Tabs
              label="Prostredie"
              choices={{ out: 'Vonku', in: 'Vnútri' }}
              value={m.indoor ? 'in' : 'out'}
              set={(v) => {
                m.result!.indoor = v === 'in'
                c.update()
              }}
            />
          )}
        </>
      )}
      {m.stage !== 'results' && <RawFilter c={c} />}
      {m.stage === 'raw' && (
        <Toggle
          label="Farby podľa výkonu signálu"
          checked={st.power}
          set={(v) => {
            st.power = v
            c.update()
          }}
        />
      )}
      <Legend c={c} />
      <hr />
      <h3>Podklad Freemap</h3>
      <Toggle
        label="Názvy a orientačné body"
        checked={st.names}
        set={(v) => {
          st.names = v
          c.update()
        }}
      />
      <Toggle
        label="Tunely a portály"
        checked={st.tunnels}
        set={(v) => {
          st.tunnels = v
          c.update()
        }}
      />
      <Toggle
        label="Pravouhlá sieť"
        checked={st.grid}
        set={(v) => {
          st.grid = v
          c.update()
        }}
      />
      {(!m.origin.segmented || m.grid) && (
        <Toggle
          label={m.origin.points ? 'Polomery stanovíšť' : 'Obrysy a výplň zón'}
          checked={st.zones}
          set={(v) => {
            st.zones = v
            void c.refresh()
          }}
        />
      )}
      {m.grid && (
        <>
          <Toggle
            label="Mriežka územia"
            checked={st.reference}
            hint={c.view && c.view.scale < 0.06 ? 'Pre zobrazenie priblížte mapu.' : ''}
            set={(v) => {
              st.reference = v
              void c.refresh()
            }}
          />
          <button class="minor" onClick={c.gridFit}>
            <Expand />
            Celá mriežka
          </button>
        </>
      )}
      {(!m.result || !ui.outdated) && (
        <button class="minor" onClick={() => c.setCut(true)}>
          <Clock />
          Vynechať časový úsek
        </button>
      )}
      <Fold title="Ovládanie mapy">
        <p class="sm">
          Ťahaním mapu posuniete. Kolieskom alebo dvoma prstami zmeníte priblíženie. Kliknutím na bod otvoríte jeho
          detail. Ďalšie kliknutie vyberie prekrývajúci sa bod. Šípky prechádzajú body a 0 vráti celý výrez.
        </p>
      </Fold>
    </div>
  )
}
export function MapPage() {
  const state = ui.map!
  const c = useMemo(() => new MapController(state), [state])
  const m = c.m
  const ref = useRef<HTMLCanvasElement>(null)
  useLayoutEffect(() => c.connect(ref.current!), [c])
  const side = () => {
    c.collapsed = !c.collapsed
    ui.refresh()
  }
  const returnToPdf = state.returnTo === 'pdf'
  return (
    <div class="map-page">
      <header class="topbar">
        <button class="back" onClick={ui.back}>
          <ArrowLeft />
          {returnToPdf ? 'Späť k PDF' : 'Späť'}
        </button>
        <span class="divider" />
        <b class="grow">
          {c.cut
            ? 'Výber časového úseku'
            : m.stage === 'raw'
              ? 'Mapa pôvodných meraní'
              : m.stage === 'both'
                ? 'Mapa výsledkov a meraní'
                : 'Mapa výsledkov'}
        </b>
        <UpdateButton />
        {m.result && !c.cut && !returnToPdf && (
          <button class="minor" onClick={() => ui.leaveMap('pdf')}>
            <FileText />
            Protokol PDF
          </button>
        )}
        <IconButton
          label="Zmeniť vzhľad"
          onClick={() => {
            ui.toggleDark()
            void c.refresh()
          }}
        >
          {ui.dark ? <Sun /> : <Moon />}
        </IconButton>
        <IconButton label={c.collapsed ? 'Zobraziť panel' : 'Skryť panel'} onClick={side}>
          {c.collapsed ? <PanelRightOpen /> : <PanelRightClose />}
        </IconButton>
      </header>
      <div class="map-layout">
        <div class="viewport">
          <canvas
            ref={ref}
            class={'map-canvas ' + (c.cut ? 'cut' : '')}
            aria-label="Interaktívna mapa meraní a zón"
            tabIndex={0}
            onPointerDown={c.down}
            onPointerMove={c.drag}
            onPointerUp={c.up}
            onPointerCancel={c.up}
            onWheel={c.wheel}
            onDblClick={(e) => {
              if (!c.cut) c.zoom(1.7, [e.offsetX, e.offsetY])
            }}
          />
          <div class="map-controls">
            <IconButton label="Priblížiť" onClick={() => c.zoom(1.6)}>
              <Plus />
            </IconButton>
            <IconButton label="Oddialiť" onClick={() => c.zoom(1 / 1.6)}>
              <Minus />
            </IconButton>
            <IconButton label="Zobraziť všetko" onClick={c.fit}>
              <LocateFixed />
            </IconButton>
            <IconButton label="Celé Slovensko" onClick={c.country}>
              <Globe />
            </IconButton>
            {c.collapsed && (
              <IconButton label="Vrstvy" onClick={side}>
                <Layers />
              </IconButton>
            )}
          </div>
          <div class="map-status">
            <Notice />
            {c.error && (
              <Note
                kind="error"
                dismiss={() => {
                  c.error = ''
                  ui.refresh()
                }}
              >
                {c.error}
              </Note>
            )}
            {c.busy && (
              <span class="loading" role="status">
                Načítavam mapu…
              </span>
            )}
            {!c.busy && c.base.incomplete && (
              <Note kind="warn">
                Časť mapy nie je dostupná offline.{' '}
                <button class="text-btn" onClick={c.refresh}>
                  Skúsiť znova
                </button>
              </Note>
            )}
          </div>
          <a class="credit" href="./atlas/ODbL.txt" target="_blank" rel="noopener">
            Freemap Slovakia · © OpenStreetMap contributors
          </a>
        </div>
        {!c.collapsed && (
          <aside class="map-panel">
            {!c.cut && (
              <div class="map-tabs">
                <Tabs
                  label="Nástroje mapy"
                  value={c.panel}
                  set={(v: typeof c.panel) => {
                    c.panel = v
                    ui.refresh()
                  }}
                  choices={{ layers: 'Vrstvy', detail: 'Detail', style: 'Vzhľad' }}
                />
              </div>
            )}
            <div class="map-scroll" key={c.cut ? 'time' : c.panel}>
              {c.cut ? (
                <Cut c={c} />
              ) : c.panel === 'layers' ? (
                <LayersPanel c={c} />
              ) : c.panel === 'style' ? (
                <Appearance c={c} />
              ) : (
                <Detail c={c} />
              )}
              {m.warning && <Note kind="warn">{m.warning}</Note>}
            </div>
          </aside>
        )}
      </div>
    </div>
  )
}
