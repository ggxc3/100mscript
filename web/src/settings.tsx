import { ArrowRight, Calculator, Columns3, FileSpreadsheet, House, Map, RefreshCw, Sun } from 'lucide-preact'
import { ui } from './state'
import { decimal } from './model'
import { Bar, Fold, Metrics, Note, Panel, Table, Tabs, Text, Title, Toggle } from './components'
import { GsmOptions, Shortcuts } from './inputs'
import { friendly, networkLabel, nice, number, technologies } from './types'
import type { Diagnostics, Example, Review } from './types'

function Examples({ items }: { items: Example[] }) {
  return (
    <Table head={['Súbor', 'Riadok', 'Frekvencia v Hz', 'MCC', 'MNC']}>
      {items.map((e, i) => (
        <tr key={i}>
          <td>{nice(e.file)}</td>
          <td>{e.row}</td>
          <td>{number(e.hz)}</td>
          <td>{e.mcc}</td>
          <td>{e.mnc}</td>
        </tr>
      ))}
    </Table>
  )
}
export function Warnings({ d }: { d?: Diagnostics }) {
  if (!d) return null
  const lines = [
    [d.invalid, 'Neplatné riadky'],
    [d.outside_grid, 'Mimo mriežky'],
    [d.outside_municipality, 'Mimo zvolenej obce'],
    [d.outside_radius, 'Mimo polomeru stanovišťa'],
    [d.missing_anchor, 'Bez potvrdenia LTE'],
    [d.empty_segments, 'Úseky bez meraní'],
  ] as const
  const range = d.longest_empty_range
  return (
    <>
      {d.warnings?.map((t, i) => (
        <Note key={i} kind="warn">
          {friendly(t)}
        </Note>
      ))}
      {lines.some(([n]) => n) && (
        <Panel title="Podrobnosti spracovania">
          {lines
            .filter(([n]) => n > 0)
            .map(([n, title]) => (
              <div key={title} class="row spread">
                <span>{title}</span>
                <b>{number(n)}</b>
              </div>
            ))}
          {range && (
            <p class="sm">
              Najdlhší súvislý úsek bez meraní · {range[0]} – {range[1]}
            </p>
          )}
          {Object.entries(d.invalid_by_reason || {}).map(([k, n]) => (
            <p class="sm" key={k}>
              {k} · {number(n)}
            </p>
          ))}
          {d.examples?.map((t, i) => (
            <p class="sm" key={i}>
              {friendly(t)}
            </p>
          ))}
        </Panel>
      )}
    </>
  )
}
function ReviewDetail({ r }: { r: Review }) {
  const j = ui.job
  return (
    <>
      {!!r.unassigned && (
        <Panel title="Merania bez priradenej siete">
          <Note kind="warn">
            {number(r.unassigned)} meraní sa nepodarilo priradiť. Skontrolujte MCC, MNC, frekvencie v Hz a zapnuté
            filtre.
          </Note>
          {!!r.examples.length && <Examples items={r.examples} />}
          {r.suggestions.map((s, i) => (
            <div class="stack" key={i}>
              <p>
                Filter <b>{nice(s.path)}</b> by priradil {number(s.recovered)} meraní sieti{' '}
                {networkLabel(...s.network)}.
              </p>
              {!!s.examples.length && <Examples items={s.examples} />}
              <button
                onClick={() => {
                  j.setRules(true, s.path)
                  ui.edit(true)
                  void ui.check()
                }}
              >
                Zapnúť filter a skontrolovať
              </button>
            </div>
          ))}
        </Panel>
      )}
      {r.issues.map((v, i) => (
        <Panel key={i} title={nice(v.file)} extra={<span class="badge">{number(v.count)}×</span>}>
          <Note kind="warn">
            <b>
              {v.column || 'Hodnota'} · {v.reason}
            </b>
            {'\n'}
            {v.expected}
          </Note>
          {v.examples.map((e, k) => (
            <p class="sm" key={k}>
              Riadok {number(e.row)} · {e.value || 'prázdna hodnota'}
            </p>
          ))}
        </Panel>
      ))}
      <Panel title="Priradenie sietí" extra={<span class="badge">Filtre · {r.filters}</span>}>
        {r.networks.length ? (
          <Table head={['Operátor', 'Priradenia']}>
            {r.networks.map(([a, b, n]) => (
              <tr key={a + '-' + b}>
                <td>{networkLabel(a, b)}</td>
                <td>{number(n)}</td>
              </tr>
            ))}
          </Table>
        ) : (
          <p>Žiadna priradená sieť.</p>
        )}
        {!!r.corrected && <p class="sm">Opravené kódy MNC · {number(r.corrected)}</p>}
        {!!r.excluded && <p class="sm">Vylúčené merania · {number(r.excluded)}</p>}
        {r.assignments > r.read && (
          <p class="sm">Jedno meranie môže byť pri zdieľaní siete priradené viacerým operátorom.</p>
        )}
      </Panel>
      <Warnings d={r.diagnostics} />
      <Fold title="Skontrolované podklady">
        {j.files.map((s, i) => (
          <div class="row" key={s.path}>
            <b class="grow">{s.file.name}</b>
            {i < r.sourceRows.length && <span>{number(r.sourceRows[i])} riadkov</span>}
          </div>
        ))}
      </Fold>
    </>
  )
}
export function CheckData() {
  const j = ui.job,
    r = j.checked!.data
  const current = j.reviewed
  return (
    <>
      <Title text={j.protocol ? 'Kontrola podkladov' : 'Kontrola dát'}>
        Skontrolujte počet načítaných riadkov a priradenie operátorov pred výpočtom.
      </Title>
      {!current ? (
        <Note kind="warn">Vstupy sa zmenili. Zobrazené údaje sú z predošlej kontroly.</Note>
      ) : r.blocked ? (
        <Note kind="error">{friendly(r.blocked)}</Note>
      ) : r.needsConfirmation ? (
        <Note kind="warn">
          Skontrolujte upozornenia a ich vplyv na výsledok. Môžete opraviť vstupy alebo pokračovať.
        </Note>
      ) : (
        <Note kind="ok">Podklady sú pripravené. Môžete prejsť na nastavenia.</Note>
      )}
      <Metrics
        items={[
          ['Načítané riadky', r.read],
          ['Priradenia', r.assignments],
          [j.points ? 'Stanovištia' : j.segmented ? 'Úseky' : 'Zóny', r.sites],
          ['Bez priradenia', r.unassigned],
        ]}
      />
      <div class="row wrap-row">
        <button class="minor" onClick={() => ui.go('files')}>
          Opraviť vstupy
        </button>
        <button class="minor" onClick={() => ui.go('columns')}>
          <Columns3 />
          Stĺpce
        </button>
        <button class="minor" onClick={() => ui.openMap(false)}>
          <Map />
          Ukázať na mape
        </button>
        <button class="minor" onClick={() => ui.check()}>
          <RefreshCw />
          Zopakovať kontrolu
        </button>
      </div>
      <Shortcuts />
      <ReviewDetail r={r} />
      <Bar>
        {!current ? (
          <button class="primary" onClick={() => ui.check()}>
            <RefreshCw />
            Zopakovať kontrolu
          </button>
        ) : r.blocked ? (
          <button class="primary" onClick={() => ui.go('files')}>
            Opraviť vstupy
          </button>
        ) : (
          <button class="primary" onClick={ui.accept}>
            {r.needsConfirmation ? 'Pokračovať s upozorneniami' : 'Prejsť na nastavenia'}
            <ArrowRight />
          </button>
        )}
      </Bar>
    </>
  )
}
function Geometry() {
  const j = ui.job,
    p = j.params
  if (j.area) return null
  if (j.points)
    return (
      <Panel title="Meranie v okolí stanovišťa">
        <Text
          label="Polomer stanovišťa"
          numeric
          unit="m"
          value={p.radius}
          set={(v) => {
            p.radius = v
            ui.edit()
          }}
          hint="Stred je priemer polôh v súbore. Započítajú sa aj body presne na hranici."
        />
      </Panel>
    )
  return (
    <Panel title="Ako rozdeliť merania?">
      <Tabs
        label="Rozdelenie meraní"
        value={p.geometry}
        set={(v) => {
          p.geometry = v
          ui.edit(true)
        }}
        choices={{ segments: 'Úseky po trase', center: 'Štvorce · stred', original: 'Štvorce · prvý bod' }}
      />
      <div class="cols">
        <Text
          label={j.segmented ? 'Dĺžka úseku' : 'Strana štvorca'}
          value={p.size}
          unit="m"
          numeric
          set={(v) => {
            p.size = v
            ui.edit(true)
          }}
        />
        <p class="sm">
          {j.segmented
            ? 'Vzdialenosť meriame pozdĺž trasy. Poloha vo výstupe označuje začiatok úseku.'
            : 'Vytvoríme mriežku S-JTSK. Poloha vo výstupe označuje ' +
              (p.geometry === 'center' ? 'stred štvorca.' : 'prvé meranie v štvorci.')}
        </p>
      </div>
      {j.mode === 'coverage' && j.segmented && (
        <>
          {j.main.length > 1 && (
            <Toggle
              label="Spojiť súbory do jednej jazdy"
              hint="Pokračovať v meraní vzdialenosti aj cez hranice súborov v zadanom poradí."
              checked={p.contiguous}
              set={(v) => {
                p.contiguous = v
                ui.edit(true)
              }}
            />
          )}
          {j.span.some((n) => n !== null) && (
            <Note>
              Výber trasy od {j.span[0] ?? 'začiatku'} do {j.span[1] ?? 'konca'} ·{' '}
              <button class="text-btn" onClick={() => ui.edit(true)}>
                Celá trasa
              </button>
            </Note>
          )}
        </>
      )}
    </Panel>
  )
}
function Delay() {
  const p = ui.job.params
  return (
    <Text
      label="Tolerancia času"
      value={p.tolerance}
      numeric
      unit="ms"
      set={(v) => {
        p.tolerance = v
        ui.edit()
      }}
      hint="Ako ďaleko pred alebo po meraní hľadáme potvrdenie cez LTE."
    />
  )
}
function Limits() {
  const j = ui.job,
    p = j.params,
    t = p.thresholds[j.tech],
    names = j.mapped(j.mapKey)
  const quality = j.tech !== 'gsm' && p.checkQuality
  let pair: number[] = []
  try {
    const out = decimal(t.power, 'Prah') + decimal(p.antenna, 'Anténa')
    pair = [out, out + decimal(p.building, 'Budova')]
  } catch {
    /* Validate the numbers before starting work. */
  }
  return (
    <Panel title={'Hlavné meranie · ' + technologies[j.tech]}>
      <div class="row wrap-row">
        <div class="grow">
          <h3>Stĺpce signálu</h3>
          <small>
            {names.rsrp || 'Chýba výkon'} · {quality ? names.sinr || 'Chýba SINR' : 'Bez kontroly SINR'}
          </small>
        </div>
        <button class="minor" onClick={() => ui.go('columns')}>
          <Columns3 />
          Vybrať stĺpce ručne
        </button>
      </div>
      <div class="cols">
        <Text
          label="Minimálna sila signálu"
          value={t.power}
          numeric
          unit="dBm"
          set={(v) => {
            t.power = v
            ui.edit()
          }}
          hint={j.tech === 'gsm' ? 'Výkon vybraného stĺpca GSM.' : 'Výkon prijatého signálu (RSRP).'}
        />
        {quality && (
          <Text
            label="Minimálna kvalita"
            value={t.quality}
            numeric
            unit="dB"
            set={(v) => {
              t.quality = v
              ui.edit()
            }}
            hint="Kvalita signálu oproti rušeniu a šumu (SINR)."
          />
        )}
        <Text
          label="Korekcia antény"
          value={p.antenna}
          numeric
          unit="dB"
          set={(v) => {
            p.antenna = v
            ui.edit()
          }}
          hint="Pripočíta sa aj so znamienkom vonku aj vnútri."
        />
        <Text
          label="Útlm budovy"
          value={p.building}
          numeric
          unit="dB"
          set={(v) => {
            p.building = v
            ui.edit()
          }}
          hint="Pripočíta sa k požiadavke na signál vnútri."
        />
      </div>
      {pair.length === 2 && pair.every(Number.isFinite) && (
        <div
          class="row wrap-row accent"
          style={{ background: 'var(--tint)', padding: '15px', borderRadius: 10, justifyContent: 'space-evenly' }}
        >
          <span class="row">
            <Sun />
            Vonku <b>{pair[0].toLocaleString('sk-SK')} dBm</b>
          </span>
          <span class="row">
            <House />
            Vnútri <b>{pair[1].toLocaleString('sk-SK')} dBm</b>
          </span>
        </div>
      )}
      {j.tech !== 'gsm' && (
        <Toggle
          label="Zohľadniť SINR"
          checked={p.checkQuality}
          set={(v) => {
            p.checkQuality = v
            ui.edit()
          }}
          hint="Pri vypnutí rozhoduje iba výkon. Pri zapnutí sa riadky bez platnej kvality vyradia."
        />
      )}
      <Fold title="Ako čítať záporné hodnoty a útlm?">
        <p>
          Signál −90 dBm je silnejší ako −110 dBm. Pri požiadavke −110 dBm, korekcii 0 dB a útlme budovy 20 dB
          treba na pokrytie vnútri aspoň −90 dBm.
        </p>
      </Fold>
    </Panel>
  )
}

