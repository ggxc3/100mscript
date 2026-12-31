import type { ComponentChildren } from 'preact'
import { useLayoutEffect, useRef, useState } from 'preact/hooks'
import {
  ArrowDown,
  ArrowRight,
  ArrowUp,
  ArrowUpDown,
  Check,
  ChevronRight,
  Clock,
  Columns3,
  Files as FilesIcon,
  FolderOpen,
  ListFilter,
  Map,
  Pencil,
  Plus,
  RefreshCw,
  RotateCcw,
  Trash2,
  Upload,
  X,
} from 'lucide-preact'
import { ui } from './state'
import { reader } from './compute'
import { Bar, Fold, IconButton, Note, Notice, Panel, Select, Tabs, Text, Title, Toggle } from './components'
import { edit } from './panel'
import { encoding, family, friendly, number, tasks, technologies, token } from './types'
import type { Filter, Names, Role, Source, Tech, WindowTime } from './types'

const accept: Record<Role, string> = {
  main: '.csv,.sqc',
  grid: '.csv',
  lte: '.csv,.sqc',
  gsm: '.csv',
  template: '.xlsx',
  filter: '.txt',
}
const single = (role: Role) => role === 'template' || role === 'grid'
export function pickFiles(role: Role, index?: number) {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = accept[role]
  input.multiple = index === undefined && !single(role)
  input.onchange = () => {
    void ui.add(role, Array.from(input.files || []), index)
  }
  input.click()
}
const cols = (values: string[], empty = 'Zvoľte stĺpec'): [string, string][] => [
  ['', empty],
  ...values.map((col): [string, string] => [col, col]),
]
function Frequency({ s }: { s: Source }) {
  const values = s.scans[0]?.schema.columns || []
  function change(key: 'tech' | 'hz' | 'plmn', value: string) {
    s[key] = value
    if (key === 'tech' && !s.sqc) {
      const hz = values[edit<number>('frequency', { keys: values.map(token), tech: value })]
      if (hz) s.hz = hz
    }
    ui.edit(true)
  }
  if (s.sqc && s.scans.length < 2) return <small>Frekvencia v Hz sa načíta zo SQC.</small>
  return (
    <div class={s.sqc ? 'row' : 'cols3'}>
      <Select
        label="Technológia"
        value={s.tech}
        set={(v) => change('tech', v)}
        choices={s.sqc ? { both: 'LTE + 5G', lte: 'LTE', '5g': '5G' } : { '': 'Vyberte', lte: 'LTE', '5g': '5G' }}
      />
      {!s.sqc && (
        <>
          <Select label="Frekvencia v Hz" choices={cols(values)} value={s.hz} set={(v) => change('hz', v)} />
          <Select
            label="PLMN"
            choices={cols(values, 'Použiť MCC a MNC')}
            value={s.plmn}
            set={(v) => change('plmn', v)}
          />
        </>
      )}
    </div>
  )
}
function description(role: Role): [string, string] {
  const j = ui.job,
    p = j.params
  if (role === 'template') {
    if (j.points)
      return [
        'Šablóna protokolu',
        j.tech === '5g_nsa'
          ? 'XLSX s MCC a MNC nad hlavičkou Dátum. Štyri stĺpce na sieť vrátane NR.'
          : 'XLSX s MCC a MNC nad hlavičkou Dátum. Tri stĺpce na sieť.',
      ]
    return [
      'Šablóna protokolu',
      p.db
        ? 'Vzor obce DB s tabuľkami GSM, LTE a 5G NR pre nepokrytie vnútri.'
        : 'Vzor obce s tabuľkami GSM, LTE a 5G NR. Vytvoríme vyplnenú kópiu.',
    ]
  }
  if (role === 'grid')
    return ['Mriežka územia', 'CSV so zónami 100 × 100 m a stĺpcami ID, POCET_OBYV, X_UTM a Y_UTM v UTM 34N.']
  if (role === 'lte')
    return [
      'Doplnkové meranie LTE',
      j.embedded
        ? 'LTE sa načíta z každého hlavného SQC. Ďalší súbor netreba.'
        : j.points
          ? 'Ku každému 5G súboru jedno LTE s príznakom NR v rovnakom poradí.'
          : j.tech === '5g_sa' && !j.zones
            ? 'Záznam z rovnakého územia pre samostatnú tabuľku LTE.'
            : j.segmented
              ? 'Pridajte LTE s príznakom NR na porovnanie podľa času a siete.'
              : 'LTE s príznakom NR potvrdzuje 5G v tej istej zóne a sieti.',
    ]
  if (role === 'gsm')
    return [
      'Meranie GSM',
      p.bothGsm
        ? 'CSV z rovnakého územia so stĺpcami TotalPower a SCHPower.'
        : 'CSV z rovnakého územia so stĺpcom ' + (p.gsmSch ? 'SCHPower.' : 'TotalPower alebo SCHPower.'),
    ]
  if (j.protocol)
    return [
      j.tech === 'lte' ? 'Meranie LTE' : 'Meranie 5G',
      j.points
        ? 'Jeden súbor na miesto. Poloha, PCI, ' +
          (j.tech === 'lte' ? 'Frequency' : 'SSRef') +
          ' v Hz, RSRP a SINR.'
        : j.tech === 'lte'
          ? 'Poloha, Frequency, RSRP a SINR. Pre časť 5G je potrebný aj príznak NR.'
          : 'Poloha, SSRef a dvojica RSRP a SINR z rovnakého signálu.',
    ]
  if (j.frequencies)
    return [
      'Meranie z prístroja',
      'Zo SQC sa načítajú aj obe technológie. Pri CSV vyberte Frequency pre LTE alebo SSRef pre 5G.',
    ]
  if (j.zones) return ['Meranie z prístroja', 'Poloha, sieť, bunka, frekvencia alebo kanál a výkon signálu.']
  return [
    'Meranie z prístroja',
    (j.area
      ? 'Vložte pôvodné merania z ROMES.'
      : j.points
        ? 'Na každé miesto vložte jeden súbor CSV alebo SQC.'
        : 'Pridajte CSV alebo SQC v poradí jazdy.') + (j.needsLte ? ' Zo SQC sa môžu načítať oba skenery.' : ''),
  ]
}
function SourceFile({ s, role, index, list }: { s: Source; role: Role; index: number; list: Source[] }) {
  const j = ui.job,
    [show, toggle] = useState(false)
  const schema = s.scans[0]?.schema,
    primary = role === 'main'
  const scan = s.sqc
    ? s.scans.map((v) => (v.schema.technology === '5g' ? '5G NR' : 'LTE')).join(' + ')
    : schema?.technology?.toUpperCase()
  const info = [
    scan,
    schema && !s.sqc ? schema.encoding.toUpperCase() : null,
    schema?.sample_date,
    schema ? schema.columns.length + ' stĺpcov' : null,
    s.file.size < 1000000 ? number(s.file.size / 1000, 1) + ' kB' : number(s.file.size / 1000000, 1) + ' MB',
  ]
    .filter(Boolean)
    .join(' · ')
  function move(delta: number) {
    const target = index + delta
    ;[list[target], list[index]] = [s, list[target]]
    if (primary) j.infer()
    ui.invalidatePreview()
    ui.edit()
  }
  const measurement = !single(role)
  const problem =
    s.error ||
    (primary && j.coverage && s.sqc && !j.primary(s)
      ? 'V SQC chýba skener pre ' + technologies[j.tech] + '. Zmeňte technológiu alebo meranie.'
      : '')
  return (
    <div class={'file stack ' + (problem ? 'invalid' : '')}>
      <div class="row">
        <span class="type">{s.file.name.split('.').pop()?.toUpperCase().slice(0, 4)}</span>
        <div class="grow">
          <b class="name">
            {list.length > 1 && index + 1 + '. '}
            {s.file.name}
          </b>
          <span class="sm">{info}</span>
        </div>
        <div class="row tight">
          {list.length > 1 && (
            <>
              <IconButton label="Presunúť vyššie" disabled={!index} onClick={() => move(-1)}>
                <ArrowUp />
              </IconButton>
              <IconButton label="Presunúť nižšie" disabled={index === list.length - 1} onClick={() => move(1)}>
                <ArrowDown />
              </IconButton>
            </>
          )}
          {measurement && (
            <IconButton label={'Upraviť kódovanie · ' + s.file.name} onClick={() => toggle(!show)}>
              <Pencil />
            </IconButton>
          )}
          <IconButton label={'Vymeniť · ' + s.file.name} onClick={() => pickFiles(role, index)}>
            <RefreshCw />
          </IconButton>
          <IconButton label={'Odobrať · ' + s.file.name} onClick={() => ui.remove(role, s)}>
            <X />
          </IconButton>
        </div>
      </div>
      {problem && <Note kind="error">{problem}</Note>}
      {measurement && (show || s.error) && (
        <>
          {!s.sqc && (
            <Select
              label="Kódovanie"
              value={s.encoding}
              choices={encoding}
              set={(v) => {
                s.encoding = v
                void ui.reload(s, role)
              }}
            />
          )}
          {s.scans.map((v, i) => (
            <div key={i}>
              <b>
                {v.schema.technology.toUpperCase()} · riadok {v.schema.header_line + 1}
              </b>
              <p class="sm wrap">{v.schema.columns.join(' · ')}</p>
            </div>
          ))}
          {primary && (
            <button class="minor" onClick={() => ui.go('columns')}>
              <Columns3 />
              Mapovanie stĺpcov
            </button>
          )}
        </>
      )}
      {primary && j.frequencies && !s.error && <Frequency s={s} />}
    </div>
  )
}
function DropPanel({ role, title, children }: { role: Role; title: string; children: ComponentChildren }) {
  const [drag, dragging] = useState(false)
  const failed = ui.failedInput === role
  const panel = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (failed) {
      panel.current?.focus({ preventScroll: true })
      panel.current?.scrollIntoView({ block: 'start' })
    }
  }, [failed, ui.error])
  return (
    <section
      ref={panel}
      data-input={role}
      aria-label={title}
      aria-invalid={failed || undefined}
      tabIndex={failed ? -1 : undefined}
      class={'panel drop ' + (drag ? 'drag' : '')}
      onDragOver={(e) => {
        e.preventDefault()
        dragging(true)
      }}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) dragging(false)
      }}
      onDrop={(e) => {
        e.preventDefault()
        dragging(false)
        const files = Array.from(e.dataTransfer?.files || [])
        if (single(role) && files.length > 1) return ui.fail('Do poľa ' + title + ' vložte iba jeden súbor.')
        void ui.add(role, files)
      }}
    >
      {failed && <Notice />}
      {children}
    </section>
  )
}
function InputPanel({ role }: { role: Exclude<Role, 'filter'> }) {
  const j = ui.job,
    [title, desc] = description(role)
  const list = role === 'template' || role === 'grid' ? (j[role] ? [j[role]!] : []) : j[role]
  const embedded = role === 'lte' && j.embedded
  const optional = role === 'lte' && !j.protocol && !j.zones && j.main.every((s) => !s.sqc)
  const label =
    role === 'grid'
      ? 'Vybrať mriežku CSV'
      : role === 'template'
        ? 'Vybrať šablónu XLSX'
        : role === 'gsm'
          ? 'Vybrať merania GSM'
          : role === 'lte'
            ? 'Vybrať merania LTE'
            : 'Vybrať CSV alebo SQC'
  const first = j.main[0]?.scans[0]?.schema
  const grid = first?.columns.some((c) => token(c) === 'pocetobyv')
  return (
    <DropPanel role={role} title={title}>
      <div class="row">
        <div class="grow">
          <h2>{title}</h2>
          <p class="sm">{desc}</p>
        </div>
        {list.length || embedded ? (
          <div class="row tight">
            {embedded && (
              <span class="badge">
                <Check /> LTE zo SQC
              </span>
            )}
            {!single(role) && (
              <button class="minor" onClick={() => pickFiles(role)}>
                <Plus />
                {embedded ? 'Vybrať iné LTE' : 'Pridať'}
              </button>
            )}
          </div>
        ) : (
          <span class="badge">{optional ? 'Voliteľné' : 'Povinné'}</span>
        )}
      </div>
      {list.map((s, i) => (
        <SourceFile key={s.path} s={s} index={i} role={role} list={list} />
      ))}
      {!list.length && !embedded && (
        <button class="drop-pick" onClick={() => pickFiles(role)}>
          <Upload />
          {label}
        </button>
      )}
      {role === 'lte' && !embedded && !list.length && optional && (
        <Note kind="warn">Bez LTE bude všetko NSA nepokryté. Nameraný signál 5G zostane vo výsledkoch.</Note>
      )}
      {role === 'main' && grid && (
        <Note kind="warn">Toto vyzerá ako mriežka. Sem vložte merania signálu z prístroja.</Note>
      )}
      {role === 'main' && j.main.length > 0 && (
        <div class="row wrap-row">
          <button class="minor" onClick={() => ui.openMap(false)}>
            <Map />
            Ukázať na mape
          </button>
          <button class="minor" onClick={() => ui.go('columns')}>
            <Columns3 />
            Stĺpce a kódovanie
          </button>
          {list.length > 1 && (
            <button
              class="text-btn muted"
              onClick={() => {
                if (confirm('Odobrať všetky hlavné merania?')) {
                  j.main = []
                  j.infer()
                  ui.invalidatePreview()
                  ui.edit()
                }
              }}
            >
              Odobrať všetky
            </button>
          )}
        </div>
      )}
      {role === 'grid' && j.grid && j.main.length === 1 && (j.grid.error || grid) && (
        <button onClick={ui.swap}>
          <ArrowUpDown />
          Zameniť meranie a mriežku
        </button>
      )}
      {role === 'grid' && (
        <div class={j.protocol ? 'cols' : ''}>
          <Text
            label="Kód obce · voliteľné"
            value={j.code}
            set={(v) => {
              j.code = v
              ui.edit()
            }}
            placeholder="Všetky navštívené zóny"
            hint="Zadajte KOD_OBEC aj s úvodnými nulami."
          />
          {j.protocol && (
            <Text
              label="Názov obce · voliteľné"
              value={j.place}
              set={(v) => {
                j.place = v
                ui.edit()
              }}
              hint="Zapíše sa do Excelu. Výber zón sa nezmení."
            />
          )}
        </div>
      )}
      {role === 'gsm' && <GsmOptions />}
      {role === 'lte' && j.coverage && (
        <Toggle
          label="Vyžadovať SINR v LTE"
          checked={j.params.lteQuality}
          set={(v) => {
            j.params.lteQuality = v
            ui.edit()
          }}
          hint="Pri zapnutí vyradíme neúplné riadky LTE."
        />
      )}
      {role === 'main' && j.coverage && j.tech !== 'gsm' && j.main.length > 0 && (
        <>
          {j.params.checkQuality && !j.mapped(j.mapKey).sinr && (
            <Note kind="warn">
              Stĺpec kvality SINR sa nenašiel. Vyberte ho v ponuke Stĺpce a kódovanie alebo vypnite kontrolu
              kvality, ak to metodika povoľuje.
            </Note>
          )}
          <Toggle
            label="Zohľadniť SINR"
            checked={j.params.checkQuality}
            set={(v) => {
              j.params.checkQuality = v
              ui.edit()
            }}
            hint="Pri zapnutí sa riadky bez platnej kvality vyradia."
          />
        </>
      )}
    </DropPanel>
  )
}
export function GsmOptions() {
  const p = ui.job.params
  return (
    <>
      <Toggle
        checked={p.bothGsm}
        label="Kontrolovať TotalPower aj SCHPower"
        set={(v) => {
          p.bothGsm = v
          ui.edit()
        }}
      />
      {!p.bothGsm && ui.job.protocol && (
        <Tabs
          label="Výkon GSM"
          value={p.gsmSch ? 'sch' : 'auto'}
          choices={{ auto: 'Automaticky', sch: 'SCHPower' }}
          set={(v) => {
            p.gsmSch = v === 'sch'
            ui.edit()
          }}
        />
      )}
    </>
  )
}
function Technology() {
  const j = ui.job,
    p = j.params
  const techs = Object.fromEntries(
    (['gsm', 'lte', '5g_nsa', '5g_sa'] as Tech[])
      .filter((t) => t !== 'gsm' || !j.protocol)
      .map((t) => [t, technologies[t]]),
  )
  if (j.zones)
    return (
      <Panel title="Meranie zo SQC">
        {j.main.some((s) => s.sqc) && !p.mobile && (
          <Tabs
            label="Skener"
            value={p.stream}
            choices={{ lte: 'LTE', '5g': '5G NR' }}
            set={(v) => {
              p.stream = v
              j.mapping = {}
              ui.edit(true)
            }}
          />
        )}
        <Toggle
          label="Synchronizovať 5G NR s NSA LTE"
          checked={p.mobile}
          set={(v) => {
            p.mobile = v
            j.mapping = {}
            ui.edit(true)
          }}
          hint="Porovnáme 5G s LTE podľa času a kódov siete. Zo SQC sa použijú oba záznamy."
        />
      </Panel>
    )
  if (!j.coverage) return null
  return (
    <Panel title={j.protocol ? 'Typ protokolu' : 'Technológia'}>
      <Tabs label="Technológia" value={j.tech} choices={techs} set={(v: Tech) => ui.setTech(v)} />
      {j.tech === '5g_sa' && (
        <p class="sm">
          5G SA hodnotí samotné 5G.{' '}
          {j.needsGsm
            ? 'Doplnkové meranie LTE vyplní vlastnú tabuľku v šablóne.'
            : 'Ak treba potvrdenie cez LTE, vyberte 5G NSA.'}
        </p>
      )}
      {j.tech === '5g_nsa' && (
        <p class="sm">
          5G NSA vyžaduje potvrdenie cez LTE s príznakom NR.{j.points ? ' V polomere stačí jedno NR áno.' : ''}
        </p>
      )}
      {j.needsGsm && j.tech !== 'lte' && (
        <Toggle label="DB · nepokrytie vnútri" checked={p.db} set={(db) => ui.setTech(j.tech, db)} />
      )}
      {j.tech === 'gsm' && <GsmOptions />}
    </Panel>
  )
}
export function Shortcuts() {
  const j = ui.job
  return (
    <div class="cols">
      <button class="shortcut" onClick={() => ui.go('rules')}>
        <ListFilter />
        <span class="grow">
          Filtre sietí
          <small>{j.enabled.length ? 'Zapnuté filtre · ' + j.enabled.length : 'Bez filtrov · Pridať TXT'}</small>
        </span>
        <ChevronRight />
      </button>
      <button class="shortcut" onClick={() => ui.go('time')}>
        <Clock />
        <span class="grow">
          Časové úseky
          <small>
            {j.paused
              ? 'Pozastavené'
              : j.cuts.length
                ? 'Vynechané úseky · ' + j.cuts.length
                : 'Vynechať časť merania'}
          </small>
        </span>
        <ChevronRight />
      </button>
    </div>
  )
}
export function Files() {
  const j = ui.job
  const title = j.protocol
    ? tasks[j.task]
    : j.area
      ? 'Pridajte meranie a mriežku'
      : j.points
        ? 'Pridajte súbor pre každé stanovište'
        : j.frequencies
          ? 'Pridajte merania LTE alebo 5G'
          : j.zones
            ? 'Pridajte podklady pre pôvodné zóny'
            : 'Pridajte merania z jazdy'
  const sub = j.protocol
    ? j.area
      ? 'Pridajte pôvodné merania tej istej obce a vzor Excelu. Zóny vopred vytvárať nemusíte.'
      : 'Pridajte pôvodné meranie za každé miesto a vzor Excelu. Každé miesto dostane vlastný riadok.'
    : j.area
      ? 'Meranie určí silu signálu. Mriežka priradí body k zónam a doplní počet obyvateľov.'
      : j.points
        ? 'Z polôh v každom súbore určíme stred a vyhodnotíme body v zadanom polomere.'
        : j.frequencies
          ? 'Frekvencie zoskupíme podľa siete. Na kontrolu pásiem pridajte vlastné filtre TXT.'
          : j.zones
            ? 'Zachová sa pôvodný spôsob výpočtu aj formát oboch CSV.'
            : 'Úseky alebo štvorce vytvoríme z polôh v meraní. Mriežku netreba.'
  const compatible = [...ui.spaces.values()]
    .map((w) => w.job)
    .filter((x) => !x.protocol && x.coverage && x.main.length && family(x.tech) === family(j.tech))
  return (
    <>
      <Title text={title}>{sub}</Title>
      <Technology />
      {j.points && (
        <Text
          label="Polomer stanovišťa"
          numeric
          unit="m"
          value={j.params.radius}
          set={(v) => {
            j.params.radius = v
            ui.edit()
          }}
          hint="Polomer sa počíta od priemernej polohy v každom súbore. Pred kontrolou môžete nastaviť rozsah podľa metodiky."
        />
      )}
      {j.protocol &&
        !j.main.length &&
        compatible.map((other) => (
          <button
            key={other.task}
            onClick={() =>
              ui.add(
                'main',
                other.main.map((s) => s.file),
              )
            }
          >
            <FilesIcon />
            Prevziať hlavné merania zo zón · {tasks[other.task]}
          </button>
        ))}
      <InputPanel role="main" />
      {j.needsLte && <InputPanel role="lte" />}
      {j.needsGsm && <InputPanel role="gsm" />}
      {j.area && <InputPanel role="grid" />}
      {j.protocol && <InputPanel role="template" />}
      {j.coverage && (
        <Fold title="Ďalšie možnosti načítania">
          {(j.tech === 'lte' || j.needsLte) && (
            <Text
              label="Stĺpec príznaku NR v LTE · voliteľné"
              placeholder="5G NR alebo NR"
              value={j.params.nrColumn}
              set={(v) => {
                j.params.nrColumn = v
                ui.edit(true)
              }}
            />
          )}
          <Text
            numeric
            label="Najvyššia rýchlosť"
            value={j.params.speed}
            unit="km/h"
            placeholder="Predvolené"
            set={(v) => {
              j.params.speed = v
              ui.edit(true)
            }}
            hint={
              j.mode === 'coverage'
                ? 'Prázdne pole ponechá merania bez obmedzenia rýchlosti.'
                : 'Prázdne pole znamená pre LTE a GSM limit 150 km/h, pre 5G bez obmedzenia.'
            }
          />
        </Fold>
      )}
      <Shortcuts />
      <p class="sm">Súbory môžete presunúť do príslušného poľa. Spracúvajú sa iba v tomto prehliadači.</p>
      <Bar>
        <button class="primary" onClick={() => ui.check()}>
          {j.protocol ? 'Skontrolovať podklady' : 'Skontrolovať dáta'}
          <ArrowRight />
        </button>
      </Bar>
    </>
  )
}

