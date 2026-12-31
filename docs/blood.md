# Výpočtové jadro 100mscriptu

Desktop, CLI aj web používajú rovnaké výpočty v Bloode a Ruste. Vstupy a výsledky zostávajú na počítači používateľa. Pravidlá sietí sa načítajú výlučne z vybraných TXT. Staré priečinky s pravidlami sa neprehľadávajú.

## Čo sa spúšťa

| Oblasť | Kód v Bloode | Čo robí zvyšok aplikácie |
|---|---|---|
| Vstupy | [CSV](../blood/src/input.blood), [stĺpce](../blood/src/columns.blood), [pravidlá TXT](../blood/src/filter_syntax.blood), [SQC a správy ROMES](../blood/src/sqc.blood) | Rust otvára súbory a ZIP, spravuje dávky a časové pásma |
| Spracovanie | [Plán úlohy](../blood/src/job.blood), [rádio a NSA](../blood/src/radio.blood), [čas](../blood/src/timing.blood), [trasa](../blood/src/route.blood), [priestor](../blood/src/geometry.blood), [pokrytie](../blood/src/coverage.blood), [frekvencie a pôvodné zóny](../blood/src/legacy.blood) | Rust spravuje úlohy, pamäť, zrušenie výpočtu a prístup ku knižniciam vrátane GeographicLib |
| Výsledky | [Zápis CSV](../blood/src/csv_output.blood), [podklady pre bunky Excelu](../blood/src/workbook.blood), [rozvrhnutie PDF](../blood/src/report_layout.blood) | Knižnice v Ruste čítajú a zapisujú zošit, vykreslia PDF a uložia súbory vrátane obnovy pri zlyhaní |
| Mapa a ovládanie | [Zdieľané kroky sprievodcu](../blood/workflow/src/navigation.blood), [Freemap](../blood/cartography/src/atlas.blood), [desktopová mapa](../blood/src/map.blood), [webové formuláre a mapa](../web/panel/src) | GPUI na desktope, Preact a Canvas na webe vykresľujú obrazovky, obsluhujú udalosti a systémové dialógy |

Ide o **hybridný prepis**. Obe zostavy používajú rovnaké ovládanie, balíky mapy, grafické prostredie a knižnice dokumentov. V hostiteľskom kóde zostali aj časti organizácie výpočtov, skladanie údajov pre rozhranie a niektoré validácie. Zmena času zahŕňa rozdiely v algoritmoch, ukladaní dát, dávkovaní, volaniach medzi jazykmi a optimalizácii kompilátorom. Nepopisuje všeobecný rozdiel rýchlosti jazykov.

### Ako sa kód pripája

- [Generátor](../blood/build.py) načíta deklarácie exportov, vytvorí obálky pre Rust a kontroluje veľkosti, zarovnania a pozície polí. Pri natívnej knižnici porovná podpisy s hlavičkou kompilátora. Volanie si požičiava pole na dobu spracovania. [Rozpracované dávky](../src/blood.rs) sa uvoľňujú na vlákne, na ktorom vznikli.
- Na Macu a Linuxe sa pripája statická knižnica. Pri zostavení pre Windows x64 sa [objekty COFF](../blood/windows.rs) zbalia do knižnice pred posledným krokom spájania. Pri používaní aplikácie sa kompilátor nespúšťa.
- Vo výpočtovom vlákne webu je jeden modul WASM so spoločnou pamäťou. Pre túto kombináciu generátor spracuje výstup LLVM IR z Bloodu a prepojí ho s knižnicou WASI. Vylúči pomocný vstupný bod a druhú implementáciu správy pamäte. Je to úprava viazaná na konkrétnu verziu kompilátora.
- Webové rozhranie obsahuje aj samostatný [modul Bloodu](../web/build/panel.mjs) pre lokálne operácie s formulármi, mapou a navigáciou. Je zabalený v `app.js` a nepotrebuje ďalšiu sieťovú službu. Súkromné merania zostávajú lokálne.

## Zostavenie

