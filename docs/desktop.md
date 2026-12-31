# Desktopová aplikácia a dávkový nástroj

[Spustenie](../README.md#spustenie-zo-zdrojového-kódu) · [Jadro a kontrola zhody](blood.md) · [Web](web.md) · [Výkon](vykon-webu.md)

## Kde začať

Zostavte `python3 scripts/build.py desktop` po [príprave kompilátora](blood.md#zostavenie). V `target/release` nájdete `100mscript` a `measure`. Vo Windows majú príponu `.exe`. Pre samotný príkazový riadok stačí `python3 scripts/build.py native`.

| Časť | Úloha |
|---|---|
| [desktop/src/main.blood](../desktop/src/main.blood) | Natívne okno, svetlá a tmavá téma, spustenie so súbormi a režim snímok |
| [state.blood](../desktop/src/state.blood), [actions.blood](../desktop/src/actions.blood), [layout.blood](../desktop/src/layout.blood) | Tri rozpracované úlohy, navigácia, skratky, dialógy a rozloženie |
| [attachments.blood](../desktop/src/attachments.blood), [form.blood](../desktop/src/form.blood) | Priradenie súborov, mapovanie a konfigurácia výpočtu |
| [worker.blood](../desktop/src/worker.blood), [jobs.blood](../desktop/src/jobs.blood) | Čítanie na pozadí, priebeh, zrušenie výpočtu a návrat k chybnému vstupu |
| [results.blood](../desktop/src/results.blood), [output.blood](../desktop/src/output.blood) | Výsledky, výber rozsahu, stĺpcov, cieľov a potvrdenie prepísania |
| [map_view.blood](../desktop/src/map_view.blood), [map_select.blood](../desktop/src/map_select.blood) | Zobrazenie Freemap, výber polohy a časových výrezov |
| [desktop/host](../desktop/host) | Prepojenie systémových udalostí AppKit a Win32, presunutie súborov a otvorenie PDF |
| [native/src](../native/src), [disk/src](../disk/src) | Príkazový riadok, čítanie, ochrana vstupov a spoločné ukladanie |
| [blood/src](../blood/src) | Výpočet, diagnostika a obsah CSV, XLSX a PDF |

Rozhranie používa knižnice `ui`, `ui.app` a `ui.desktop` jazyka Blood. Pri zmene metodiky upravte spoločné jadro. Pri úprave navigácie a ovládania mapy skontrolujte aj web. V jednej chvíli môže mať používateľ otvorené meranie, protokol obce aj protokol stanovíšť. Každý postup musí uchovať vlastné vstupy, posledný výsledok a informáciu o uložení.

### Chyba a opakovanie

Ak zlyhá kontrola, do rozhrania sa vracia príčina a typ podkladu. Chybnú šablónu môže používateľ vymeniť v príslušnom riadku bez nového importu ostatných súborov. Po zmene technológie alebo typu šablóny sa nekompatibilný Excel uvoľní. Pri opakovanom výpočte aplikácia skontroluje aj zmeny vstupov. Pôvodný výsledok je dostupný do úspešného dokončenia ďalšieho výpočtu alebo do vymazania úlohy.

Pri ukladaní pripraví [transakcia](../disk/src/transaction.blood) dočasné súbory na cieľovom disku. Kontroluje kolízie so zdrojmi a s ostatnými výstupmi. Ak posledné premenovanie zlyhá, pokúsi sa obnoviť predchádzajúce súbory. Skontrolujte chybové hlásenie aj prípadné oznámenie o zálohe. Pri chybnom disku alebo výpadku napájania sa obnova nedá zaručiť.

## Spustenie kontrol

Príkazy pre macOS spúšťajte v koreňovom priečinku. Zvoľte nový priečinok pre výsledky overenia. Pri opakovaní použite inú cestu.

```sh
export PATH="$PWD/target/toolchain/local/bin:$PATH"
export BLOOD_TOOLCHAIN=local BLOOD_OFFLINE=1
python3 scripts/build.py desktop
python3 tests/synthetic.py target/cases
export MEASURE_FIXTURES="$PWD/target/cases"
export MEASURE_RESOURCES="$PWD/target/release/100mscript.pack"
export MEASURE_UI_OUT="$PWD/target/verified-native"
export MEASURE_UI_SHOTS="$PWD/target/verified-shots"
blood test --frozen --offline --release
python3 tests/replay.py
python3 -m unittest discover -s scripts -p 'test_*.py'
```

`MEASURE_UI_SHOTS` zapne snímky cez grafické zariadenie. Bez tejto premennej môžete testovať ovládanie bez zápisu obrázkov. Bez `MEASURE_FIXTURES` sa neprejdú všetky kroky so súbormi.

**Vo Windows** po zostavení spustite nasledujúce príkazy z koreňa repozitára v PowerShelli.

```powershell
$env:MEASURE_FIXTURES = Join-Path $PWD 'target/cases'
$env:MEASURE_RESOURCES = Join-Path $PWD 'target/release/100mscript.exe'
$env:MEASURE_UI_OUT = Join-Path $PWD 'target/verified-native'
$env:BLOOD_UI_FORCE_WARP = '1'
python tests/synthetic.py $env:MEASURE_FIXTURES
python scripts/desktop_checks.py
python tests/replay.py
```

Pri priamom spustení `blood test` verzia 0.0.28 na Windows odmietne spojiť knižnicu `ui.desktop` so systémovými hlavičkami MSVC. [Skúška pre Windows](../scripts/desktop_checks.py) získa úplný zoznam testov od kompilátora. Testy jadra spustí priamo. Z rovnakých testov rozhrania zostaví v dočasnom priečinku skúšobný program rovnakým postupom ako aplikáciu. Pôvodné testy ani inštaláciu Bloodu nemení. Každý test rozhrania beží v samostatnom procese a vyžaduje úspešný návrat aj potvrdenie o dokončení. Chýbajúci test spôsobí zlyhanie kontroly. [Kontrola Windows v GitHub Actions](../.github/actions/windows/action.yml) navyše overí presúvanie súborov a hotový balík.

Na rýchlu kontrolu vzhľadu použite nový názov PNG. Príkaz snímku vytvorí a skončí.

```sh
./target/release/100mscript --compact --dark --screenshot target/ukazka.png examples/meranie_lte.csv
```

### Nezávislá kontrola exportov

Nasledujúce skúšky používajú vygenerované vstupy a dočasné priečinky.

```sh
python3 scripts/audit_coverage.py
python3 scripts/audit_zone_outputs.py
python3 scripts/audit_exports.py --generated 100 --tracks 50
```

- [Pokrytie](../scripts/audit_coverage.py) nezávisle prepočíta priemery a počty obyvateľov. Skontroluje aj vybrané stĺpce a prekrytie troch obcí.
- [Zóny](../scripts/audit_zone_outputs.py) porovnajú výber víťazných skupín, doplnené riadky a štatistiky operátorov v 48 nastaveniach.
- [Frekvencie a trasy](../scripts/audit_exports.py) zahŕňajú hranice pásiem a susedné hodnoty, priradenie zdrojových riadkov a prekrývajúce sa jazdy. Prepínače `--real`, `--split` a `--bandwidth` sú určené pre miestne dáta. Podrobnosti nájdete v `--help`.

## Balíky a vydanie

- **macOS na Apple Silicon.** `bash scripts/package-macos.sh` vytvorí balík s miestnym podpisom a mapou v `Contents/Resources`. `python3 scripts/smoke_package.py --screenshots` overí obsah, príklady a snímky. Nepoužívame zostavovanie macOS v GitHub Actions.
- **Windows x64.** Spustite `python scripts/distribution.py windows` po zostavení desktopu. `target/dist` obsahuje samostatný EXE s mapou a ZIP s aplikáciou, CLI, licenciami a ukážkami. Balík overíte vo Windows cez `python scripts/smoke_package.py --screenshots`.
- **Zostavenie Windows z Macu.** S LLVM 21 a Zig 0.16 spustite `python3 scripts/cross_windows.py` a `python3 scripts/smoke_package.py --windows`. Skript zostaví oba programy z medzikódu LLVM vytvoreného kompilátorom Blood. Na Macu overí štruktúru EXE, ZIP a pribalené dáta. Samotné spustenie a systémové dialógy treba overovať vo Windows.

[CI](../.github/workflows/ci.yml) a [Web](../.github/workflows/web.yml) vytvárajú skúšobné zostavy pri odoslaní do `main` aj pri návrhoch zmien. [Vydanie](../.github/workflows/release.yml) sa spúšťa samostatne. Číslo verzie je v [version.blood](../blood/src/version.blood). Vydanie overí a podpíše balíky Windows, uloží zmenu verzie, vytvorí značku a zverejní súbory. Podpis vyžaduje `COLLECTOR_SIGNING_KEY` v tajomstvách GitHub Actions.

`python3 scripts/distribution.py source` zabalí položky z povoleného zoznamu. Nepridávajte vlastné podklady, skutočné merania ani osobné dokumenty medzi zdrojové súbory.