function MapColumns({ id }: { id: string }) {
  const j = ui.job,
    gsm = id === 'gsm',
    anchor = id === 'anchor'
  const extra =
    j.lte[0]?.scans.find((s) => s.schema.technology === 'lte') ||
    j.main[0]?.scans.find((s) => s.schema.technology === 'lte')
  const values = anchor ? extra?.schema.columns || [] : j.columns(id)
  if (!values.length) return null
  const mapping = anchor ? { ...extra?.lte, ...j.mapping.anchor } : j.mapped(id)
  const fields: Names = {
    latitude: 'Zemepisná šírka',
    longitude: 'Zemepisná dĺžka',
    frequency: j.coverage ? 'Frekvencia v Hz' : 'Kanál / frekvencia',
    pci: 'PCI',
    mcc: 'MCC',
    mnc: 'MNC',
    rsrp: gsm ? 'Výkon GSM' : 'RSRP',
    sinr: j.coverage && (anchor ? j.params.lteQuality : j.params.checkQuality) ? 'SINR' : 'SINR · voliteľné',
  }
  const title = anchor
    ? 'Doplnkové LTE'
    : j.frequencies
      ? id.toUpperCase()
      : j.coverage
        ? technologies[j.tech]
        : 'Všetky súbory'
  return (
    <Panel title={title} extra={<span class="badge">{values.length} stĺpcov</span>}>
      <div class="cols">
        {Object.entries(fields)
          .filter(([k]) => !gsm || !['pci', 'sinr'].includes(k))
          .map(([k, name]) => (
            <Select
              key={k}
              label={name}
              choices={cols(values, k === 'sinr' ? 'Bez SINR' : 'Automaticky')}
              value={mapping[k] || ''}
              set={(v) => {
                if (!v && k !== 'sinr') delete j.mapping[id]?.[k]
                else j.setColumn(id, k, v)
                ui.edit(true)
              }}
            />
          ))}
      </div>
      {!anchor && j.coverage && j.tech.startsWith('5g') && (
        <p class="sm">Pri zmene RSRP sa priradí SINR z rovnakého druhu signálu, ak je taký stĺpec dostupný.</p>
      )}
    </Panel>
  )
}
export function Columns() {
  const j = ui.job
  return (
    <>
      <Title
        text="Mapovanie stĺpcov"
        tools={
          <button
            class="minor"
            onClick={() => {
              j.mapping = {}
              ui.edit(true)
            }}
          >
            <RotateCcw />
            Navrhnúť znova
          </button>
        }
      >
        {j.tech === 'gsm' && j.coverage
          ? 'Použite TotalPower alebo SCHPower a frekvenciu v Hz. GSM nepotrebuje PCI ani SINR.'
          : j.coverage
            ? 'Použite rovnaký druh signálu pre RSRP a SINR. Frequency a SSRef sú v Hz.'
            : 'Skontrolujte priradenie názvov z hlavičky merania.'}
      </Title>
      {j.frequencies && j.main.some((s) => !s.tech) && (
        <Note kind="warn">Najprv priraďte technológiu ku každému CSV v kroku Súbory.</Note>
      )}
      {(j.frequencies ? ['lte', '5g'] : [j.mapKey]).map((id) => (
        <MapColumns key={id} id={id} />
      ))}
      {j.needsLte && (j.lte.length > 0 || j.embedded) && j.coverage && <MapColumns id="anchor" />}
      <Panel title="Kontrola vstupných hlavičiek">
        {[...j.main, ...(j.needsLte ? j.lte : []), ...(j.needsGsm ? j.gsm : [])].map((s) => (
          <div key={s.path} class="stack">
            <h3>{s.file.name}</h3>
            {!s.sqc && (
              <Select
                label="Kódovanie"
                value={s.encoding}
                choices={encoding}
                set={(v) => {
                  s.encoding = v
                  void ui.reload(s, j.main.includes(s) ? 'main' : j.lte.includes(s) ? 'lte' : 'gsm')
                }}
              />
            )}
            {s.error && <Note kind="error">{s.error}</Note>}
            {s.scans.map(({ schema }, i) => (
              <div key={i}>
                <p class="sm">
                  {schema.technology.toUpperCase()} · riadok {schema.header_line + 1} · {schema.encoding}
                </p>
                <p class="wrap">{schema.columns.join(' · ')}</p>
              </div>
            ))}
            <hr />
          </div>
        ))}
      </Panel>
      <Bar>
        <button class="primary" onClick={ui.back}>
          <Check />
          Použiť stĺpce
        </button>
      </Bar>
    </>
  )
}
function RuleRow({ item }: { item: Filter }) {
  const j = ui.job
  const [detail, show] = useState(false)
  return (
    <div class="file stack">
      <div class="row">
        <Toggle
          class="grow wrap"
          label={item.file.name}
          checked={item.enabled}
          disabled={!item.rule}
          set={(v) => {
            j.setRules(v, item.path)
            ui.edit(true)
          }}
        />
        {item.rule && (
          <button class="minor" aria-expanded={detail} onClick={() => show(!detail)}>
            {detail ? 'Skryť' : 'Pravidlá'}
          </button>
        )}
        <IconButton
          label={'Odobrať filter · ' + item.file.name}
          onClick={() => {
            j.rules = j.rules.filter((x) => x !== item)
            ui.edit(true)
          }}
        >
          <Trash2 />
        </IconButton>
      </div>
      {item.error && <Note kind="error">Filter sa nepoužije. {item.error}</Note>}
      {detail && item.rule && (
        <div class="stack">
          <p class="sm">Stačí splniť jeden z riadkov. Vnútri riadka platia všetky podmienky naraz.</p>
          <pre>
            {item.rule.groups
              .map((group) =>
                group.map((f) => f.field + ' ' + f.lo + (f.lo === f.hi ? '' : ' – ' + f.hi)).join('  ·  '),
              )
              .join('\n')}
          </pre>
          <p>
            Priradí{' '}
            {Object.entries(item.rule.set)
              .map(([field, values]) => field + ' ' + values.join(', '))
              .join(' · ')}
          </p>
        </div>
      )}
    </div>
  )
}
export function Rules() {
  const j = ui.job
  const active = j.enabled.length
  const valid = active + j.inactive.length
  const setAll = (enabled: boolean) => {
    j.setRules(enabled)
    ui.edit(true)
  }
  return (
    <>
      <Title text="Filtre sietí" tools={<span class="badge">Zapnuté · {active}</span>}>
        {j.frequencies
          ? 'Zapnuté filtre overia priradenie siete v strede a na okrajoch pásma.'
          : 'Filtre priraďujú merania operátorom. Po zmene filtrov zopakujte kontrolu dát.'}
      </Title>
      <DropPanel role="filter" title="Vlastné filtre">
        <div class="row">
          <div class="grow">
            <h2>Vlastné filtre</h2>
            <p class="sm">Vyberte alebo sem presuňte jeden či viac súborov TXT. Platia iba pre túto úlohu.</p>
          </div>
          {j.rules.length > 0 && (
            <button class="minor" onClick={() => pickFiles('filter')}>
              <FolderOpen />
              Pridať TXT
            </button>
          )}
        </div>
        {!j.rules.length && (
          <button class="drop-pick" onClick={() => pickFiles('filter')}>
            <Upload />
            Pridať TXT
          </button>
        )}
        {valid > 1 && (
          <div class="row wrap-row">
            <button class="minor" disabled={active === valid} onClick={() => setAll(true)}>
              Zapnúť všetky
            </button>
            <button class="minor" disabled={!active} onClick={() => setAll(false)}>
              Vypnúť všetky
            </button>
          </div>
        )}
        {j.rules.map((r) => (
          <RuleRow key={r.path} item={r} />
        ))}
      </DropPanel>
      {!active ? (
        <Note>
          Bez filtrov použijeme údaje o sieti z merania.
          {j.frequencies && ' Zhoda s frekvenčnými pásmami sa nebude posudzovať.'}
        </Note>
      ) : !j.frequencies && (
        <Toggle
          label={j.coverage ? 'Započítať zdieľanie siete' : 'Ponechať aj pôvodné riadky'}
          hint="Ak filter zmení sieť, zachováme aj pôvodného operátora."
          checked={j.coverage ? j.params.share : j.params.shareLegacy}
          set={(v) => {
            if (j.coverage) j.params.share = v
            else j.params.shareLegacy = v
            ui.edit(true)
          }}
        />
      )}
      <Bar>
        <button class="primary" onClick={ui.back}>
          <Check />
          {active ? 'Použiť filtre' : 'Pokračovať bez filtrov'}
        </button>
      </Bar>
    </>
  )
}
const datePattern = /^(\d\d?)\.(\d\d?)\.(\d{4})$/
function displayDate(s: string) {
  const m = s.trim().match(datePattern)
  return m ? m[3] + '-' + m[2].padStart(2, '0') + '-' + m[1].padStart(2, '0') : s
}
function DateTime({ label, value, set }: { label: string; value: string; set: (v: string) => void }) {
  const [date, time = ''] = value.split(/[ T]/)
  const exceptional = /[+-]\d\d:\d\d$/.test(time)
  if (exceptional) return <Text label={label + ' · s posunom UTC'} value={value} set={set} />
  return (
    <div class="stack">
      <label class="field">
        <span>{label} · dátum</span>
        <input
          type="date"
          value={displayDate(date)}
          onChange={(e) => set(e.currentTarget.value.split('-').reverse().join('.') + ' ' + time)}
        />
      </label>
      <Text label={label + ' · čas'} placeholder="14:03:21.000" value={time} set={(t) => set(date + ' ' + t)} />
    </div>
  )
}
function Interval({ index }: { index?: number }) {
  const j = ui.job
  const sample = j.main[0]?.scans[0]?.schema.sample_date || ''
  const original = index === undefined ? undefined : j.cuts[index]
  const [v, set] = useState<WindowTime>(original || { start: sample + ' ', end: sample + ' ' })
  const [error, setError] = useState('')
  const save = async () => {
    try {
      const data = { start: v.start.trim(), end: v.end.trim() }
      await reader.request({ cmd: 'validateTime', window: data })
      if (index === undefined) {
        j.cuts.push(data)
        set({ start: sample + ' ', end: sample + ' ' })
      } else j.cuts[index] = data
      setError('')
      j.paused = false
      ui.edit(true)
    } catch (e) {
      setError(friendly(e))
    }
  }
  const dirty = !original || original.start !== v.start || original.end !== v.end
  return (
    <Panel
      title={index === undefined ? 'Nový úsek' : 'Úsek ' + (index + 1)}
      extra={
        index !== undefined && (
          <IconButton
            label="Odobrať úsek"
            onClick={() => {
              j.cuts.splice(index, 1)
              ui.edit(true)
            }}
          >
            <Trash2 />
          </IconButton>
        )
      }
    >
      <div class="cols">
        <DateTime label="Od" value={v.start} set={(start) => set({ ...v, start })} />
        <DateTime label="Do" value={v.end} set={(end) => set({ ...v, end })} />
      </div>
      {error && <Note kind="error">{error}</Note>}
      <div class="row wrap-row">
        <button class="minor" onClick={() => ui.openMap(false, undefined, true, index)} disabled={!j.main.length}>
          <Map />
          {original ? 'Zmeniť na mape' : 'Vybrať na mape'}
        </button>
        <div class="grow" />
        <button class="minor" onClick={save} disabled={!dirty}>
          {original ? <Check /> : <Plus />}
          {original ? 'Uložiť zmenu' : 'Pridať úsek'}
        </button>
      </div>
    </Panel>
  )
}
export function Time() {
  const j = ui.job
  return (
    <>
      <Title text="Časové úseky">
        Vyberte, ktoré časti merania chcete vynechať. Použite dva body na mape alebo zadajte miestny čas na
        Slovensku.
      </Title>
      <Fold title="Ako zadať čas">
        <p>
          Použite hodiny a minúty, napríklad 14:25. Pre presný výber môžete doplniť sekundy a milisekundy,
          napríklad 14:25:30.125. Skontrolujte aj dátum záznamu.
        </p>
        <p>
          Na mape kliknite na začiatok a koniec úseku alebo vyberte prejazd tunelom. Voľbu potvrďte. Pôvodný súbor
          sa nemení.
        </p>
      </Fold>
      {!!j.cuts.length && (
        <Toggle
          label="Použiť vynechané úseky"
          checked={!j.paused}
          set={(b) => {
            j.paused = !b
            ui.edit(true)
          }}
        />
      )}
      {j.cuts.map((c, i) => (
        <Interval index={i} key={i + c.start + c.end} />
      ))}
      <Interval key="new" />
      <Bar>
        <button class="primary" onClick={ui.back}>
          <Check />
          Hotovo
        </button>
      </Bar>
    </>
  )
}
