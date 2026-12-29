import { useState } from 'preact/hooks'
import { Download, FileText, FolderOpen, Map, RotateCcw } from 'lucide-preact'
import { ui } from './state'
import type { ExportFile } from './state'
import { Bar, Fold, Note, Panel, Tabs, Text, Title, Toggle } from './components'
import { download } from './compute'
import { number, today, token } from './types'
import type { Scope } from './types'
import { snapshots } from './map/print'

const mime: Record<string, string> = {
  csv: 'text/csv',
  xlsx: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
  pdf: 'application/pdf',
}
const normalized = (value: string) => value.normalize('NFC').trim().toLowerCase()
function nameFor(name: string, ext: string) {
  const clean = name.trim()
  if (!clean || clean === '.' || clean === '..' || /[\x00-\x1f\\/?<>:*|"]/.test(clean) || clean.startsWith('.'))
    throw Error('Zvoľte platný názov bez cesty a špeciálnych znakov.')
  const file = clean.toLowerCase().endsWith('.' + ext) ? clean : clean + '.' + ext
  if (new TextEncoder().encode(file).length > 255) throw Error('Zvoľte kratší názov súboru.')
  if (ui.result.source.files.some((x) => normalized(x.file.name) === normalized(file)))
    throw Error('Názov „' + file + '“ patrí vstupu. Zvoľte iný názov kópie.')
  return file
}
function output(blob: Blob, name: string, ext: string): ExportFile {
  if (!blob?.size) throw Error('Nepodarilo sa pripraviť súbor ' + name + '.')
  return { blob: blob.slice(0, blob.size, mime[ext]), name }
}
async function preview(file: ExportFile) {
  const url = URL.createObjectURL(file.blob)
  const a = document.createElement('a')
  a.href = url
  a.target = '_blank'
  a.rel = 'noopener noreferrer'
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 120000)
}
function Downloads({ files }: { files: ExportFile[] }) {
  return (
    <Panel
      title="Pripravené súbory"
      sub={
        files.length > 1
          ? 'Ak prehliadač povolil iba jedno stiahnutie, stiahnite druhý súbor samostatne.'
          : 'Súbor môžete stiahnuť znova.'
      }
    >
      {files.map((file) => (
        <div class="row wrap-row" key={file.name}>
          <div class="grow">
            <b>{file.name}</b>
            <small>{number(file.blob.size / 1000, 1)} kB</small>
          </div>
          {file.blob.type === mime.pdf && (
            <button class="minor" onClick={() => preview(file)}>
              <FileText />
              Otvoriť PDF
            </button>
          )}
          <button class="minor" onClick={() => download(file.blob, file.name)}>
            <Download />
            Stiahnuť
          </button>
        </div>
      ))}
    </Panel>
  )
}
function ScopePicker({ paper = false }: { paper?: boolean }) {
  const r = ui.result
  const scope = paper ? r.form.scope : r.scope
  return (
    <Panel title={paper ? 'Tabuľky pokrytia' : 'Ktoré výsledky uložiť?'}>
      <Tabs
        label="Rozsah"
        value={scope}
        choices={{
          operators: 'Operátori samostatne',
          any_network: paper ? 'Aspoň jedna sieť' : 'Najlepší operátor',
          both: 'Obe možnosti',
        }}
        set={(s: Scope) => {
          if (paper) {
            r.form.scope = s
            r.pdf = undefined
          } else r.setScope(s)
          ui.edit()
        }}
      />
      {paper ? (
        <p class="sm">
          {scope === 'operators'
            ? 'Každý operátor má samostatné hodnotenie.'
            : scope === 'both'
              ? 'Všetci operátori aj spoločné pokrytie pre každú technológiu.'
              : 'Pre každú technológiu stačí v danom mieste pokrytie aspoň jednou sieťou.'}
        </p>
      ) : (
        <p class="sm">
          {scope === 'operators'
            ? 'Uložia sa všetci operátori v pôvodnom formáte. Každý má vlastné riadky v podrobnom CSV aj v súhrne.'
            : scope === 'any_network'
              ? 'Za každé miesto a technológiu sa uloží celý riadok jedného operátora. Rozhoduje pokrytie vonku a vnútri, pri zhode sila signálu.'
              : 'V každom CSV budú samostatné riadky operátorov aj spoločné vyhodnotenie. Odlišuje ich stĺpec Scope.'}
        </p>
      )}
    </Panel>
  )
}
const essential = new Set([
  'id',
  'technology',
  'mcc',
  'mnc',
  'latitude',
  'longitude',
  'xsjtsk',
  'ysjtsk',
  'rsrp',
  'sinr',
  'frequency',
  'ssref',
  'pci',
  'zones',
  'inside',
  'outside',
  'scope',
  'kodobec',
])
function ColumnChoice({ index }: { index: number }) {
  const r = ui.result
  const [query, search] = useState('')
  const all = r.headings(index),
    selected = r.columns[index] ?? all,
    unique = [...new Set(all)]
  function set(list: string[] | null) {
    r.columns[index] =
      list === null || list.length === unique.length ? null : unique.filter((k) => list.includes(k))
    r.output = []
    ui.edit()
  }
  if (!all.length) return <p class="sm">Pre túto technológiu nie sú žiadne riadky.</p>
  const visible = unique.filter((k) => k.toLowerCase().includes(query.trim().toLowerCase()))
  return (
    <Fold title={'Vybrať stĺpce · ' + all.filter((k) => selected.includes(k)).length + ' z ' + all.length}>
      <p class="sm">
        Do CSV sa uložia iba zaškrtnuté stĺpce s pôvodnými názvami a v pôvodnom poradí. Výpočet a mapa ostanú
        rovnaké.
      </p>
      <div class="row wrap-row">
        <button class="minor" onClick={() => set(null)}>
          Všetky
        </button>
        <button class="minor" onClick={() => set([])}>
          Žiadne
        </button>
        {unique.some((k) => essential.has(token(k))) && (
          <button class="minor" onClick={() => set(unique.filter((k) => essential.has(token(k))))}>
            Základné
          </button>
        )}
        <Text class="grow" label="Hľadať stĺpec" value={query} set={search} />
      </div>
      <div class="select-columns">
        {visible.map((k) => (
          <Toggle
            key={k}
            checked={selected.includes(k)}
            label={k || 'Prázdny názov'}
            set={(on) => set(on ? [...selected, k] : selected.filter((v) => v !== k))}
          />
        ))}
      </div>
      {!visible.length && <p class="sm">Nenašiel sa žiadny stĺpec.</p>}
      {!selected.length && <Note kind="warn">Vyberte aspoň jeden stĺpec.</Note>}
      {r.scope === 'both' && unique.includes('Scope') && !selected.includes('Scope') && (
        <Note kind="warn">Bez stĺpca Scope sa spoločné a samostatné riadky ťažšie rozlišujú.</Note>
      )}
    </Fold>
  )
}

type Folder = { getFileHandle: (name: string, opts?: { create: boolean }) => Promise<FileSystemFileHandle> }
const chooseFolder = (
  window as Window & { showDirectoryPicker?: (options: { mode: 'readwrite' }) => Promise<Folder> }
).showDirectoryPicker
async function writeFiles(folder: Folder, files: ExportFile[]) {
  const existing: string[] = []
  for (const file of files) {
    try {
      await folder.getFileHandle(file.name)
      existing.push(file.name)
    } catch (e) {
      if (!(e instanceof DOMException && e.name === 'NotFoundError')) throw e
    }
  }
  if (existing.length && !confirm('Prepísať tieto existujúce súbory?\n' + existing.join('\n'))) return false
  let count = 0
  try {
    for (const file of files) {
      const fileHandle = await folder.getFileHandle(file.name, { create: true })
      const writer = await fileHandle.createWritable()
      try {
        await writer.write(file.blob)
        await writer.close()
      } catch (e) {
        await writer.abort().catch(() => {})
        throw e
      }
      count++
    }
  } catch (e) {
    throw Error(
      'V priečinku je uložených ' +
        count +
        ' z ' +
        files.length +
        ' súborov. Zvyšné si môžete stiahnuť samostatne. ' +
        (e instanceof Error ? e.message : ''),
    )
  }
  return true
}
async function save(directory = false) {
  const r = ui.result,
    j = r.source
  await ui.work('Pripravujem výstupy', async (update) => {
    const ext = j.protocol ? 'xlsx' : 'csv'
    const names = r.names.map((n) => nameFor(n, ext))
    if (new Set(names.map(normalized)).size !== names.length) throw Error('Pre každý výstup zvoľte iný názov.')
    const folder = directory && chooseFolder ? await chooseFolder.call(window, { mode: 'readwrite' }) : undefined
    const [a, b] = r.columns
    const columns = j.frequencies ? { frequencies_5g: a, frequencies_lte: b } : { zones: a, stats: b }
    const { outputs } = await r.engine.request(
      { cmd: 'export', scope: j.protocol ? 'operators' : r.scope, columns },
      {},
      update,
    )
    if (outputs.length !== names.length) throw Error('Nesúhlasí počet výstupných súborov.')
    r.output = outputs.map((blob, i) => output(blob, names[i], ext))
    if (folder) {
      if (!(await writeFiles(folder, r.output))) return
    } else for (const file of r.output) download(file.blob, file.name)
    r.saved = true
    ui.notify(
      folder
        ? 'Súbory sú uložené vo vybranom priečinku.'
        : 'Súbory sú pripravené. Skontrolujte stiahnuté súbory v prehliadači.',
    )
  })
  if (r.output.length) document.querySelector('.scroll')?.scrollTo(0, 0)
}
export function Export() {
  const r = ui.result,
    j = r.source,
    labels = j.protocol
      ? ['Kópia protokolu XLSX']
      : j.frequencies
        ? ['Frekvencie 5G', 'Frekvencie LTE']
        : ['Podrobné výsledky', 'Súhrnné štatistiky']
  return (
    <>
      <Title text={j.protocol ? 'Uložiť protokol' : 'Uložiť výsledky'}>
        {j.protocol
          ? 'Uloží sa vyplnená kópia šablóny. Pôvodný zošit zostane nezmenený.'
          : 'Pred stiahnutím skontrolujte názvy a stĺpce oboch súborov CSV.'}
      </Title>
      {!!r.output.length && <Downloads files={r.output} />}
      {j.coverage && !j.protocol && <ScopePicker />}
      {r.names.map((name, i) => (
        <Panel title={labels[i]} key={i}>
          <Text
            label="Názov súboru"
            value={name}
            set={(v) => {
              r.names[i] = v
              r.output = []
              ui.edit()
            }}
          />
          {!j.protocol && <ColumnChoice index={i} />}
        </Panel>
      ))}
      <div class="row wrap-row">
        <button
          class="minor"
          onClick={() => {
            r.names = r.value.paths.map((n) => n.split('/').pop()!)
            r.output = []
            ui.edit()
          }}
        >
          <RotateCcw />
          Pôvodné názvy
        </button>
        <button class="minor" onClick={() => ui.go('pdf')}>
          <FileText />
          Protokol PDF
        </button>
      </div>
      <Bar>
        {chooseFolder && (
          <button onClick={() => save(true)}>
            <FolderOpen />
            Do priečinka
          </button>
        )}
        <button class="primary" onClick={() => save()}>
          <Download />
          {j.protocol ? 'Uložiť XLSX' : 'Uložiť súbory'}
        </button>
      </Bar>
    </>
  )
}
const fields = [
  ['organization', 'Organizácia', 74, 'Organizácia alebo pracovisko'],
  ['reference', 'Číslo protokolu', 36, 'Evidenčné číslo'],
  ['location', 'Miesto merania', 52, 'Obec, trasa alebo lokalita'],
  ['measured', 'Termín merania', 46, 'Dátum alebo obdobie merania'],
  ['author', 'Vyhotovil / vyhotovila', 48, 'Meno a priezvisko'],
] as const
async function makePdf() {
  const r = ui.result,
    f = r.form
  await ui.work('Pripravujem protokol PDF', async (update) => {
    const name = nameFor(f.name, 'pdf')
    const info = {
      organization: '',
      reference: '',
      location: '',
      measured: '',
      author: '',
      scope: f.scope,
      sources: f.sources,
      issued: today(),
    }
    for (const [k, label, limit] of fields) {
      const v = f[k].trim().replace(/\s+/g, ' ')
      if ([...v].length > limit)
        throw Error('Pole „' + label + '“ môže mať najviac ' + limit + ' znakov, aby sa zmestilo do protokolu.')
      info[k] = v
    }
    const { maps, inputs } = await snapshots(r, ui.dark, update)
    const { outputs } = await r.engine.request({ cmd: 'pdf', maps, info }, inputs, (p) =>
      update({ ...p, percent: 65 + (p.percent || 0) * 0.35 }),
    )
    r.pdf = output(outputs[0], name, 'pdf')
    download(r.pdf.blob, name)
    ui.notify('PDF je pripravené. Skontrolujte stiahnuté súbory v prehliadači.')
  })
  document.querySelector('.scroll')?.scrollTo(0, 0)
}
export function Pdf() {
  const r = ui.result,
    f = r.form,
    m = r.map
  const pages = m.pages(f.scope, f.choice)
  function edit() {
    r.pdf = undefined
    ui.edit()
  }
  return (
    <>
      <Title text="Protokol PDF">
        PDF obsahuje výsledky za celý výpočet a miesto na podpis. Každá mapa má vlastnú stranu s legendou.
      </Title>
      {r.pdf && <Downloads files={[r.pdf]} />}
      {ui.outdated && (
        <Note kind="warn">
          Protokol vychádza z posledného dokončeného výpočtu. Novšie zmeny vstupov v ňom nie sú zahrnuté.
        </Note>
      )}
      {r.source.coverage && <ScopePicker paper />}
      <Panel title="Mapová príloha" extra={<span class="badge">{number(pages.length)} máp</span>}>
        {m.hasPoints ? (
          <>
            <Tabs
              label="Mapová príloha"
              value={f.choice}
              set={(v: typeof f.choice) => {
                f.choice = v
                edit()
              }}
              choices={{
                all: r.source.coverage ? 'Podľa tabuliek' : 'Všetky siete',
                current: 'Iba aktuálna mapa',
                off: 'Bez máp',
              }}
            />
            {f.choice !== 'off' && (
              <>
                <p class="sm">
                  {f.choice === 'current'
                    ? 'Do prílohy sa vloží iba jeden aktuálny pohľad.'
                    : 'Rovnaký výrez, priblíženie a vzhľad značiek sa použijú pre všetky mapy.'}
                </p>
                <Fold title="Zoznam máp">
                  {pages.map(({ layer }, i) => (
                    <p key={i} class="sm">
                      {i + 1}. {m.description(layer)}
                    </p>
                  ))}
                </Fold>
                <button
                  onClick={() => {
                    r.pdf = undefined
                    ui.openMap(true)
                  }}
                >
                  <Map />
                  Upraviť mapu
                </button>
              </>
            )}
          </>
        ) : (
          <p>Vo výsledkoch chýbajú body na mape. PDF bude obsahovať tabuľky a miesto na podpis.</p>
        )}
      </Panel>
      <Panel title="Údaje do protokolu" sub="Všetky polia sú voliteľné. Dátum vyhotovenia doplníme automaticky.">
        <div class="cols">
          {fields.map(([k, label, limit, placeholder]) => (
            <Text
              key={k}
              label={label}
              value={f[k]}
              placeholder={placeholder}
              set={(v) => {
                f[k] = v
                edit()
              }}
              hint={[...f[k]].length > limit ? 'Najviac ' + limit + ' znakov.' : undefined}
            />
          ))}
        </div>
        <Toggle
          label="Uviesť názvy vstupných súborov bez ciest"
          checked={f.sources}
          set={(v) => {
            f.sources = v
            edit()
          }}
        />
      </Panel>
      <Panel title="Kam uložiť PDF">
        <Text
          label="Názov súboru"
          value={f.name}
          set={(v) => {
            f.name = v
            edit()
          }}
        />
      </Panel>
      <Bar>
        <button class="primary" onClick={makePdf}>
          <Download />
          Uložiť PDF
        </button>
      </Bar>
    </>
  )
}