function Additional() {
  const j = ui.job,
    p = j.params,
    lte = p.thresholds.lte
  return (
    <>
      {j.needsLte && (
        <Panel title="Podmienky pre doplnkové LTE">
          {j.area && (
            <div class="cols">
              <Text
                label="Prah LTE"
                value={lte.power}
                unit="dBm"
                numeric
                set={(v) => {
                  lte.power = v
                  ui.edit()
                }}
                hint="Minimálny výkon v LTE pred korekciami."
              />
              {p.lteQuality && (
                <Text
                  label="SINR LTE"
                  value={lte.quality}
                  unit="dB"
                  numeric
                  set={(v) => {
                    lte.quality = v
                    ui.edit()
                  }}
                />
              )}
            </div>
          )}
          {j.mode === 'coverage' && <Delay />}
          <Toggle
            label="Vyžadovať SINR v LTE"
            hint="Pri zapnutí vyradíme neúplné riadky LTE."
            checked={p.lteQuality}
            set={(v) => {
              p.lteQuality = v
              ui.edit()
            }}
          />
        </Panel>
      )}
      {j.needsGsm && (
        <Panel title="Doplnkové GSM v protokole">
          <Text
            label="Prah GSM"
            value={p.thresholds.gsm.power}
            unit="dBm"
            numeric
            set={(v) => {
              p.thresholds.gsm.power = v
              ui.edit()
            }}
            hint="Minimálny výkon pre GSM pred korekciami."
          />
          <GsmOptions />
        </Panel>
      )}
    </>
  )
}
function OtherLimits() {
  const j = ui.job,
    p = j.params
  if (j.frequencies)
    return (
      <Panel title="Odchýlka od stredu pásma">
        <div class="cols">
          {['LTE', '5G'].map((t, i) => (
            <Text
              key={t}
              numeric
              label={'BW pre ' + t}
              unit="MHz"
              value={p.bandwidth[i]}
              set={(v) => {
                p.bandwidth[i] = v
                ui.edit()
              }}
              hint="Odchýlka ± od stredu. Nula overí len stred."
            />
          ))}
        </div>
        <Note>
          V každej zóne sa pre operátora, frekvenciu a technológiu vyberie najsilnejšie RSRP. Ostatné PCI sa uložia
          do samostatného stĺpca.
        </Note>
      </Panel>
    )
  return (
    <Panel title="Prahy signálu">
      <div class="cols">
        <Text
          numeric
          label="RSRP"
          unit="dBm"
          value={p.power}
          set={(v) => {
            p.power = v
            ui.edit()
          }}
          hint="Minimálny výkon signálu."
        />
        <Text
          numeric
          label="SINR"
          unit="dB"
          value={p.quality}
          set={(v) => {
            p.quality = v
            ui.edit()
          }}
          hint="Minimálna kvalita signálu."
        />
      </div>
      <Toggle
        label="Doplniť prázdne zóny a úseky"
        hint="Vygeneruje chýbajúce merania operátorov s RSRP −174 dBm."
        checked={p.empty}
        set={(v) => {
          p.empty = v
          ui.edit()
        }}
      />
      {p.empty && (
        <Toggle
          label="Pridať vlastných operátorov"
          checked={p.custom}
          set={(v) => {
            p.custom = v
            ui.edit()
          }}
        />
      )}
      {p.empty && p.custom && (
        <Text
          label="Vlastní operátori"
          value={p.operators}
          set={(v) => {
            p.operators = v
            ui.edit()
          }}
          placeholder="231:1 231:2 231:3 231:6"
          hint="Zadajte MCC:MNC alebo MCC:MNC:PCI. Viac operátorov oddeľte medzerou."
        />
      )}
      {p.mobile && <Delay />}
    </Panel>
  )
}
export function Settings() {
  const j = ui.job,
    p = j.params
  const label = j.frequencies
    ? 'Ktoré pásma skontrolovať?'
    : j.zones
      ? 'Ako vyhodnotiť pôvodné zóny?'
      : j.points
        ? 'Kedy je stanovište pokryté?'
        : 'Kedy je zóna pokrytá?'
  const repeat = !j.reviewed || !j.checked?.accepted
  const submit = repeat
    ? j.protocol
      ? 'Skontrolovať a pripraviť'
      : 'Skontrolovať a vypočítať'
    : j.protocol
      ? 'Pripraviť protokol'
      : 'Vypočítať výsledky'
  return (
    <>
      <Title text={label}>
        {j.frequencies
          ? j.enabled.length
            ? 'Okrem stredu frekvencie skontrolujeme aj oba okraje podľa nastavenej odchýlky.'
            : 'Pásma skontrolujeme iba s vlastnými filtrami TXT. Bez nich sa odchýlka neuplatní.'
          : j.zones
            ? 'Nastavte spôsob rozdelenia meraní a prahy pre pôvodný výpočet.'
            : 'Upravte minimá podľa metodiky. Rovnosť s prahom stačí.'}
      </Title>
      <Geometry />
      {j.frequencies && !j.enabled.length && (
        <button class="minor" onClick={() => ui.go('rules')}>
          Pridať filtre sietí
        </button>
      )}
      {j.coverage ? (
        <>
          <Limits />
          <Additional />
        </>
      ) : (
        <OtherLimits />
      )}
      <Fold title="Ďalšie nastavenia">
        <Shortcuts />
        {j.coverage && (
          <>
            {j.points && (
              <Toggle
                label="Uprednostniť vyhovujúcu bunku"
                checked={p.preferPassing}
                set={(v) => {
                  p.preferPassing = v
                  ui.edit()
                }}
                hint="Štandardne sa vyberie najsilnejší priemer. Pri zapnutí má prednosť bunka, ktorá splnila prahy."
              />
            )}
            {(j.tech === 'lte' || j.needsLte) && (
              <Text
                label="Stĺpec príznaku NR v LTE · voliteľné"
                placeholder="5G NR alebo NR"
                value={p.nrColumn}
                set={(v) => {
                  p.nrColumn = v
                  ui.edit()
                }}
              />
            )}
            <Text
              numeric
              label="Najvyššia rýchlosť"
              value={p.speed}
              unit="km/h"
              placeholder="Predvolené"
              set={(v) => {
                p.speed = v
                ui.edit()
              }}
              hint={
                j.mode === 'coverage'
                  ? 'Prázdne pole ponechá merania bez obmedzenia rýchlosti.'
                  : 'Prázdne pole znamená pre LTE a GSM limit 150 km/h, pre 5G bez obmedzenia.'
              }
            />
          </>
        )}
      </Fold>
      {repeat && <Note>Pred výpočtom zopakujeme kontrolu dát. Pri upozorneniach sa zastavíme.</Note>}
      {!!ui.last && !ui.last.saved && (
        <Note kind="warn">Nový výpočet nahradí neuložený výsledok tejto úlohy.</Note>
      )}
      <Bar>
        <button class="primary" onClick={() => ui.calculate()}>
          {j.protocol ? <FileSpreadsheet /> : <Calculator />}
          {submit}
        </button>
      </Bar>
    </>
  )
}
