import { useState } from 'preact/hooks'
import { Bookmark, Check, Download, FileText, Map, Plus } from 'lucide-preact'
import { ui } from './state'
import { Bar, Fold, IconButton, Metrics, Note, Panel, Table, Tabs, Title } from './components'
import { Warnings } from './settings'
import { networkLabel, number, pct, tasks } from './types'
import type { Stats, Totals } from './types'

export function Indoor() {
  const r = ui.result
  return (
    <Tabs
      label="Prostredie"
      choices={{ out: 'Vonku', in: 'Vnútri' }}
      value={r.indoor ? 'in' : 'out'}
      set={(v) => {
        r.indoor = v === 'in'
        ui.refresh()
      }}
    />
  )
}
const coverage = (t: Totals, indoor: boolean) =>
  indoor
    ? ([t.inside, t.inside_percent, t.residents_inside, t.residents_inside_percent] as const)
    : ([t.outside, t.outside_percent, t.residents_outside, t.residents_outside_percent] as const)
function CoverageRow({ row }: { row: Stats | Totals }) {
  const r = ui.result,
    { indoor, map: m } = r
  const [yes, share, residents, part] = coverage(row, indoor)
  const name = 'mcc' in row ? networkLabel(row.mcc, row.mnc) : 'Aspoň jedna sieť'
  const layer = m.layers.find(
    (l) =>
      l.technology === row.technology &&
      ('mcc' in row ? l.mcc === String(row.mcc) && l.mnc === String(row.mnc) : l.combined),
  )
  const selected = layer?.id === m.index
  const select = () => {
    if (!layer) return
    m.choose(layer.id)
    r.suggest(layer.combined)
    ui.refresh()
  }
  return (
    <tr data-click={!!layer || undefined} class={selected ? 'active' : ''} onClick={select}>
      <td>
        <button
          class="text-btn"
          aria-pressed={selected}
          disabled={!layer}
          onClick={(e) => {
            e.stopPropagation()
            select()
          }}
        >
          {selected && <Check />}
          {name}
        </button>
      </td>
      <td>
        <b>{pct(share)}</b>
      </td>
      <td>
        {number(yes)} / {number(row.zones)}
      </td>
      <td>{number(row.zones - row.missing - yes)}</td>
      <td>{number(row.missing)}</td>
      {r.source.area && (
        <td>
          {pct(part)}
          <small>
            {number(residents)} / {number(row.residents)}
          </small>
        </td>
      )}
      <td>
        <IconButton
          label={'Pozrieť na mape · ' + name + ' · ' + row.technology}
          disabled={!layer}
          onClick={() => ui.openMap(true, layer?.id)}
        >
          <Map />
        </IconButton>
      </td>
    </tr>
  )
}
function Coverage() {
  const r = ui.result,
    s = r.value.summary
  const unit = r.source.points ? 'stanovíšť' : r.source.segmented ? 'úsekov' : 'zón'
  return (
    <>
      <div class="row spread wrap-row">
        <h2>Pokrytie {unit}</h2>
        <Indoor />
      </div>
      {s.overall_coverage?.map((t) => {
        const stats = s.coverage_stats?.filter((row) => t.technology === row.technology)
        const towns = s.municipal_coverage?.filter((x) => x.technology === t.technology) || []
        return (
          <Panel
            key={t.technology}
            title={t.technology}
            extra={
              <span class="badge">
                {number(t.zones)} {unit}
              </span>
            }
          >
            <Table
              head={[
                'Sieť',
                'Pokrytie',
                'Vyhovuje',
                'Nevyhoveli',
                'Bez meraní',
                ...(r.source.area ? ['Obyvatelia'] : []),
                'Mapa',
              ]}
            >
              {stats?.map((row) => (
                <CoverageRow key={row.mcc + '/' + row.mnc} row={row} />
              ))}
              <CoverageRow row={t} />
            </Table>
            <p class="sm">
              Pri možnosti Aspoň jedna sieť stačí, aby vyhovela jedna sieť. Prekrytie sietí sa počíta iba raz.
              {r.source.area ? ' Nenavštívené zóny nie sú zahrnuté.' : ''}
            </p>
            {r.source.area && !t.residents && (
              <Note kind="warn">Počet obyvateľov je nulový. Podiel pokrytých obyvateľov sa nedá určiť.</Note>
            )}
            {!!towns.length && (
              <Fold title="Pokrytie podľa kódu obce">
                <Table head={['Kód obce', 'Pokryté zóny', 'Podiel', 'Pokrytí obyvatelia', 'Podiel']}>
                  {towns.map((town) => {
                    const [yes, share, people, part] = coverage(town, r.indoor)
                    return (
                      <tr key={town.code}>
                        <td>{town.code || 'Bez kódu'}</td>
                        <td>
                          {number(yes)} / {number(town.zones)}
                        </td>
                        <td>{pct(share)}</td>
                        <td>
                          {number(people)} / {number(town.residents)}
                        </td>
                        <td>{pct(part)}</td>
                      </tr>
                    )
                  })}
                </Table>
              </Fold>
            )}
          </Panel>
        )
      })}
      {!!s.coverage_stats?.some((v) => v.missing) && (
        <Note>Miesta bez priradených meraní sa počítajú ako nepokryté. Silu signálu na nich nepoznáme.</Note>
      )}
    </>
  )
}
function OtherResults() {
  const r = ui.result,
    s = r.value.summary
  return (
    <>
      <Metrics
        items={[
          ['Riadky výstupu', s.exported_rows],
          ['Zóny', s.exported_zones],
          ['Operátori', s.unique_operators],
          ['Doplnené riadky', s.generated_rows],
        ]}
      />
      {!!s.frequency_stats?.length && (
        <Panel title="Frekvencie LTE + 5G">
          <Table head={['Technológia', 'Riadky', 'Zhoda stredu', 'Aj okraje pásma']}>
            {s.frequency_stats.map((f) => (
              <tr key={f.technology}>
                <td>{f.technology.toUpperCase()}</td>
                <td>{number(f.rows)}</td>
                <td>{r.source.enabled.length ? number(f.matching) : '–'}</td>
                <td>{r.source.enabled.length ? number(f.matching_bw) : '–'}</td>
              </tr>
            ))}
          </Table>
          {!r.source.enabled.length && (
            <Note>
              Bez filtrov sa zhoda neposudzuje. V CSV znamená „yes“ v stĺpcoch Operator_sedi a Operator_sedi_BW,
              že riadok prešiel bez kontroly pásma.
            </Note>
          )}
        </Panel>
      )}
      {!!s.operator_stats?.length && (
        <Panel title="Podľa operátora">
          <Table head={['Operátor', 'Vyhovuje', 'Nevyhovuje', 'Podiel', 'Mapa']}>
            {s.operator_stats.map((op) => {
              const layer = r.map.layers.find((l) => l.mcc === op.mcc && l.mnc === op.mnc)
              const total = op.good + op.bad
              return (
                <tr key={op.mcc + '-' + op.mnc}>
                  <td>{networkLabel(op.mcc, op.mnc)}</td>
                  <td>{number(op.good)}</td>
                  <td>{number(op.bad)}</td>
                  <td>{pct(total ? (100 * op.good) / total : null)}</td>
                  <td>
                    <IconButton
                      label="Ukázať na mape"
                      disabled={!layer}
                      onClick={() => ui.openMap(true, layer?.id)}
                    >
                      <Map />
                    </IconButton>
                  </td>
                </tr>
              )
            })}
          </Table>
        </Panel>
      )}
      {s.coverage_percent != null && (
        <Metrics
          items={[
            ['Pokrytie mriežky', pct(s.coverage_percent)],
            ['Počet zón', number(s.theoretical_total_zones)],
            ['Rozsah X', number(s.range_x_m) + ' m'],
            ['Rozsah Y', number(s.range_y_m) + ' m'],
          ]}
        />
      )}
    </>
  )
}
function Protocol() {
  const r = ui.result,
    j = r.source,
    rows = r.value.rows,
    db = j.params.db
  const [limit, setLimit] = useState(40)
  const miss = (yes: number, total: number) =>
    number(total - yes) + ' / ' + number(total) + ' · ' + pct(total ? (100 * (total - yes)) / total : null)
  const hasNr = rows.some((x) => 'Station' in x && x.Station.nr != null)
  const heading = j.area
    ? [
        'Riadok',
        'Technológia',
        'Sieť',
        ...(db
          ? ['Nepokryté zóny', 'Nepokrytí obyvatelia']
          : ['Zóny vonku', 'Zóny vnútri', 'Obyv. vonku', 'Obyv. vnútri']),
      ]
    : ['Riadok', 'Miesto', 'Sieť', 'RSRP (dBm)', 'SINR (dB)', 'MHz', ...(hasNr ? ['NR'] : [])]
  return (
    <Panel
      title="Náhľad protokolu"
      sub={(j.place ? j.place + ' · ' : '') + 'Šablóna ' + j.template?.file.name}
      extra={<span class="badge">1 súbor XLSX</span>}
    >
      {j.area && (
        <b>{db ? 'DB · Nepokryté zóny a obyvatelia vnútri budov' : 'Podiel pokrytých zón a obyvateľov'}</b>
      )}
      <Table head={heading}>
        {rows.slice(0, limit).map((value, i) => {
          if ('Area' in value) {
            const { row, stats: s } = value.Area
            return (
              <tr key={i}>
                <td>{row}</td>
                <td>{s.technology}</td>
                <td>{networkLabel(s.mcc, s.mnc)}</td>
                {db ? (
                  <>
                    <td>{miss(s.inside, s.zones)}</td>
                    <td>{miss(s.residents_inside, s.residents)}</td>
                  </>
                ) : (
                  <>
                    <td>{pct(s.outside_percent)}</td>
                    <td>{pct(s.inside_percent)}</td>
                    <td>{pct(s.residents_outside_percent)}</td>
                    <td>{pct(s.residents_inside_percent)}</td>
                  </>
                )}
              </tr>
            )
          }
          const s = value.Station
          return (
            <tr key={i}>
              <td>{s.row}</td>
              <td>{s.station}</td>
              <td>{networkLabel(...s.network)}</td>
              <td>{number(s.power, 2)}</td>
              <td>{number(s.quality, 2)}</td>
              <td>{number(s.mhz, 2)}</td>
              {hasNr && <td>{s.nr == null ? '–' : s.nr ? 'yes' : 'no'}</td>}
            </tr>
          )
        })}
      </Table>
      {rows.length > limit && (
        <button class="minor" onClick={() => setLimit(limit + 80)}>
          Zobraziť viac · {limit} z {rows.length}
        </button>
      )}
      {rows.some((v) => 'Station' in v && !v.Station.measured) && (
        <Note>Pri chýbajúcom meraní sa zapisujú náhradné hodnoty a frekvencia 0 MHz.</Note>
      )}
      {rows.some((v) => 'Area' in v && !v.Area.stats.residents) && (
        <Note>Pomlčka označuje zóny bez obyvateľov. Podiel sa nedá určiť, v Exceli sa zapíše 0.</Note>
      )}
    </Panel>
  )
}
export function Results() {
  const r = ui.result,
    s = r.value.summary,
    j = r.source
  const map = r.map
  return (
    <>
      <Title text={j.protocol ? tasks[j.task] : 'Výsledky merania'}>
        {j.main[0]?.file.name}
        {j.main.length > 1 ? ' a ďalšie · spolu ' + j.main.length : ''}
        {r.value.signals?.length ? ' · ' + r.value.signals.filter(Boolean).join(' a ') : ''}
      </Title>
      {ui.outdated && (
        <Note kind="warn">
          Zobrazujete predošlý výpočet. Zmenené podklady alebo nastavenia sa prejavia po novom výpočte.
        </Note>
      )}
      <div class="row wrap-row">
        <button onClick={() => ui.openMap(true)} disabled={!map.hasPoints}>
          <Map />
          Pozrieť na mape
        </button>
        <button onClick={() => ui.go('pdf')}>
          <FileText />
          Protokol PDF
        </button>
        <div class="grow" />
        <button class="text-btn" onClick={() => ui.savePreset()}>
          <Bookmark />
          Zapamätať parametre
        </button>
      </div>
      {j.protocol && <Protocol />}
      {j.coverage ? <Coverage /> : <OtherResults />}
      <Warnings d={s.diagnostics} />
      <Fold title="Podrobnosti výpočtu">
        <Metrics
          items={[
            ['Opravené MNC', s.corrected_mnc],
            ['Vyradené merania', s.excluded_measurements],
            ['Vyradené zóny', s.excluded_zones],
          ]}
        />
        {j.files.map((f) => (
          <p class="sm" key={f.path}>
            {f.file.name}
          </p>
        ))}
        <p class="sm">
          Filtre · {j.enabled.length} &nbsp; Časové úseky · {j.paused ? 0 : j.cuts.length}
        </p>
        {j.checked && (
          <div class="row wrap-row">
            <button class="minor" onClick={() => ui.go('check')}>
              Ku kontrole
            </button>
            <button class="minor" onClick={() => ui.go('files')}>
              Späť k podkladom
            </button>
          </div>
        )}
      </Fold>
      <Bar back="Nastavenia" onBack={() => ui.go('settings')}>
        <button class="text-btn" onClick={() => ui.go('reset')}>
          <Plus />
          Nové meranie
        </button>
        <button class="primary" onClick={() => ui.go('export')}>
          <Download />
          {r.saved ? 'Uložiť znova' : j.protocol ? 'Uložiť protokol' : 'Uložiť výsledky'}
        </button>
      </Bar>
    </>
  )
}
