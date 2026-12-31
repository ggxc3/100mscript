# Desktop · Blood, Rust a GPUI

[Spustenie](../README.md) · [Pokrytie](pokrytie.md) · [Pôvodné režimy](spracovanie.md) · [Ukážky](../examples/AKO_ZACAT.txt)

## Štruktúra

Vstupné body `src/main.rs` a `src/cli.rs` používajú rovnakú knižnicu `measurements`. Výpočty, transformácie aj súbory sú lokálne. Cargo cez `build.rs` zostaví aj výpočtovú knižnicu. Pred prvou zostavou priprav [Blood 0.0.28 a Python](blood.md#zostavenie).

| Časť | Zodpovednosť |
|---|---|
| `blood/src/` | Spracovanie CSV a SQC, filtre, LTE a 5G, zóny, výpočty pokrytia a príprava exportov |
| `blood/workflow`, `blood/cartography` | Kroky sprievodcu a mapa zdieľané s webom |
| `blood/build.py`, `blood/windows.rs`, `src/blood.rs` | Preklad knižnice, kontrola typov rozhrania medzi jazykmi a synchronizácia prístupu k dátam |
| `src/config.rs`, `src/lib.rs`, `src/job.rs` | Konfigurácia, kontroly pred spustením, riadenie spracovania, výsledky |
| `src/input.rs`, `src/encoding.rs`, `src/record.rs` | Náhľad hlavičky, kódovania, čítanie po blokoch a mapovanie schém |
| `src/sqc/` | [Priamy import ROMES SQC](sqc.md), čítanie RSCMD, poloha a čas, LTE a 5G NR v spoločnej schéme meraní |
| `src/filters.rs`, `src/mobile.rs` | TXT pravidlá, párovanie 5G NR a NSA LTE |
| `src/timing.rs`, `src/projection.rs`, `src/route.rs` | Časové pásmo a výrezy, prevody súradníc, spoločná geometria trás |
| `src/standard.rs`, `src/frequency.rs` | Pôvodné zóny, frekvencie a kontrola BW |
| `src/coverage/radio.rs`, `grid.rs`, `geometry.rs` | Mapovanie signálov, kontrola vzoriek, UTM 34N, trasy a geodetická vzdialenosť na stanovišti |
| `src/coverage/aggregate.rs`, `output.rs`, `workbook.rs` | Výber signálu, podmienky NSA, podiely pokrytia, CSV a kópia šablóny XLSX |
| `src/review.rs`, `src/desktop/review.rs` | Kontrola bez zápisu, príklady chybných riadkov, porovnanie verzií vstupov a oprava pravidiel |
| `src/export.rs` | Rozpracovaný výsledok, kontrola kolízií, dočasné súbory a obnova pri neúspešnom nahradení výstupov |
| `src/desktop/render.rs`, `pages.rs`, `rules.rs`, `settings.rs`, `results.rs` | Päť krokov sprievodcu, výber súborov, výklad podmienok z TXT, prahy a porovnanie sietí |
| `src/desktop/welcome.rs`, `protocol.rs` | Samostatný výber mapy s CSV a dvoch protokolov XLSX. Zoznam povinných podkladov, kontrola rolí súborov a párovanie 5G s LTE. |
| `src/desktop/preset.rs` | Jedna voliteľná sada číselných parametrov v používateľskom priečinku. Zápis až na vyžiadanie do `100mscript/parametre-v1.json` pod `%LOCALAPPDATA%` alebo `~/Library/Application Support`. Neobsahuje konfiguráciu vstupov ani výsledky. |
| `src/observations.rs`, `src/overview.rs` | Čítanie GPS bodov po riadkoch a výsledkové vrstvy zo skutočných rozhodnutí pri exporte |
| `src/desktop/map.rs`, `src/desktop/map/` | [Mapa](mapa.md), ovládanie, náhľad mriežky, tunely, výber času a podrobnosti bodov |
| `src/desktop/map/basemap.rs`, `src/desktop/map/basemap/` | Freemap Slovensko bez internetu. Podklad v S-JTSK sa kreslí po dlaždiciach pod meraniami, hranicami zón a výberom času. |
| `assets/freemap/`, `scripts/freemap/` | Archívy so vektorovými prvkami a reliéfom, generátor z exportu Freemap V5 Slovensko. [Obnova mapy](mapa.md#obnova-podkladu-pre-vývojára). |
| `assets/tunely.json`, `scripts/build_tunnels.py` | Samostatné línie tunelov z OSM pre výber prejazdu pri oboch portáloch. |
| `src/desktop` | Natívne rozhranie GPUI cez `gpui-kit`, dialógy `rfd`, asynchrónny náhľad a spracovanie |
| `assets` | Zdrojová ikona, ikony pre macOS a Windows a kresba pre úvodnú obrazovku |
| `tests`, `src/desktop/tests.rs` | Regresné scenáre verejného API, CLI a virtuálne okná GPUI |

Väčšina riadkov zariadení má desiatky stĺpcov. Krátke záznamy sa ukladajú do jediného reťazca s 16-bitovými hranicami polí. Pri dlhých riadkoch sa automaticky použije širšia reprezentácia. Frekvenčný režim ponecháva každému súboru jeho schému. Zjednotenie stĺpcov pri zápise potrebuje len pre vybrané merania. Čas a GPS sa prepočítavajú paralelne cez Rayon pri zachovaní vstupného poradia.

## Priebežná kontrola

```sh
blood check --offline
blood lint
blood test --release --offline
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --no-default-features
python3 -m unittest discover -s scripts -p 'test_*.py'
```

`--all-features` zapne aj `ui-tests`. Samostatne sa spustia cez `cargo test --locked --features ui-tests --bin 100mscript`. Testy vykreslia komponenty vo virtuálnych oknách GPUI. Používajú identifikátory skutočných tlačidiel, vstupov a prepínačov. Overujú rozloženie a stav prvkov, stlačenia klávesov, načítanie, výpočet v pozadí, hotové CSV aj čísla v prehľade. Neotvárajú systémové dialógy a nemenia používateľskú schránku. Produkčný balík sa zostavuje s predvolenými funkciami.

### Kontrola exportov bez súkromných dát

Po zostavení CLI sa dajú spustiť aj nezávislé kontroly v Pythone 3.9 alebo novšom. Používajú iba štandardnú knižnicu. Vstupy aj výstupy syntetických scenárov vznikajú v dočasnom priečinku.

```sh
cargo build --release --locked --no-default-features --bin measure
python3 scripts/audit_coverage.py
python3 scripts/audit_zone_outputs.py
python3 scripts/audit_exports.py
```

- [Kontrola pokrytia](../scripts/audit_coverage.py) nezávisle prepočíta 63 scenárov GSM, LTE, 5G SA a NSA cez `Decimal`. V exportoch CSV a súhrne JSON porovná víťazné skupiny, chýbajúce siete, korekcie, potvrdenie NSA a podiely zón a obyvateľov. V ďalších 63 exportoch skontroluje aj zjednotenie vyhovujúcich miest, rozpis troch obcí a výber stĺpcov. Používa syntetickú mriežku s kontrolnými polohami vrátane západu Slovenska.
- [Regresné testy Pokrytia](../tests/common/coverage.rs) zahŕňajú aj opačné prejazdy posunuté o 20 m, vzdialené samostatné trasy a rozdelené záznamy. [Testy okna GPUI](../src/desktop/tests.rs) overujú spracovanie, výber úsekov a výrezov z mapy, vzdialenosť od začiatku každej trasy a vyplnenie Excelu.
- [Kontrola zón](../scripts/audit_zone_outputs.py) počíta očakávané priemery a poradie skupín zo zlomkov pre 96 stanovíšť. V 48 nastaveniach LTE a 5G so SINR aj bez neho kontroluje 13 872 víťazných skupín, 12 456 doplnených riadkov a 264 štatistík operátorov. Overí aj pôvodné čísla riadkov a rôzne zápisy čísla kanála, PCI, MCC a MNC.
- [Kontrola exportov](../scripts/audit_exports.py) preverí presné hranice pásiem a susedné reprezentovateľné čísla. V dočasnom priečinku vytvorí syntetické pravidlá pre 69 hraníc a 4 968 riadkov. Do aplikácie sa tieto súbory nepridávajú. Očakávanú zhodu operátora počíta z TXT samostatne pomocou `Decimal`.
- Prepínač `--generated N` nastavuje počet dvojíc náhodne vytvorených trás s pevným počiatočným stavom generátora. Pre každú dvojicu sa skontrolujú dva režimy spracovania a tri geometrie. Predvolených 20 dvojíc dáva 120 dvojíc exportov. Kontrola odvodzuje počty v súhrne JSON z uložených CSV.
- Prepínač `--tracks N` preverí zarovnanie prekrývajúcich sa trás vrátane rôznych smerov, výpadkov GPS a výrezov. Pri obrátení poradia súborov porovná výsledky vrátane pôvodu meraní. Polohu `segment_0` kontroluje voči koncovým bodom zdrojových trás. Predvolených 15 trás znamená 60 dvojíc exportov.

### Úplná lokálna skúška

Lokálne merania v `data/` nie sú súčasťou distribúcie ani testov CI. Spúšťaj iba voľby, ku ktorým máš pôvodné vstupy. Skripty ukladajú exporty mimo vstupných priečinkov.

```sh
python3 scripts/audit_exports.py --generated 150 --tracks 60 --real --split --bandwidth
cargo test --locked --release --test regression local_desktop_map_matches_real_exports -- --ignored --nocapture
```

| Voľba | Čo sa overuje |
|---|---|
| `--real` | Počty zón a riadkov pri 19 scenároch vrátane meraní D1, železníc, NSA LTE a chýbajúcich GPS bodov. Vstupy sú vo funkcii `real_cases`. |
| `--split` | Rozdelenie dvoch CSV z `data/2100` do 11 častí po 100 000 riadkoch. V oboch prípadoch ostane 678 520 platných meraní. |
| `--bandwidth` | Sedem nastavení filtrov a BW v troch geometriách nad `data/2100`. [Nezávislá kontrola](../scripts/audit_frequency_outputs.py) preverí 42 CSV, 74 060 riadkov, 222 180 bodov vo výstupoch a 14 254 674 kontrol na vstupných meraniach vrátane 105 403 opráv MNC. |
| Test mapy | Nad `data/real_test/LTE_D1.csv` a `data/2100` porovná zobrazené polohy, signál a súhrny s 4 955 riadkami zón a 3 072 riadkami frekvencií bez nahratých filtrov. |

**Spájanie trás** sa skúša aj na štyroch častiach jednej cesty v `data/new_bad_merge`. Križovatka sama osebe nesmie zjednotiť dve odlišné cesty. Pri úsekoch po 100 m je výsledkom 1 847 obsadených úsekov a 1 852 riadkov LTE, pri 5G je to 1 877 úsekov a 7 387 riadkov. Syntetické testy geometrie v [route.rs](../src/route.rs) preverujú aj uzavretý okruh v 24 poradiach súborov.

**Rozdelenie jedného merania vo Frekvenciách** môže zmeniť polohu hraníc úsekov, keďže každý vstup je samostatnou trasou. Na kontrolnej sade je v oboch štvorcových geometriách 3 754 zhodných skupín. Pri úsekoch je z dvoch pôvodných CSV 3 072 skupín a z 11 častí 3 070 skupín. V Pokrytí sa pre nadväzujúce časti jednej jazdy dá zapnúť `coverage.contiguous_files`. Pri samostatnom spracovaní LTE a 5G tak po rozdelení ostali výsledky za všetkých 769 úsekov a štyri siete zhodné okrem údajov o zdrojových súboroch a číslach riadkov.

## Pravidlá pre ďalší vývoj

- `inspect` používa prípravu dát z rovnakého jadra ako výpočet. Nevytvára exporty. Hlavné súbory, doplnkové merania, mriežka, aktívne filtre a šablóna sa pri kontrole aj pred a po výpočte porovnávajú podľa cesty, veľkosti a času zmeny. Zmena obsahu pri zachovaní oboch metadát sa tým nedá zistiť.
- `run`, `run_cancellable` a `run_with_map` zapisujú výsledky priamo. V desktope pripraví `calculate_with_map` pri meraniach dve CSV a mapu. `calculate_protocol` použije rovnakú metodiku, vynechá export pre QGIS a vytvorí iba kópiu zošita. `Draft::destinations` určí ciele náhľadu aj zápisu podľa skutočného typu výstupu. Náhľad `Summary::workbook_rows` pochádza zo zápisu buniek do šablóny a do JSON sa neprenáša. Dočasné súbory sú viazané na `Draft`. Nový úspešný výpočet v tom istom postupe, potvrdený reset alebo zatvorenie ich uvoľní. Pri páde procesu môže dočasný súbor zostať na disku. CLI neukladá mapové vrstvy do JSON.
- `Flow` rozlišuje merania, protokol obce a protokol stanovíšť. Každý `Workspace` drží vlastné podklady, nastavenia, kontrolu a výsledok. Prepnutie zneplatní staré čítania hlavičiek, mriežky a mapy. Pri zatváraní sa kontrolujú aj neuložené výsledky ostatných postupov.
- `Draft::save` používa pôvodné nastavenia výpočtu a aktuálne cieľové cesty. Chráni aj neskôr pridané vstupy. Pri kolízii sa čaká na výslovný súhlas s konkrétnymi cestami. Pri neúspechu sa dá uloženie zopakovať bez opätovného čítania meraní.
- Jeden beh má vlastný objekt `Cancellation`. Po začiatku nahrádzania exportov sa už žiadosť o zrušenie neprijme. Výstupné cesty CSV aj XLSX sa kontrolujú voči sebe, vstupom, doplnkovým meraniam, mriežke, šablóne a aktívnym filtrom vrátane odkazov na ten istý súbor.
- Pri zápise sa výstupy pripravujú v dočasných súboroch v cieľových priečinkoch. Pri zlyhaní niektorého premenovania sa aplikácia pokúsi obnoviť všetky dovtedy nahradené súbory a odstrániť tie, ktoré predtým neexistovali. Ak sa obnova nepodarí, v chybe uvedie cestu k zálohe. Táto ochrana nepokrýva výpadok napájania medzi zápismi.
- Náhľad používa vlastnú kópiu zoznamu uložených hlavičiek. Starší výsledok ani päťminútový časový limit nesmú prepísať novší výber.
- Testy GPUI používajú identifikátory komponentov. Pri úprave rozloženia over aj kompaktné okno s rozmermi 990 × 640.

## Balíky a vydanie

Zoznam `include` v `Cargo.toml` určuje obsah zdrojového archívu aj mimo pracovnej kópie Git. Overíš ho cez `cargo package --locked --allow-dirty --list`. Medzi CSV doň patria len `examples/meranie_lte.csv` a `examples/meranie_5g.csv`. Rovnakú kontrolu robí pri oboch ZIP balíkoch `scripts/smoke_package.py`. Na príslušnom systéme vyskúša z rozbalenej kópie aj `pokrytie.json`, `zony.json` a `frekvencie.json`.

Primárne balíky vznikajú na príslušnom systéme. Pre Mac príkaz `bash scripts/package-macos.sh` postaví obe binárky, pridá pôvodnú ikonu a overí lokálny podpis aj ZIP. Spusti ho na architektúre, pre ktorú chceš balík. Vo Windows používaj MSVC x64 s Windows SDK. Po `cargo build --release --locked --bins` spusti `python scripts/distribution.py windows`. ZIP obsahuje aj CLI a malé ukážky. Žiadny balík neobsahuje pravidlá operátorov. Samostatný EXE obsahuje iba aplikáciu.

### Voliteľná zostava Windows x64 na Macu

Pre lokálne overenie prenositeľnosti sa dá použiť [cross_windows.py](../scripts/cross_windows.py). Skúšaná kombinácia je Zig 0.16.0 a LLVM 21. Prepínač `--llvm-bin` umožňuje zmeniť východiskové umiestnenie `/opt/homebrew/opt/llvm@21/bin`.

```sh
rustup target add x86_64-pc-windows-gnu
cargo fetch --locked --target x86_64-pc-windows-gnu
python3 scripts/cross_windows.py
```

GPUI používa na Windows knižnicu `gpui_renderer_d3d11 0.3.0`. Pri natívnej zostave prekladá grafické programy cez `fxc.exe` z Windows SDK. Pri krížovej kompilácii na Macu máš dve možnosti.

- Predvolene skript skontroluje odtlačky zdrojov Rust a HLSL a upraví dočasnú kópiu knižnice. Do EXE vloží pôvodný HLSL. Pri prvom použití sa na Windows preloží pomocou `D3DCompile` z `d3dcompiler_47.dll` a výsledok sa uloží v pamäti procesu.
- Ak máš súbory `.cso` z natívnej zostavy rovnakého zdroja, nastav `GPUI_SHADERS_DIR` na ich priečinok. GPUI použije tieto súbory bez úprav knižnice.

Zdroj v Cargo cache, `Cargo.toml` aj `Cargo.lock` projektu zostanú nezmenené. Samotný `cargo check` alebo ladená zostava pre Windows z Macu bez súborov `.cso` nestačí na overenie grafiky. Knižnica vtedy vytvorí prázdne súbory. Na overenie zobrazenia, systémových dialógov a ovládača grafiky je potrebné spustenie na Windows.

### CI a manuálne vydanie

[CI](../.github/workflows/ci.yml) spúšťa kontroly jadra, GPUI, exportov CSV a balenia v jednom behu na Windows x64. Pri kontrole exportov používa ten istý `measure.exe`, ktorý sa pribalí do ZIPu. Na Macu sa vývoj aj testovanie robia lokálne.

[Release](../.github/workflows/release.yml) sa spúšťa ručne z vetvy `main`. Verzia vychádza z `Cargo.toml` a `Cargo.lock`. Po úspešnej zostave pre Windows workflow podpíše EXE a ZIP, vytvorí commit s novou verziou, tag a vydanie. Lokálne zostavenie žiadny krok publikovania nespustí.
