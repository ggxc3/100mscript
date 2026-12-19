<img src="assets/icon.png" width="72" alt="">

# 100mscript

100mscript spracúva exporty meraní GSM, LTE a 5G NR z CSV. Pracuje lokálne. Výpočty aj exporty sú v Ruste a desktopové rozhranie používa GPUI. Rovnaké jadro používa aj nástroj `measure` na dávkové spracovanie.

| Režim | Čo vyberie | Čo uloží |
|---|---|---|
| **Pokrytie → Trasa a štvorce** | Výsledok za každú sieť na úseku alebo v štvorci S-JTSK vrátane chýbajúcich meraní | CSV pre QGIS, štatistiky vonku a vnútri, mapa s výberom úsekov |
| **Pokrytie → Územie** | Navštívené zóny podľa definičnej mriežky UTM 34N a počet obyvateľov v nich | CSV pre QGIS, štatistiky zón a obyvateľov, voliteľný protokol XLSX |
| **Pokrytie → Stanovištia** | Merania v zadanom polomere okolo priemeru GPS každého súboru | CSV, súhrn stanovíšť a voliteľný protokol XLSX |
| **Pôvodné zóny** | Najlepšiu kombináciu kanála a PCI pre operátora v zóne podľa priemerov RSRP a SINR | Pôvodný formát `*_zones.csv` a `*_stats.csv` |
| **Frekvencie LTE + 5G** | Najsilnejšie jednotlivé meranie na každej frekvencii pre operátora a technológiu v zóne | `*_frequencies_lte.csv` a `*_frequencies_5g.csv` |

## Prvé spustenie

Rozbaľ celý ZIP pre Windows x64 a otvor `100mscript.exe`. Prenosný balík obsahuje aj `measure.exe`, filtre a [krátke skúšky na ukážkových dátach](examples/AKO_ZACAT.txt). Samostatný súbor EXE potrebuje priečinky `filters` a `filtre_5G` vedľa aplikácie, ak chceš používať dodané pravidlá.

**Začni v časti Pokrytie.** [Návod pre merania, QGIS a Excel](docs/pokrytie.md) vysvetľuje aj výber signálu, pravidlá pre NSA a príklady konfigurácie. Ak potrebuješ zopakovať starší výpočet v rovnakom formáte, vyber **Pôvodné zóny**. Starý JSON bez `mode` si ponecháva pôvodné správanie.

1. Vyber režim a na kartu **Súbory** pridaj jeden alebo viac CSV. Aplikácia rozozná bodkočiarku, čiarku alebo tabulátor podľa hlavičky. Súbory môžeš vybrať v dialógu alebo pretiahnuť do okna.
2. Vo frekvenčnom režime potvrď pri každom súbore technológiu a stĺpec **v Hz**. Typicky ide o `Frequency` pri LTE a `SSRef` pri 5G. Čísla kanálov `EARFCN` a `NR-ARFCN` patria do štandardného spracovania.
3. Na karte **Mapovanie** skontroluj stĺpce. Ak sa nezobrazujú správne diakritické znamienka, vyber kódovanie príslušného CSV. Na karte **Filtre** môžeš vypnúť dodané pravidlá alebo pridať vlastné TXT.
4. Ak potrebuješ niečo vynechať, v **Časových výrezoch** nastav dátum aj čas a klikni na **Použiť interval**. Po zmene ho potvrď znova. Všetky výrezy sa dajú dočasne vypnúť bez odstránenia.
5. Pri trase a štvorcoch vyber geometriu a veľkosť, predvolene 100 m. Pri území zadaj mriežku, pri stanovištiach polomer. Skontroluj prahy aj výstupné cesty a klikni na **Spustiť spracovanie**.

Výsledky sa predvolene uložia vedľa prvého vstupu. Aplikácia sa pred nahradením existujúcich exportov opýta. Ak sú súbory otvorené v Exceli, pred opakovaním exportu ich zavri. Tlačidlom **Zrušiť** môžeš výpočet zastaviť až do začiatku finálneho uloženia. Pri prijatom zrušení ostanú predchádzajúce súbory nezmenené.

Na karte **Výsledky** uvidíš počty a podiely vyhovujúcich zón za každého operátora alebo zhodu operátora v strede a na okrajoch pásma podľa technológie. Priebeh, časy spracovania a chybové hlásenia nájdeš v **Denníku**, ktorý sa dá skopírovať alebo uložiť ako TXT.

