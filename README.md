<img src="assets/icon.png" width="72" alt="">

# 100mscript

**[Otvoriť 100mscript v prehliadači](https://app-100mscript.jakubvysocan.chatgpt.site/)** · [Práca bez internetu, súkromie, vývoj a meranie výkonu](docs/web.md)

100mscript načíta **LTE a 5G NR priamo zo [záznamu ROMES SQC](docs/sqc.md)**. Prijíma aj pôvodné exporty GSM, LTE a 5G NR v CSV. Pracuje lokálne. Desktop s GPUI, web s WebAssembly a nástroj `measure` na dávkové spracovanie používajú [spoločné výpočty v Bloode a Ruste](docs/blood.md). Na používanie hotovej aplikácie netreba inštalovať vývojové nástroje.

## Čo chcete vytvoriť?

Na úvode vyberte výstup. **Zóny a merania** pripravia dva súbory CSV. **Protokoly** vyplnia kópiu šablóny XLSX priamo z pôvodných meraní. Zóny vopred vytvárať nemusíte. V oboch postupoch si môžete prezrieť mapu a z výsledkov uložiť [protokol PDF](docs/protokol-pdf.md).

| Úloha | Čo pripraviť | Výsledok |
|---|---|---|
| **Obec alebo územie** | Meranie SQC alebo CSV a samostatná mriežka územia UTM 34N v CSV | Mapa, zóny a štatistiky vrátane obyvateľov |
| **Trasa alebo štvorce** | Merania jednej technológie s polohou, pri jazde v poradí | Mapa, úseky alebo štvorce a štatistiky vonku a vnútri |
| **Stanovištia** | Jeden súbor merania za každé miesto | Mapa, výsledky v zadanom polomere a súhrn |
| **Protokol obce** | Merania LTE a GSM, mriežka CSV a šablóna obce XLSX. Pre priame 5G aj meranie 5G | Excel s tabuľkami GSM, LTE a 5G NR |
| **Protokol stanovíšť** | Jedno meranie LTE alebo 5G za každé miesto a šablóna stanovíšť XLSX. Pri NSA aj LTE z rovnakého SQC alebo z dvojice súborov | Excel s riadkom za každé miesto |
| **Frekvencie LTE + 5G** | Meranie LTE alebo 5G, prípadne obe. Potrebné sú fyzické frekvencie v Hz | Dve CSV s najsilnejším meraním za každú frekvenciu |
| **Pôvodné zóny** | Merania s kanálom, PCI a signálom | Pôvodný formát `*_zones.csv` a `*_stats.csv` |

Ak máte obe technológie v jednom **SQC**, vyberte súbor iba raz. Pri **5G NSA** sa použije aj jeho LTE s príznakom NR. Ak v meraní LTE chýba, pridajte ho zvlášť. Pri **protokole obce** je naďalej potrebné aj samostatné GSM v CSV. V kroku s podkladmi otvorí **Čo má byť v súboroch?** vysvetlenie stĺpcov pre vybranú úlohu.

### Potrebujem pokrytie obce bez ohľadu na operátora

1. Vyberte **Obec alebo územie**. Pridajte meranie a mriežku. Ak obsahuje viac obcí, výpočet môžete obmedziť kódom obce. Na tento postup stačia merania jednej technológie a mriežka.
2. Po výpočte pozrite **Aspoň jedna sieť**. Prepínajte **Vonku** a **Vnútri**. Ak v zóne vyhoveli tri siete, zóna aj jej obyvatelia sa započítajú raz. [Ako sa počíta spoločné pokrytie](docs/pokrytie.md#aspoň-jedna-sieť).
3. Cez **Na mape → Vzhľad** upravte značky, farby a výplň. Pri elipse skúste **V smere** alebo **Kolmo 90°** podľa trasy GPS. Cez **Protokol PDF** uložíte výsledky s priestorom na podpis a mapy jednotlivých sietí v rovnakom výreze. Šablónu Excelu na to nepotrebujete.
4. Cez **Uložiť výsledky** skontrolujte predvoľbu exportu. Pri spoločnej mape sa ponúkne **Najlepší operátor** s celým riadkom vybranej siete za každú zónu a technológiu. Pri konkrétnej sieti sa ponúkne **Operátori samostatne** so všetkými sieťami v pôvodnom formáte. Tlačidlom **Vybrať stĺpce** upravíte každý súbor samostatne. [Výber stĺpcov a príklady pre CLI](docs/spracovanie.md#výber-stĺpcov-pri-ukladaní).

## Prvé spustenie

**Na webe** otvorte [100mscript](https://app-100mscript.jakubvysocan.chatgpt.site/) a vyberte úlohu. Merania a šablóny zostávajú v zariadení. Pred zatvorením karty si výsledky stiahnite. Na cestu si vopred cez ikonu **Mapa offline a informácie o aplikácii** uložte celý podklad Freemap Slovenska. Ak sa zobrazí **Nová verzia je pripravená**, tlačidlo **Aktualizovať teraz** obnoví iba aktuálnu kartu. Po odložení nájdete tlačidlo **Nová verzia** v hornej lište.

**Vo Windows** rozbaľte celý ZIP pre Windows x64 a otvorte `100mscript.exe`. Prenosný balík obsahuje aj `measure.exe` a [krátke skúšky na ukážkových dátach](examples/AKO_ZACAT.txt).

### Ako vytvoriť protokol

1. V časti **Protokoly** vyberte **Protokol obce** alebo **Protokol stanovíšť**. Vyberte hlavné meranie LTE, 5G SA alebo 5G NSA. Pri obci s priamym 5G zvoľte DB len pre vzor s nepokrytím vnútri budov.
2. Vložte SQC alebo pôvodné exporty CSV z prístroja. Ak sa pri LTE zobrazí **Zo SQC**, tento riadok už máte vyplnený. Každý riadok predstavuje jeden druh podkladu. Pridajte vzor XLSX. Pri obci môžete zadať názov do Excelu a obmedziť výpočet kódom obce. [Podklady a rozloženie šablón](docs/pokrytie.md#protokoly-v-exceli).
3. Vyberte **Skontrolovať podklady**. Overte priradenie sietí a prípadné upozornenia. V nastaveniach skontrolujte prahy a korekcie a vyberte **Pripraviť protokol**.
4. Porovnajte náhľad s riadkami šablóny. Pri stanovištiach náhľad zobrazí prvých päť miest. Cez **Uložiť protokol → Uložiť XLSX** uložíte celý zošit. Pôvodná šablóna ostane nezmenená.
5. Vo **Výsledkoch → Protokol PDF** ponechajte **Mapová príloha → Podľa tabuliek**. Pri voľbe **Oboje** má každá technológia samostatné mapy operátorov aj spoločnú mapu. Pre jeden výrez vybranej siete slúži **Iba aktuálna mapa**. Excel a PDF sa ukladajú samostatne.

### Ako vytvoriť zóny a prezrieť merania na mape

1. Vo **Výbere úlohy** vyberte obec, trasu alebo stanovištia v časti **Zóny a merania**. Pod oboma skupinami sú aj nástroje **Frekvencie LTE + 5G** a **Pôvodné zóny**.
2. **Súbory.** Vyberte súbor SQC alebo CSV, prípadne ho presuňte do poľa s meraním. Pri území pridajte samostatnú mriežku. Ak sú súbory naopak, použite **Zameniť súbory**. Pri meraní nájdete **Stĺpce**, **Filtre**, **Čas** a [mapu pôvodných meraní](docs/mapa.md). V desktope aj na webe začínate bez filtrov. Ak ich chcete použiť, v časti **Filtre** pridajte vlastné súbory TXT. Pri kontrole frekvencií vyberte hodnoty v Hz, napríklad `Frequency` alebo `SSRef`.
3. **Kontrola dát.** Stlačte **Skontrolovať dáta**. Pri chybách skontrolujte názov súboru, čísla riadkov a príčinu. Ak vypnuté pravidlo vie doplniť sieť, môžete ho zapnúť a porovnať počty po opakovanej kontrole. Pri pokračovaní s upozorneniami sa vyradené merania nepoužijú. Zdrojové súbory ostávajú nezmenené.
4. **Nastavenia.** Zvoľte prahy podľa metodiky. Pri pokrytí hneď vidíte požiadavku na výkon vonku a vnútri. Pri 5G skontrolujte dvojicu stĺpcov RSRP a SINR. Zmena stĺpcov, filtrov či rozsahu spôsobí novú kontrolu. Ďalšie možnosti vysvetľuje [návod pre merania, QGIS a Excel](docs/pokrytie.md).
5. **Výsledky.** Po výpočte vyberte sieť, ktorú chcete vidieť na mape. Stĺpec **Nevyhoveli** znamená, že máme meranie, ktoré nesplnilo podmienky. Pri **Bez meraní** silu signálu nepoznáme. Obe skupiny sa v pokrytí počítajú medzi nepokryté miesta.

**Súbory sa v desktopovej aplikácii uložia až po potvrdení.** Vyberte **Uložiť výsledky**, skontrolujte obsah, názvy a priečinok a potvrďte uloženie tlačidlom vpravo dole. Prázdne cesty znamenajú automatické názvy pri prvom meraní. Pri kolízii môžete zmeniť cestu alebo potvrdiť prepísanie uvedených výstupov. Ak je súbor zamknutý v Exceli, po jeho zatvorení stačí zopakovať uloženie.

Cez **Výber úlohy** môžete prepínať medzi meraniami, protokolom obce a protokolom stanovíšť. Každý z týchto troch postupov si počas práce drží vlastné podklady, nastavenia a posledný výsledok. Na úvode nájdete neuložené výsledky pri **Čaká na uloženie**. Ďalší úspešný výpočet nahradí výsledok v aktuálnom postupe. Tlačidlo **Nové meranie** alebo **Nový protokol** umožní začať odznova alebo použiť rovnaké prahy, korekcie a veľkosť zón či polomer s novými súbormi. Technický denník obsahuje priebeh aj podrobnosti chýb. Pred jeho odoslaním skontrolujte, či neobsahuje súkromné cesty a názvy súborov.

Ak chcete použiť rovnaké parametre aj po zatvorení, otvorte **Výsledky → Podrobnosti výpočtu → Zapamätať parametre**. Na úvode ďalšieho spustenia vyberte **Použiť parametre**. Aplikácia si môže zapamätať jednu voľbu úlohy s hlavnými prahmi a geometriou, pri frekvenciách aj šírky pásma. Vstupy, cesty k súborom, filtre, časové výrezy a výber stĺpcov si pri novom meraní skontrolujte znova. Ikona koša pri skratke odstráni zapamätané parametre.

Nástroj `measure` ukladá výstupy priamo pri výpočte. Existujúci JSON so šablónou naďalej vytvorí CSV aj zošit XLSX. Starý JSON bez `mode` si ponecháva pôvodné správanie.

### Výber času na mape

Otvorte **Súbory → Čas → Vybrať na mape** alebo stlačte **Časový výrez** na mape výsledkov. Kliknite na dva body a skontrolujte zvýraznené merania. Po potvrdení cez **Použiť časový výrez** sa pri ďalšom výpočte vynechá označený čas vrátane oboch hraníc. Na trase sa vynechajú celé dotknuté úseky. [Návod pre opakované prejazdy a úpravu výrezu](docs/mapa.md#výber-časového-výrezu).

**Freemap Slovensko** je súčasťou aplikácie. Merania, výsledky, zóny aj výber času sa otvoria na rovnakej mape aj pri prvom spustení bez internetu. Pri priblížení sa pridajú ulice, budovy, turistické trasy a vrstevnice. [Čo uvidíte na mape](docs/mapa.md#freemap-slovensko).

**Tunely** zvýrazní portály a priebeh tunela. V režime **Časový výrez** skúste kliknúť na názov alebo na fialovú čiaru tunela. Ak sú pri oboch portáloch vhodné merania, aplikácia navrhne začiatok a koniec. Skontrolujte prejazd pred potvrdením. [Ako funguje návrh času](docs/mapa.md#prejazd-tunelom).

| Akcia | macOS | Windows |
|---|---|---|
| Pridať CSV | ⌘ O | Ctrl O |
| Pokračovať v aktuálnom kroku | ⌘ Enter | Ctrl Enter |
| Denník | ⌘ L | Ctrl L |
| Späť | Esc | Esc |

Podrobnosti o [mapovaní a výpočtoch](docs/spracovanie.md) vrátane synchronizácie NSA LTE, BW, PLMN, prázdnych zón, hraníc filtrov a formátov výstupov sú v samostatnom návode.

## Spustenie zo zdrojového kódu

Potrebuješ stabilný Rust podľa `rust-toolchain`, Python 3.9 alebo novší a [Blood 0.0.28](docs/blood.md#zostavenie). Na Macu s Apple Silicon treba nástroje Xcode. Vo Windows x64 treba MSVC, Windows SDK s `fxc.exe` a LLVM s nástrojmi Clang, LLD, llvm-ar, llvm-nm a llvm-objcopy. Inštalačný skript overí kontrolný súčet kompilátora a uloží ho do `target/toolchain/local`. Po `cargo clean` ho spusti znovu.

```sh
python3 scripts/setup_blood.py
cargo run --release --locked
cargo run --release --locked -- --compact examples/meranie_5g.csv
```

Na Macu môžeš aplikáciu vyvíjať a testovať lokálne. Voliteľný príkaz `bash scripts/package-macos.sh` vytvorí `target/release/100mscript.app` a ZIP v `target/dist`. Aplikácia má lokálny podpis bez notarizácie.

Vo Windows zostav obe binárky a vytvor ZIP pomocou Pythonu 3.

```powershell
python scripts/setup_blood.py
$env:LLVM_BIN = "$env:ProgramFiles\LLVM\bin"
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

[Vývoj desktopu](docs/rust-gpui.md) opisuje štruktúru projektu, kontroly CSV, zostavovanie pre Windows z Macu a postup vydania. [Kontrola zhody s pôvodnou verziou](docs/blood.md#kontrola-funkcií) porovná rozhranie, chyby aj obsah exportov. Na spustenie aplikácie aj CLI stačí rozbaliť príslušný balík.

Autor · Jakub Vysocan

## Vydania

GitHub Actions automaticky testuje desktop a samostatne pripravuje aj [statickú zostavu webu](docs/web.md#nasadenie). Desktopové vydanie pre Windows x64 obsahuje prenosný ZIP a samostatný EXE. Zostava používa Blood 0.0.28, stabilný Rust od 1.100.1, GPUI 0.3 a GPUI Kit 1.0.

Ku každému balíku patrí súbor `.sig` s podpisom Ed25519 nad výstupom `shasum -a 256` pre samotný názov súboru (bez cesty). Vydanie vyžaduje súkromný kľúč vo formáte PEM v GitHub Actions secret `COLLECTOR_SIGNING_KEY`. Podpis balíka je nezávislý od systémového podpisu aplikácie.
