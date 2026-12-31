# Ako funguje 100mscript

[Desktop a príkazový riadok](desktop.md) · [Web](web.md) · [Výkon pred a po prepise](vykon-blood.md) · [Porovnanie desktopu a webu](vykon-webu.md)

## Jedno jadro pre všetky vstupy

Spracovanie dát, hodnotenie, mapové výpočty a zostavenie výstupov sú v jazyku Blood. [Pracovný priestor](../workspace.blood) obsahuje aj natívne okno, príkazový riadok, moduly pre web a nástroje na testovanie. Na zostavenie aplikácie netreba Rust ani Cargo.

| Priečinok | Za čo zodpovedá |
|---|---|
| [blood/src](../blood/src) | Načítanie CSV a SQC, filtre, mapovanie, kontrola, výpočty, priradenie zón, výsledky, XLSX a PDF |
| [blood/workflow](../blood/workflow) | Rozhodnutia o krokoch a režimoch sprievodcu |
| [blood/cartography](../blood/cartography) | Geometria, podklad Freemap, výber na mape |
| [disk](../disk), [native](../native) | Prístup k miestnemu disku, bezpečné ukladanie a program `measure` |
| [desktop](../desktop) | Aplikácia v `ui.app` s natívnym vykresľovaním. V `host` je napojenie na AppKit a Win32 pre presunutie súborov a otvorenie dokumentu |
| [web/engine](../web/engine) | Rozhranie výpočtu vo WebAssembly. Čítanie zvolených súborov a odovzdávanie výstupov riadi pracovné vlákno prehliadača |
| [web/panel](../web/panel) | Samostatný modul pre formuláre, navigáciu a mapové príkazy |
| [web/src](../web/src) | Prehliadačová časť v TypeScripte, Preacte, CSS a JavaScripte. Ovláda HTML, plátno, výber súborov, sťahovanie, aktualizáciu a režim offline |
| [scripts/freemap](../scripts/freemap), [scripts/wasm_link](../scripts/wasm_link), [web/bench/native](../web/bench/native) | Príprava mapy, pripojenie matematickej knižnice a porovnanie výkonu |

Vstupné nastavenia sú v [Config](../blood/src/application.blood). [Postup kontroly](../blood/src/session.blood) je spoločný pre desktop a web. Pred spracovaním sa overia kombinácie súborov, zvolené stĺpce, filtre a parametre. Problém sa vráti s vysvetlením a podľa možnosti aj s označením vstupu. Výpočet vytvorí súhrn, výstupy a v interaktívnom režime aj mapové vrstvy. Príkazový riadok nepotrebuje vykresľovať mapu.

Skontrolované údaje je možné v tej istej úlohe použiť raz. Vstupy musia mať nezmenenú verziu a musí súhlasiť [nastavenie kontroly](../blood/src/inspection.blood). Ak sa pri pomocnej sieti zmenilo rozhodovanie o víťazoch, príprava sa zopakuje. Pripravené merania sa nezapisujú do vyrovnávacej pamäte webu. Tá obsahuje verejné súbory aplikácie a mapový podklad.

## Zostavenie

Z koreňového priečinka spustite nasledujúce príkazy. Potrebujete Git, Python 3.9 alebo novší, kompilátor Blood 0.0.28 a systémové nástroje na zostavovanie. Na Macu použite nástroje Xcode Command Line Tools. Pre Windows x64 sú potrebné LLVM, `clang`, `llvm-rc` a `lld-link`. Príklady nižšie používajú shell na Macu. Postup pre PowerShell obsahujú [príprava nástrojov](../.github/actions/blood/action.yml) a [zostavenie Windows](../.github/actions/windows/action.yml).

```sh
python3 scripts/setup_blood.py
export PATH="$PWD/target/toolchain/local/bin:$PATH"
export BLOOD_TOOLCHAIN=local BLOOD_OFFLINE=1
blood --version
blood check --frozen --offline
python3 scripts/build.py desktop
```

