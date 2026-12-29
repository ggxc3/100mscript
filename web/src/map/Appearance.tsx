import { useState } from 'preact/hooks'
import { RotateCcw } from 'lucide-preact'
import { ui } from '../state'
import { Fold, IconButton, Select, Tabs, Toggle } from '../components'
import { initialStyle, colors } from './data'
import type { Shape, SymbolStyle } from './data'
import { labels } from './draw'
import type { MapController } from './controller'

function Range({
  label,
  value,
  set,
  min = 0,
  max,
  unit = 'px',
}: {
  label: string
  value: number
  set: (n: number) => void
  min?: number
  max: number
  unit?: string
}) {
  return (
    <label class="field">
      <span class="row spread">
        {label} <b>{value < 0 || (value === 0 && min === 0 && label === 'Šírka') ? 'Auto' : value + ' ' + unit}</b>
      </span>
      <input type="range" min={min} max={max} value={value} onInput={(e) => set(+e.currentTarget.value)} />
    </label>
  )
}
export function Appearance({ c }: { c: MapController }) {
  const m = c.m,
    st = m.style
  const [layer, choose] = useState(m.stage === 'raw' ? 'raw' : 'results')
  const s = layer === 'raw' ? st.raw : st.results
  const palette = colors(ui.dark, st)
  const allowDirection = layer === 'raw' || !m.origin.points
  const rotate = s.orientation !== 'fixed' && allowDirection
  function symbol<K extends keyof SymbolStyle>(key: K, value: SymbolStyle[K]) {
    s[key] = value
    c.update()
  }
  return (
    <div class="stack">
      <h2>Vzhľad mapy</h2>
      <p class="sm">Zmeny sa prejavia aj v PDF. Výpočet a rozmery zón ostávajú rovnaké.</p>
      {m.result && (
        <Tabs label="Značky" value={layer} choices={{ results: 'Výsledky', raw: 'Merania' }} set={choose} />
      )}
      <Select
        label={layer === 'raw' ? 'Značky meraní' : 'Značky výsledkov'}
        value={s.shape}
        set={(v: Shape) => symbol('shape', v)}
        choices={{
          auto: 'Automaticky',
          circle: 'Kruh',
          ellipse: 'Elipsa',
          square: 'Štvorec',
          diamond: 'Kosoštvorec',
          triangle: 'Trojuholník',
        }}
      />
      <Range label="Šírka" value={s.width} max={48} set={(v) => symbol('width', v)} />
      {s.shape === 'ellipse' && (
        <Range label="Výška" value={s.height} min={2} max={48} set={(v) => symbol('height', v)} />
      )}
      <Range label="Lem bodu" value={s.border} max={5} set={(v) => symbol('border', v)} />
      {allowDirection && (
        <>
          <h3>Natočenie podľa trasy GPS</h3>
          <Tabs
            label="Natočenie"
            value={s.orientation}
            choices={{ fixed: 'Pevné', along: 'V smere', across: 'Kolmo 90°' }}
            set={(v: SymbolStyle['orientation']) => symbol('orientation', v)}
          />
          {rotate && (
            <p class="sm">
              {s.shape === 'circle'
                ? 'Pri kruhu smer nevidno. Skúste elipsu alebo trojuholník.'
                : s.shape === 'ellipse' && s.width === s.height
                  ? 'Pre viditeľný smer nastavte rozdielnu šírku a výšku.'
                  : 'Bez smeru z GPS zostane značka neotočená.'}
            </p>
          )}
        </>
      )}
      <Fold title="Farby značiek a vrstiev" open>
        {labels.map((title, i) => {
          if ((i < 5 && layer === 'raw') || (i >= 5 && i <= 10 && layer === 'results')) return null
          return (
            <div class="row" key={i}>
              <label class="row grow colour">
                <input
                  type="color"
                  value={palette[i]}
                  onInput={(e) => {
                    st.custom[i] = e.currentTarget.value
                    c.update()
                  }}
                />
                {title}
              </label>
              {st.custom[i] && (
                <IconButton
                  label="Obnoviť pôvodnú farbu"
                  onClick={() => {
                    delete st.custom[i]
                    c.update()
                  }}
                >
                  <RotateCcw />
                </IconButton>
              )}
            </div>
          )
        })}
      </Fold>
      {m.hasPoints && (
        <>
          {!m.origin.segmented && (
            <Fold title="Obrysy a výplň zón" open>
              <Range
                label="Hranica zóny"
                value={st.line}
                max={6}
                set={(v) => {
                  st.line = v
                  c.update()
                }}
              />
              <Range
                label="Krytie výplne"
                value={st.opacity}
                min={-1}
                max={100}
                unit="%"
                set={(v) => {
                  st.opacity = v
                  c.update()
                }}
              />
            </Fold>
          )}
          <Toggle
            label="Symboly stavu"
            checked={st.marks}
            set={(v) => {
              st.marks = v
              c.update()
            }}
          />
        </>
      )}
      <Toggle
        label="Zvýrazniť vybraný bod"
        checked={st.highlight}
        set={(v) => {
          st.highlight = v
          c.update()
        }}
      />
      <button
        class="minor"
        onClick={() => {
          m.style = initialStyle()
          void c.refresh()
        }}
      >
        <RotateCcw />
        Obnoviť pôvodný vzhľad
      </button>
    </div>
  )
}