Z koreňa repozitára použite Rust podľa `rust-toolchain`, Python 3.9 alebo novší a [Blood 0.0.28](https://github.com/anomalyco/blood/releases/tag/v0.0.28). Verzia je pevná kvôli generovaniu rozhrania knižnice a prepojeniu s WASI. Web navyše vyžaduje Node.js 24 alebo novší s npm a LLVM 21.

| Cieľ | Príprava vývojového prostredia |
|---|---|
| macOS na Apple Silicon | Xcode Command Line Tools. Pre web nastavte `LLVM_BIN` na `/opt/homebrew/opt/llvm@21/bin`, ak LLVM 21 nemáte na PATH. |
| Windows x64 | MSVC, Windows SDK s `fxc.exe` a LLVM s nástrojmi `clang`, `lld-link`, `llvm-ar`, `llvm-nm` a `llvm-objcopy`. V PowerShelli použite `python scripts/setup_blood.py` a `$env:LLVM_BIN = "$env:ProgramFiles\LLVM\bin"`. |
| Linux x64 alebo arm64 | Clang, pre web LLVM 21 vrátane nástrojov `llvm-link`, `opt` a `llc`. [Príprava zostavy v CI](../.github/actions/blood/action.yml) používa Ubuntu 24.04. |

[Skript](../scripts/setup_blood.py) kontroluje SHA-256, inštaluje lokálne do `target/toolchain/local` a pri opakovanom spustení skontroluje verziu. S prepínačom `--archive cesta` prijme aj vopred stiahnutý oficiálny archív. Zostavenie zo zdrojových kódov bez internetu vyžaduje aj lokálne závislosti Rustu a npm. Cargo a web hľadajú kompilátor v premennej `BLOOD`, potom v lokálnej inštalácii a nakoniec na PATH.

```sh
python3 scripts/setup_blood.py
export PATH="$PWD/target/toolchain/local/bin:$PATH"
export BLOOD_TOOLCHAIN=local
blood --version
cargo build --locked --release --bins
rustup target add wasm32-wasip1
npm --prefix web ci --ignore-scripts --no-audit --no-fund
npm --prefix web run build
```

[Balíky a vydanie](rust-gpui.md#balíky-a-vydanie) opisujú podpisovanie a kontrolu ZIP. Pri publikovaní webu sa použije len čistý adresár `web/dist`. Webové testy a merania výkonu doň nevstupujú.

## Kontrola funkcií

Na porovnanie slúži [posledná verzia pred prepisom](https://github.com/ggxc3/100mscript/commit/23f5d1121903ea598480834ba9e13c6beea3ea83) s vlastnými TXT. Identifikátor je uložený v [blood_reference.txt](../scripts/blood_reference.txt). Pri plytkej kópii si najprv stiahnite tento commit. Skript `blood_reference.py` ho načíta cez `git archive`, zostaví v samostatnom priečinku a uloží do `target/baseline`. Pracovné súbory ostanú bez zmeny.

```sh
blood check --offline
blood lint
python3 scripts/blood_reference.py
cargo build --locked --release --no-default-features --example compare_web --bin measure
blood test --release --offline
cargo test --locked --all-features --all-targets
cargo build --locked --no-default-features --bin measure
python3 scripts/blood_parity.py --drives
python3 scripts/audit_coverage.py
python3 scripts/audit_zone_outputs.py
python3 scripts/audit_exports.py --generated 40 --tracks 60
npm --prefix web run check
npm --prefix web test
npm --prefix web run test:blood
MEASURE_CHANNEL=chrome MEASURE_TEST_OFFLINE=full npm --prefix web run test:browser
MEASURE_BROWSER=firefox npm --prefix web run test:browser
MEASURE_BROWSER=webkit npm --prefix web run test:browser
python3 scripts/blood_screens.py
```

Prehliadačové testy vyžadujú lokálny Chrome a prehliadače Firefox a WebKit pre Playwright. Plná skúška offline mapy uloží vyše 250 MB do dočasného profilu. Pri ďalšom overovaní pamäte možno samostatne spustiť `blood test --release --offline` s každou z volieb `--guard`, `--asan` a `--ubsan`.

Bežné testy vynechávajú dve skúšky so súkromnými vstupmi. Ak má pracovná kópia v `data/real_test` a `data/2100` pôvodné testovacie CSV, mapu overí príkaz `cargo test --locked --test regression local_desktop_map_matches_real_exports -- --ignored --nocapture`. Test očakáva konkrétne meranie vrátane počtu riadkov. Druhú skúšku možno zopakovať s [vlastnou jazdou](#vlastná-jazda-na-tomto-počítači).

Skript `blood_screens.py` zostaví pôvodné rozhranie z Gitu a používa rovnakú sadu testovacích úkonov s oboma aplikáciami v Chrome. Pri porovnávaní snímok používa softvérové vykresľovanie a obmedzenie pohybu, aby sa vyhladzovanie okrajov a prechody farieb tlačidiel dali porovnať po jednotlivých pixeloch. Porovnáva aj uložené súbory vrátane obsahu zošitov po rozbalení. Bežné skúšky prehliadačov a merania výkonu ponechávajú predvolené vykresľovanie prehliadača.

Na Macu sa dá s nainštalovaným Zig, LLVM 21 a cieľom `x86_64-pc-windows-gnu` otestovať aj zostava pre Windows. Postup používa lokálny preklad a voliteľný samostatný profil Wine. `MEASURE_WINE` má ukazovať na spustiteľný program `wine`.

```sh
python3 scripts/blood_reference.py --windows
python3 scripts/cross_windows.py
MEASURE_WINE="$(command -v wine)" python3 scripts/smoke_package.py --windows
MEASURE_WINE="$(command -v wine)" python3 scripts/blood_parity.py --drives
```

## Zopakovanie benchmarkov

Merania bežia postupne. Voľba `MEASURE_RULES=synthetic` vytvorí v dočasnom priečinku dve testovacie pravidlá a výslovne ich priloží k obom úlohám. Počas nich nespúšťajte ďalšie zostavenie alebo záťažový test. Skript v režime `--native` nepotrebuje prehliadač. Pri porovnávaní výpočtov v Chrome sa web spúšťa na lokálnom porte s oddeleným profilom.

```sh
mkdir -p target/benchmarks
python3 web/bench/kernels/compare.py
export MEASURE_CHANNEL=chrome MEASURE_RULES=none
MEASURE_RUNS=8 MEASURE_ROWS=500000 MEASURE_FIXES=100000 MEASURE_BENCH_OUT=target/benchmarks/million.json node web/bench/blood.mjs --core --verify-rounding
export MEASURE_RUNS=12 MEASURE_ROWS=250000 MEASURE_FIXES=50000
MEASURE_BENCH_OUT=target/benchmarks/none.json node web/bench/blood.mjs
MEASURE_RULES=synthetic MEASURE_BENCH_OUT=target/benchmarks/rules.json node web/bench/blood.mjs
MEASURE_RUNS=16 MEASURE_BENCH_OUT=target/benchmarks/map.json node web/bench/blood-ui.mjs
unset MEASURE_CHANNEL
MEASURE_RUNS=6 MEASURE_BROWSER=firefox MEASURE_BENCH_OUT=target/benchmarks/firefox.json node web/bench/blood.mjs --core
MEASURE_RUNS=6 MEASURE_BROWSER=webkit MEASURE_BENCH_OUT=target/benchmarks/webkit.json node web/bench/blood.mjs --core
```

Pri každom behu sa porovná obsah každého výstupu s pôvodnou verziou na tej istej platforme. Zhoda musí byť presná aj v zahrievacom behu. Predvolene sa navyše kontroluje zhodnosť medzi platformami.

Pre trasu s miliónom riadkov je výslovne zapnuté [overenie zaokrúhľovania medzi platformami](../web/bench/platform.mjs). Ak sa kontrolné súčty zón Macu a webu líšia, program znovu vytvorí oba exporty z pôvodnej verzie a skontroluje ich oproti nameraným súčtom. Povolí iba rozdiel o jednu jednotku poslednej vytlačenej desatinnej číslice v súradnici. Zapíše každú odchýlku, oba súčty a hodnoty do JSON. Odlišné výsledky operátorov, rozdiel v štatistikách či zmena jediného bajtu pri porovnaní pôvodnej a aktuálnej verzie na rovnakej platforme spôsobia zlyhanie.

### Vlastná jazda na tomto počítači

Pri lokálnej kópii všetkých pôvodných meraní v `data/` príkaz `python3 scripts/blood_parity.py --drives --real` porovná aj súhrny a obsah oboch CSV pri 19 scenároch. Porovnáva sa s pôvodnou verziou bez predvolených TXT. Vstupy ostávajú na disku, výstupy vznikajú iba v dočasnom priečinku.

Režim `--drive` zapínajte len pre vlastné vybrané vstupy. Dá sa použiť samostatné SQC s oboma skenermi, dvojica zodpovedajúcich CSV alebo oboje. Premenné sú rovnaké ako pri [teste ROMES](sqc.md#overenie-ďalšieho-meracieho-profilu). Používa sa 5G NSA a vyhodnotenie frekvencií LTE + 5G bez TXT, so 100 m úsekmi.

```sh
export SQC_SOURCE="/cesta/meranie.sqc"
export SQC_LTE_CSV="/cesta/lte.csv"
export SQC_NR_CSV="/cesta/nr.csv"
cargo test --locked --no-default-features --lib compare_romes_exports -- --ignored --nocapture
MEASURE_CHANNEL=chrome MEASURE_RULES=none MEASURE_RUNS=8 node web/bench/blood.mjs --drive
python3 web/bench/verify.py target/blood-drive.json
```

Príkaz `compare_romes_exports` vyžaduje všetky tri súbory tej istej jazdy. Vynechajte ho, keď overujete len jeden formát. Pri meraní skryje [ovládač](../web/bench/drive.mjs) cesty za dočasnými názvami. Server sprístupní iba súbory zostaveného webu na tomto počítači. Súkromné merania dostane prehliadač priamo cez výber súborov. Pre každé spracovanie sa porovná zhodnosť oboch verzií pri použití rovnakého vstupu. Výstupy SQC a CSV sa môžu navzájom líšiť napríklad množinou diagnostických stĺpcov.

Súbor `target/blood-drive.json` obsahuje časy, spotrebu pamäte, verzie zostáv a výsledok kontroly. Neukladá názvy vstupných súborov, kontrolné súčty exportov, súradnice ani údaje operátorov. Pri opakovaní nastavte `MEASURE_BENCH_OUT` na novú voľnú cestu v `target`. Režim `--drive` existujúci súbor neprepíše.

### Kontrola uložených časov

```sh
python3 web/bench/verify.py
python3 web/bench/verify.py target/benchmarks/none.json target/benchmarks/rules.json
```

Prvý príkaz prepočíta výsledky kompletnej sady v `target/benchmarks`. Druhý overí iba zvolené súbory. Kontrolujú sa mediány, počty behov, výstupy a pri celej sade aj rovnaké zostavy. Pri porovnávaní súkromných jázd ponechajte súbory v lokálnom `target`.