[Príprava](../scripts/setup_blood.py) kontroluje SHA-256 archívu, verziu nástroja a závislosti podľa `package.lock`. Pre web spustite `python3 scripts/setup_blood.py --web`. Potrebuje tiež Node.js 24 alebo novší, npm a LLVM 21 s LLD. Ak treba, nastavte `LLVM_BIN` na cestu k nástrojom alebo `BLOOD_WASM_LD` na príkaz `wasm-ld`. Z archívu `wasi-sysroot-27.0.tar.gz` sa do modulu pre výpočet pripájajú iba potrebné matematické funkcie. Prehliadač nevyžaduje súborový systém WASI.

Pre prácu bez internetu pripravte balíky Bloodu, npm a príslušné prehliadače vopred. Voľby `--archive` a `--sysroot` prijímajú cesty k už stiahnutým oficiálnym archívom. Opakovanú prípravu bez pripojenia spustíte s `--offline`. [Zostavovací skript](../scripts/build.py) pracuje s uzamknutými závislosťami bez siete.

| Príkaz po `python3 scripts/build.py` | Čo dostanete |
|---|---|
| `native` | Dávkový program v `target/release` |
| `desktop` | Natívnu aplikáciu a dávkový program s príslušnými zdrojmi pre macOS alebo Windows |
| `panel` | Modul pre rozhranie v `web/.cache` |
| `wasm` | Oba webové moduly v `web/.cache` |
| `all` | Dávkový program, na Macu a vo Windows aj desktop, a oba webové moduly |
| `freemap` | Pomocný program na prípravu mapy. Hotový podklad je súčasťou repozitára |
| `bench` | `compare_web` na meranie rovnakých úloh ako na webe |