Na karte **[Mapa](docs/mapa.md) → Merania** uvidíš GPS body hneď po pridaní CSV. Pri štvorcoch alebo území zapni **Zóny**. Po spracovaní môžeš vybrať **Výsledky** alebo **Spolu** a porovnať pôvodné merania s výsledkom konkrétnej siete. Klikni na bod, šípkami ← a → prechádzaj záznamy, kolieskom približuj a ťahaním posúvaj mapu. **0** obnoví pohľad na všetky zobrazené body.

Podklad Slovenska funguje offline. Mapové údaje pochádzajú z [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright) pod licenciou ODbL 1.0. [Zdroj, dátum a formát podkladu](docs/mapa.md#podklad-slovenska).

| Akcia | macOS | Windows |
|---|---|---|
| Pridať CSV | ⌘ O | Ctrl O |
| Spustiť spracovanie | ⌘ Enter | Ctrl Enter |
| Denník | ⌘ L | Ctrl L |
| Späť | Esc | Esc |

Podrobnosti o [mapovaní a výpočtoch](docs/spracovanie.md) vrátane synchronizácie NSA LTE, BW, PLMN, prázdnych zón, hraníc filtrov a formátov výstupov sú v samostatnom návode.

## Spustenie zo zdrojového kódu

Použi stabilný Rust s Cargo a natívne vývojové nástroje systému. Na macOS treba nástroje Xcode, vo Windows MSVC a Windows SDK s kompilátorom shaderov `fxc.exe`.

```sh
cargo run --release --locked
cargo run --release --locked -- --compact examples/meranie_5g.csv
```

Na Macu môžeš aplikáciu vyvíjať a testovať lokálne. Voliteľný príkaz `bash scripts/package-macos.sh` vytvorí `target/release/100mscript.app` a ZIP v `target/dist`. Aplikácia má lokálny podpis bez notarizácie.

Vo Windows zostav obe binárky a vytvor ZIP pomocou Pythonu 3.

```powershell
cargo build --release --locked --bins
python scripts/distribution.py windows
```

## Dávkové spracovanie

Samotné jadro a príkazový riadok sa dajú zostaviť aj bez desktopových knižníc. Príkazy spúšťaj z koreňa projektu. Relatívne cesty v JSON sa vyhodnocujú voči **pracovnému priečinku**.

```sh
cargo build --release --locked --no-default-features --bin measure
./target/release/measure --preview examples/meranie_lte.csv examples/meranie_5g.csv
./target/release/measure examples/pokrytie.json
./target/release/measure examples/zony.json
./target/release/measure examples/frekvencie.json
./target/release/measure - < examples/zony.json
```

`--preview` vypíše hlavičku, stĺpce, odhad kódovania a technológie vo formáte JSON na každý vstup. `header_line` sa počíta od nuly. Pri spracovaní ide výsledný JSON na štandardný výstup a priebeh s chybami na chybový výstup. Bez argumentov alebo s `-` sa konfigurácia načíta zo štandardného vstupu.

**CLI pri úspechu nahradí existujúce exporty bez otázky.** Chráni vstupy vrátane mriežky, šablóny, doplnkových meraní, aktívnych filtrov a samotného súboru konfigurácie. Ako východisko použi [pokrytie 5G NSA na trase](examples/pokrytie.json), [ďalšie príklady pokrytia](docs/pokrytie.md#dávkové-spracovanie), [pôvodné zóny](examples/zony.json) alebo [frekvencie](examples/frekvencie.json). Všetky polia obsahuje [Config](src/config.rs).

## Vývoj a overenie

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --no-default-features
```

[Vývoj v Ruste a GPUI](docs/rust-gpui.md) opisuje štruktúru projektu, kontroly CSV, zostavovanie pre Windows z Macu a postup vydania. Python sa používa iba na pomocné kontroly a balenie. Na spustenie aplikácie aj CLI stačí rozbaliť príslušný balík.

Autor · Jakub Vysocan

## Vydania

GitHub Actions zostavuje aplikáciu iba pre Windows x64. Vydanie obsahuje prenosný ZIP a samostatný EXE. Používa sa stabilný Rust od 1.100.1, GPUI 0.3 a GPUI Kit 1.0.

Ku každému balíku patrí súbor `.sig` s podpisom Ed25519 nad výstupom `shasum -a 256` pre samotný názov súboru (bez cesty). Vydanie vyžaduje súkromný kľúč vo formáte PEM v GitHub Actions secret `COLLECTOR_SIGNING_KEY`. Podpis balíka je nezávislý od systémového podpisu aplikácie.
