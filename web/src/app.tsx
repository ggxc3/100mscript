import { render } from 'preact'
import { useReducer } from 'preact/hooks'
import {
  ArrowRight,
  Check,
  ChevronRight,
  CircleHelp,
  FileSpreadsheet,
  Grid2x2,
  Info,
  List,
  Map as MapIcon,
  MapPin,
  Moon,
  Plus,
  Radio,
  Sun,
  TableProperties,
  RotateCcw,
  HardDriveDownload,
} from 'lucide-preact'
import { ui } from './state'
import { tasks } from './types'
import type { Page, Task } from './types'
import { Bar, Fold, IconButton, Notice, Note, Panel, Progress, Title } from './components'
import { Columns, Files, pickFiles, Rules, Time } from './inputs'
import { CheckData, Settings } from './settings'
import { Results } from './results'
import { Export, Pdf } from './exports'
import { MapPage } from './map/Map'
import { Offline } from './map/Offline'
import { prepare } from './compute'
import './app.css'
import './map/map.css'

declare const __VERSION__: string
function Brand() {
  return (
    <button class="brand" title="O aplikácii" onClick={() => ui.go('about')}>
      <span class="signal" aria-hidden="true">
        {[10, 16, 24, 19, 12].map((h) => (
          <i style={{ height: h }} key={h} />
        ))}
      </span>
      <span>
        <b>100m</b>script
      </span>
    </button>
  )
}
function Rail() {
  const { job: j, step, last } = ui
  const visit = j.checked,
    checked = j.reviewed
  const home = step === 1,
    current = !!last && !ui.outdated
  const names: [string, string, Page, boolean, boolean][] = [
    ['Výber úlohy', home ? 'Čo chcete vytvoriť?' : tasks[j.task], 'home', true, !home],
    [
      home || j.protocol ? 'Podklady' : 'Súbory',
      home ? 'Podľa vybranej úlohy' : j.protocol ? 'Merania a šablóna' : 'Merania a podklady',
      'files',
      !home,
      !!visit,
    ],
    [
      'Kontrola dát',
      home || !visit
        ? 'Priradenie sietí'
        : !checked
          ? 'Treba skontrolovať'
          : visit.data.needsConfirmation
            ? 'S upozorneniami'
            : 'Skontrolované',
      'check',
      !!visit,
      checked && !!visit?.accepted,
    ],
    [
      'Nastavenia',
      !home && j.frequencies ? 'Frekvencie a pásma' : 'Podmienky pokrytia',
      'settings',
      !!visit?.accepted,
      current,
    ],
    [
      home ? 'Výstup' : j.protocol ? 'Protokol' : 'Výsledky',
      home
        ? 'CSV alebo XLSX'
        : ui.outdated
          ? 'Predošlý výpočet'
          : last && !last.saved
            ? 'Na uloženie'
            : j.protocol
              ? last
                ? 'Uložené XLSX'
                : 'Uloženie XLSX'
              : 'Mapa a výstupy',
      'results',
      !!last,
      current,
    ],
  ]
  return (
    <aside class="rail">
      <Brand />
      <nav aria-label="Kroky">
        <div class="overline">
          {home
            ? 'Výber úlohy'
            : j.protocol
              ? 'Protokol XLSX'
              : last && !last.saved
                ? 'Rozpracované'
                : last
                  ? 'Vyhodnotenie'
                  : 'Nové meranie'}
        </div>
        {names.map(([title, sub, page, allowed, done], i) => {
          const active = step === i + 1,
            finished = !home && done && !active
          return (
            <button
              key={page}
              class={'step ' + (active ? 'active' : finished ? 'done' : '')}
              onClick={() => ui.go(page)}
              title={title + ' · ' + sub}
              aria-current={active ? 'step' : undefined}
              disabled={!allowed || (home && i > 0)}
            >
              <span class="counter">{finished ? <Check /> : i + 1}</span>
              <span class="step-copy">
                <b>{title}</b>
                <small>{sub}</small>
              </span>
            </button>
          )
        })}
      </nav>
      <div class="grow" />
      <img src="./hills.svg" alt="" class="hills" />
    </aside>
  )
}
function Header() {
  const { step, job } = ui
  return (
    <header class="topbar">
      <strong>Krok {step} z 5</strong>
      {step > 1 && <span class="badge">{tasks[job.task]}</span>}
      <div class="grow" />
      {step > 1 && (
        <IconButton label="Nové meranie" onClick={() => ui.go('reset')}>
          <Plus />
        </IconButton>
      )}
      <button
        class="text-btn"
        aria-label="Potrebujem poradiť"
        title="Potrebujem poradiť"
        onClick={() => ui.go('help')}
      >
        <CircleHelp />
        <span>Potrebujem poradiť</span>
      </button>
      <div class="divider" />
      <IconButton label="Mapa offline a informácie o aplikácii" onClick={() => ui.go('about')}>
        <HardDriveDownload />
      </IconButton>
      <IconButton label={ui.dark ? 'Svetlý vzhľad' : 'Tmavý vzhľad'} onClick={ui.toggleDark}>
        {ui.dark ? <Sun /> : <Moon />}
      </IconButton>
      <IconButton label="Technický denník" onClick={() => ui.go('log')}>
        <List />
      </IconButton>
    </header>
  )
}
function TaskRow({ task, sub, picture }: { task: Task; sub: string; picture?: string }) {
  const job = ui.spaces.get(task)
  const hint = job?.last ? 'Výsledky sú k dispozícii' : job?.job.main.length ? 'Rozpracované meranie' : sub
  const Symbol =
    task === 'areaReport'
      ? Grid2x2
      : task === 'stationReport'
        ? MapPin
        : task === 'zones'
          ? TableProperties
          : Radio
  return (
    <button class={'pick ' + (picture || '')} onClick={() => ui.select(task)}>
      {picture ? (
        <img class="scene" src={'./' + picture + '.svg'} alt="" />
      ) : (
        <span class="tile-icon">
          <Symbol />
        </span>
      )}
      <span class="grow">
        <b>{tasks[task]}</b>
        <small>{hint}</small>
      </span>
      <ChevronRight />
    </button>
  )
}
function Home() {
  return (
    <div class="welcome">
      <Title text="Čo chcete vytvoriť?">
        Vyberte si výstup. V ďalšom kroku uvidíte presný zoznam potrebných súborov.
      </Title>
      <div class="options">
        <section>
          <div class="category">
            <MapIcon />
            <div>
              <h2>Zóny a merania</h2>
              <small>Mapa a dva súbory CSV</small>
            </div>
          </div>
          <TaskRow task="area" picture="area" sub="Mriežka 100 m a obyvatelia" />
          <TaskRow task="coverage" picture="route" sub="Úseky jazdy alebo štvorce" />
          <TaskRow task="points" picture="points" sub="Signál v okolí každého miesta" />
        </section>
        <section class="blue">
          <div class="category">
            <FileSpreadsheet />
            <div>
              <h2>Protokoly</h2>
              <small>Vyplnená kópia šablóny XLSX</small>
            </div>
          </div>
          <TaskRow task="areaReport" sub="Pokrytie zón a obyvateľov" />
          <TaskRow task="stationReport" sub="Jeden riadok za každé miesto" />
          <div class="protocol-note">
            <Info />
            <span>Stačia pôvodné merania a podklady. Zóny nemusíte vytvárať vopred.</span>
          </div>
        </section>
      </div>
      <div class="options tools">
        <TaskRow task="frequencies" sub="Kontrola frekvencií v Hz" />
        <TaskRow task="zones" sub="Pôvodný výpočet a formát CSV" />
      </div>
      {ui.preset && (
        <div class="row wrap-row">
          <button class="text-btn" onClick={() => ui.restart(false, ui.preset)}>
            <RotateCcw />
            Použiť zapamätané nastavenia · {tasks[ui.preset.task]}
          </button>
          <button class="text-btn muted" onClick={() => ui.savePreset(true)}>
            Zabudnúť
          </button>
        </div>
      )}
      {[...ui.spaces.values()].map(
        ({ last }) =>
          last && (
            <button class="text-btn" key={last.source.task} onClick={() => ui.select(last.source.task, true)}>
              Späť na výsledky · {tasks[last.source.task]} <ArrowRight />
            </button>
          ),
      )}
    </div>
  )
}
function Reset() {
  return (
    <>
      <Title text="Nové meranie">Aktuálna úloha sa začne odznova. Ostatné úlohy zostanú otvorené.</Title>
      {ui.last && !ui.last.saved && (
        <Note kind="warn">
          Pred zatvorením si uložte výstup.{' '}
          <button class="text-btn" onClick={() => ui.go('export')}>
            Uložiť výsledky
          </button>
        </Note>
      )}
      <Panel
        title={tasks[ui.job.task]}
        sub="Môžete si ponechať prahy a nastavenia výpočtu. V oboch prípadoch sa odpoja súbory a zrušia časové výluky."
      >
        <div class="row wrap-row">
          <button onClick={() => ui.restart(false)}>Začať odznova</button>
          <button class="primary" onClick={() => ui.restart(true)}>
            Použiť nastavenia
          </button>
        </div>
      </Panel>
      <button class="text-btn" onClick={() => ui.go('home')}>
        Vybrať inú úlohu a ponechať rozpracovanú <ArrowRight />
      </button>
      <Bar />
    </>
  )
}
function Help() {
  return (
    <>
      <Title text="Ako postupovať">Súbory vyberáte zo svojho zariadenia. Pôvodné súbory ostanú bez zmeny.</Title>
      <Panel title="Vyberte, čo má vzniknúť">
        <p>
          Na výpočet pokrytia a súbory CSV zvoľte obec, trasu alebo stanovištia. Ak už máte šablónu v Exceli,
          začnite priamo protokolom. Z výsledkov oboch postupov môžete vytvoriť aj protokol PDF.
        </p>
        <p>
          Pre frekvencie LTE a 5G použite samostatnú kontrolu v Hz. Ak potrebujete zachovať starší formát CSV,
          vyberte Pôvodné zóny.
        </p>
      </Panel>
      <Fold title="Ako pripraviť podklady" open>
        <p>
          Vyberte merania CSV alebo SQC. Pri zónach obce treba aj mriežku so stredmi v UTM 34N a počtom obyvateľov.
          Každé stanovište predstavuje jeden súbor. Pri protokole obce budete potrebovať aj GSM a šablónu XLSX.
        </p>
        <p>
          Pri 5G NSA doplňte LTE s príznakom NR. Ak SQC obsahuje oba skenery, stačí ho pridať raz. Pri dvoch
          samostatných zoznamoch dodržte rovnaké poradie stanovíšť.
        </p>
        <p>
          Stĺpce skontrolujete v kroku Súbory. Merania v tuneli môžete vynechať výberom dvoch bodov na mape alebo
          zadaním času.
        </p>
        <p>
          Filtre sietí sú voliteľné. Ak ich potrebujete, v kroku Súbory otvorte Filtre sietí a pridajte vlastné
          súbory TXT. Pri novej úlohe ich vyberte znova. Bez filtrov použijeme údaje o sieti z merania.
        </p>
      </Fold>
      <Fold title="Čo robiť pri upozornení">
        <p>
          Kontrola zobrazuje príčinu, názov súboru a ukážky riadkov. Pri nesprávnom čítaní diakritiky skúste
          kódovanie CP1250. Ak nesedia siete, overte stĺpce MCC, MNC, hodnotu frekvencie v Hz a zapnuté filtre.
        </p>
        <p>
          Po oprave zopakujte kontrolu. Pri upozornení sa rozhodnete, či možno s dátami pokračovať. Blokujúcu chybu
          treba opraviť.
        </p>
      </Fold>
      <Fold title="Výsledky, mapa a uloženie">
        <p>
          Na mape vyberajte vrstvy operátorov. Súhrn Aspoň jedna sieť použije najlepší výsledok v danej zóne.
          Rozsah exportu si skontrolujte pred stiahnutím. V PDF môžete použiť mapy ku všetkým štatistikám alebo iba
          aktuálny pohľad.
        </p>
        <p>
          Ak prehliadač povolí len jedno sťahovanie, ďalší súbor môžete stiahnuť jednotlivo. Pri zatvorení stránky
          sa rozpracované merania z pamäte odstránia.
        </p>
      </Fold>
      <Panel title="Klávesové skratky">
        <p>
          Ctrl alebo ⌘ + O pridá meranie. Ctrl alebo ⌘ + Enter pokračuje na ďalší krok. Esc vás vráti späť. Na mape
          môžete prechádzať body šípkami a meniť priblíženie klávesmi + a −.
        </p>
      </Panel>
      <button class="text-btn" onClick={() => ui.go('about')}>
        <HardDriveDownload />
        Mapa offline a informácie o aplikácii
      </button>
      <Bar />
    </>
  )
}
function About() {
  return (
    <>
      <Title text="100mscript">{'Web · verzia ' + __VERSION__ + ' · vyhodnotenie meraní mobilných sietí'}</Title>
      <Panel title="Spracovanie v prehliadači">
        <p>
          Merania, mriežky, šablóny aj výstupy sa spracúvajú v pamäti tohto zariadenia. Obnovením alebo zatvorením
          karty rozpracované úlohy zaniknú. Pred odchodom si výsledky uložte.
        </p>
        <p>
          Prehliadač si môže zapamätať vzhľad a na požiadanie aj parametre. Pri veľkých súboroch závisí dostupná
          pamäť od zariadenia a prehliadača.
        </p>
      </Panel>
      <Offline />
      <Bar />
    </>
  )
}
function Log() {
  return (
    <>
      <Title text="Technický denník">História tejto karty vrátane názvov spracovaných súborov.</Title>
      <div class="row wrap-row">
        <button
          disabled={!ui.logs.length}
          onClick={() =>
            navigator.clipboard
              .writeText(ui.logs.join('\n'))
              .then(() => ui.notify('Denník bol skopírovaný.'))
              .catch(ui.fail)
          }
        >
          Kopírovať
        </button>
        <button
          onClick={() => {
            ui.logs = []
            ui.edit()
          }}
        >
          Vymazať
        </button>
      </div>
      <pre>{ui.logs.join('\n') || 'Denník je zatiaľ prázdny.'}</pre>
      <Bar />
    </>
  )
}
const pages = {
  home: Home,
  files: Files,
  check: CheckData,
  settings: Settings,
  columns: Columns,
  time: Time,
  rules: Rules,
  results: Results,
  export: Export,
  pdf: Pdf,
  help: Help,
  log: Log,
  reset: Reset,
  about: About,
  map: MapPage,
}
function App() {
  const [, refresh] = useReducer((x: number) => x + 1, 0)
  ui.repaint = () => refresh(undefined)
  const PageComponent = pages[ui.page]
  return (
    <div class={'shell ' + (ui.dark ? 'dark ' : '') + (ui.page === 'map' ? 'map-shell' : '')}>
      {ui.page === 'map' ? (
        <MapPage />
      ) : (
        <>
          <Rail />
          <div class="main">
            <Header />
            <div class="scroll" key={ui.page}>
              <main class={ui.page === 'home' ? 'home' : ''}>
                <Notice />
                {(ui.page === 'home' || ui.page === 'about') && ui.webUpdate && (
                  <Note>
                    {ui.webUpdate === 'ready'
                      ? 'Nová verzia je pripravená. Uložte si výsledky, zavrite všetky karty 100mscript a aplikáciu znovu otvorte.'
                      : 'Sťahuje sa nová verzia. Nechajte kartu otvorenú, môžete ďalej pracovať.'}
                  </Note>
                )}
                <PageComponent />
              </main>
            </div>
          </div>
        </>
      )}
      <Progress />
    </div>
  )
}
window.addEventListener('keydown', (e) => {
  if (e.defaultPrevented || ui.progress) return
  if (e.key === 'Escape' && ui.page !== 'home') {
    ui.back()
    return
  }
  if (!e.metaKey && !e.ctrlKey) return
  if (e.key === 'Enter') {
    e.preventDefault()
    document.querySelector<HTMLButtonElement>('footer .primary')?.click()
  } else if (e.key.toLowerCase() === 'l' && ui.page !== 'map') {
    e.preventDefault()
    ui.go('log')
  } else if (e.key.toLowerCase() === 'o' && ui.page !== 'map') {
    e.preventDefault()
    if (ui.page === 'home') ui.select('coverage')
    ui.go('files')
    pickFiles('main')
  }
})
window.addEventListener('dragover', (e) => e.preventDefault())
window.addEventListener('drop', (e) => e.preventDefault())
window.addEventListener('beforeunload', (e) => {
  if (ui.pending.length || ui.progress) {
    e.preventDefault()
    e.returnValue = true
  }
})
window.addEventListener('error', (e) => {
  if (e.error) ui.fail(e.error)
})
window.addEventListener('unhandledrejection', (e) => ui.fail(e.reason))
render(<App />, document.getElementById('app')!)
prepare().catch(ui.fail)
// An updated worker is safe to activate only after all tabs have finished
// using the previous version. Never reload a running analysis.
function watchUpdate(registration: ServiceWorkerRegistration) {
  const changed = () => {
    const phase = !registration.active
      ? undefined
      : registration.installing
        ? 'installing'
        : registration.waiting
          ? 'ready'
          : undefined
    if (ui.webUpdate === phase) return
    ui.webUpdate = phase
    ui.refresh()
  }
  const watch = () => {
    registration.installing?.addEventListener('statechange', changed)
    changed()
  }
  registration.addEventListener('updatefound', watch)
  navigator.serviceWorker.addEventListener('controllerchange', changed)
  watch()
}
if ('serviceWorker' in navigator) {
  navigator.serviceWorker
    .register('./sw.js', { updateViaCache: 'none' })
    .then(watchUpdate)
    .catch(() => ui.log('Prehliadač nepovolil prípravu aplikácie na prácu offline.'))
}