Na vytvorenie celej statickej stránky použite [postup pre web](web.md#zostavenie-a-testy). [Balíky a vydanie](desktop.md#balíky-a-vydanie) opisujú podpis a kontroly spustiteľných súborov.

## Kontrola funkcií

Zostavte desktop alebo CLI aj web. Kontroly nižšie sú pre macOS a Linux. Vo Windows použite [postup pre PowerShell](desktop.md#spustenie-kontrol). Pre úplnú skúšku natívneho rozhrania nastavte [priečinky pre vygenerované dáta, výstupy a snímky](desktop.md#spustenie-kontrol). Pri testoch používajúcich skutočný prehliadač je potrebný systémový Chrome alebo príslušná inštalácia Playwrightu.

```sh
blood lint
blood test --frozen --offline --release
python3 -m unittest discover -s scripts -p 'test_*.py'
python3 tests/replay.py --web
python3 scripts/audit_coverage.py
python3 scripts/audit_zone_outputs.py
python3 scripts/audit_exports.py --generated 100 --tracks 50
npm --prefix web run check
npm --prefix web test
MEASURE_CHANNEL=chrome MEASURE_TEST_OFFLINE=full npm --prefix web run test:browser
MEASURE_BROWSER=firefox npm --prefix web run test:browser
MEASURE_BROWSER=webkit npm --prefix web run test:browser
```

- [Opakovanie prípadov](../tests/replay.py) porovnáva súhrny, CSV, zošity a odmietnuté vstupy s očakávaným správaním. Prepínač `--web` zahŕňa aj volania pracovného vlákna, vrstvy mapy, podrobnosti a exporty.
- [Nezávislé prepočty](desktop.md#nezávislá-kontrola-exportov) kontrolujú obsah výstupov bez použitia pôvodného programu.
- [Skúšky v prehliadači](../web/tests/browser.mjs) prechádzajú ovládanie, tlač, prácu offline a aktualizácie vo viacerých kartách. Pri zmene verzie sa testuje aj návrat do navštívenej oblasti bez nového sťahovania. Plná skúška offline mapy vyžaduje vyše 250 MB dočasného úložiska. Premenná `MEASURE_PREVIOUS_BUILD` môže ukazovať na úplný adresár `dist` staršej verzie.

### Porovnanie s predchádzajúcou zostavou

Na testy prechodu slúži [posledná kombinovaná verzia](https://github.com/ggxc3/100mscript/commit/7cf4b6f331ebfd031f4a29d754cea0eca46ebd84). Samostatná kontrola formulárov, navigácie a mapy používa tiež [staršie webové zdroje](https://github.com/ggxc3/100mscript/commit/23f5d1121903ea598480834ba9e13c6beea3ea83) načítané priamo cez Git. Pri plytkej pracovnej kópii treba mať tieto revízie dostupné v histórii.

Pripravte oddelený priečinok s referenčnou verziou zostavenou podľa jej vlastného návodu. Musí obsahovať jej `measure` a `compare_web` v režime release a statickú stránku v `web/dist`. [Uloženie referencie](../scripts/blood_reference.py) overí názvy, zapíše revíziu a kontrolné súčty a skopíruje iba potrebné súbory do nového adresára. Starší program sa nepripája k novej zostave. Testy dokumentov a snímok vyžadujú Python s balíkmi Pillow, openpyxl a pypdf.

```sh
export OLD="/cesta/k/referencnej-kopii"
export MEASURE_BASELINE="$PWD/target/reference"
python3 scripts/blood_reference.py --source "$OLD" --output "$MEASURE_BASELINE"
python3 scripts/build.py bench
python3 scripts/blood_parity.py --drives
npm --prefix web run test:blood
python3 scripts/blood_screens.py --legacy "$OLD/web/dist"
```

Pri kontrole snímok sa používa rovnaké rozlíšenie, obmedzený pohyb a softvérové vykresľovanie. Voľba `--legacy` zohľadňuje odlišné označenie chyby a pôvodný spôsob aktualizácie. Súbory CSV sa porovnávajú po bajtoch. Pri XLSX sa overuje najmä obsah listov, poradie, bunky, typy, vzorce a spojené oblasti, pretože rovnaký zošit môže mať rôzne zabalenie. Pri PDF sa skontrolujú strany a mapové obrázky.

## Zopakovanie benchmarkov

Po príprave referencie spustite meranie na rovnakom počítači, bez ďalšej náročnej úlohy na pozadí. Každý test zahrieva obe zostavy a potom strieda ich poradie. Uvedené príkazy používajú sedem meraných opakovaní. Hodnoty `MEASURE_ROWS` a `MEASURE_FIXES` sú počty riadkov na súbor a počet polôh pre syntetický vstup.

```sh
mkdir -p target/benchmarks
export MEASURE_CHANNEL=chrome MEASURE_RULES=none MEASURE_RUNS=7
export MEASURE_ROWS=250000 MEASURE_FIXES=50000
MEASURE_BENCH_OUT=target/benchmarks/none.json node web/bench/blood.mjs
MEASURE_RULES=synthetic MEASURE_BENCH_OUT=target/benchmarks/rules.json node web/bench/blood.mjs
MEASURE_ROWS=1000000 MEASURE_FIXES=250000 MEASURE_BENCH_OUT=target/benchmarks/million.json node web/bench/blood.mjs --core --verify-rounding
MEASURE_ROWS=150000 MEASURE_BENCH_OUT=target/benchmarks/map.json node web/bench/blood-ui.mjs
MEASURE_ROWS=150000 node web/bench/map-cache.mjs
unset MEASURE_CHANNEL
MEASURE_BROWSER=firefox MEASURE_BENCH_OUT=target/benchmarks/firefox.json node web/bench/blood.mjs --core
MEASURE_BROWSER=webkit MEASURE_BENCH_OUT=target/benchmarks/webkit.json node web/bench/blood.mjs --core
python3 web/bench/verify.py
```

Na každej platforme musí výsledok súhlasiť s referenciou aj pri zahrievaní. [Kontrola zaokrúhľovania](../web/bench/platform.mjs) pri dlhých trasách dovoľuje medzi platformami rozdiel jednej jednotky posledného desatinného miesta súradnice len vtedy, ak sa presne ten istý rozdiel zopakoval na pôvodných programoch. Odchýlky, súradnice syntetického vstupu a kontrolné súčty sú súčasťou lokálneho záznamu. Zmena hodnotenia operátora, iných stĺpcov alebo obsahu CSV na rovnakej platforme znamená zlyhanie.

### Vlastná jazda na tomto počítači

Režim `--drive` spúšťajte len s vlastnými lokálnymi súbormi. Môžete zadať SQC s oboma skenermi, dvojicu CSV alebo oboje. Na [kontrolu poradia a hodnôt exportovaných z ROMES](sqc.md#overenie-ďalšieho-meracieho-profilu) je potrebná celá trojica z rovnakej jazdy.

```sh
export SQC_SOURCE="/cesta/meranie.sqc"
export SQC_LTE_CSV="/cesta/lte.csv"
export SQC_NR_CSV="/cesta/nr.csv"
blood test --frozen --offline --release -k "ROMES ordered export comparison"
MEASURE_CHANNEL=chrome MEASURE_RULES=none MEASURE_RUNS=7 node web/bench/blood.mjs --drive
python3 web/bench/verify.py target/blood-drive.json
```

[Ovládač merania](../web/bench/drive.mjs) používa dočasné názvy. Web sa spustí na lokálnom serveri a prehliadač dostane vstupy cez výber súborov. Pre každý vstup samostatne sa overia obe verzie. CSV a SQC môžu mať odlišné diagnostické stĺpce. Správa o čase a pamäti v `target/blood-drive.json` neobsahuje názvy vstupov, odtlačky exportov, súradnice ani údaje operátorov. Pre nový beh zvoľte v `MEASURE_BENCH_OUT` nový súbor. Ak sú v `data/` pôvodné miestne testovacie nahrávky, môžete zopakovať aj `python3 scripts/blood_parity.py --drives --real`. Všetky súkromné vstupy, výstupy aj prehľady uchovajte mimo Gitu.

### Kontrola uložených časov

[Kontrolný skript](../web/bench/verify.py) bez parametrov očakáva celú sadu v `target/benchmarks`. Pre čiastočné overenie zadajte cesty k jednotlivým súborom JSON. Skript prepočíta mediány, skontroluje počty behov a zhodu výstupov. Pri celej sade overí aj totožnosť zostáv.

Údaje pre [porovnanie po prepise](vykon-blood.md) sú priamo v tomto repozitári. Na ich kontrolu stačí Python bez ďalších balíkov. Prvý príkaz prepočíta šesť základných správ. Druhý overí aj porovnanie s pôvodnou verziou, opakované čítanie dát a obidva testy ukladania mapy.

```sh
python3 web/bench/verify.py --directory docs/benchmarks
python3 web/bench/verify.py --directory docs/benchmarks --extended
```

Pri opakovaní rozšíreného testu použite predchádzajúce hodnoty `MEASURE_ROWS`, `MEASURE_FIXES`, `MEASURE_RUNS`, `MEASURE_CHANNEL` a `MEASURE_RULES`. Pre `pure-none.json` a `pure-rules.json` zmeňte iba cestu k referencii na zostavu `23f5d11`. Potom opäť nastavte referenciu `7cf4b6f`. Príkazy na zvyšné tri súbory používajú Chrome na lokálnom serveri.

```sh
MEASURE_BENCH_OUT=target/benchmarks/reparse.json node web/bench/blood.mjs --core --reparse
MEASURE_ROWS=150000 MAP_DIAG=target/benchmarks/pixels MEASURE_TEST_BUILD="$OLD/web/dist" node web/bench/map-cache.mjs >target/benchmarks/cache-previous.json
MEASURE_ROWS=150000 node web/bench/map-cache.mjs >target/benchmarks/cache.json
python3 web/bench/verify.py --extended
```

Premenná `MAP_DIAG` uloží lokálne aj snímky plátna pôvodného webu, ktorý môže pri ďalšom otvorení vykresliť o niečo inak okraje čiar. V novej verzii sa bez tejto voľby overuje aj presná zhoda všetkých pixelov medzi otvoreniami.
