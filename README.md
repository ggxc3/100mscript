<img src="assets/icon.png" width="72" alt="">

# 100mscript

100mscript spracúva exporty meraní GSM, LTE a 5G NR z CSV. Pracuje lokálne. Výpočty aj exporty sú v Ruste a desktopové rozhranie používa GPUI. Rovnaké jadro používa aj nástroj `measure` na dávkové spracovanie.

## Čo chcete vytvoriť?

Na úvode vyberte výstup. **Zóny a merania** zobrazia mapu a pripravia dva súbory CSV. **Protokoly** vyplnia jednu kópiu šablóny XLSX priamo z pôvodných meraní. Zóny vopred vytvárať nemusíte.

| Úloha | Čo pripraviť | Výsledok |
|---|---|---|
| **Obec alebo územie** | Meranie CSV a samostatná mriežka územia UTM 34N v CSV | Mapa, zóny a štatistiky vrátane obyvateľov |
| **Trasa alebo štvorce** | Merania jednej technológie s polohou, pri jazde v poradí | Mapa, úseky alebo štvorce a štatistiky vonku a vnútri |
| **Stanovištia** | Jeden súbor merania za každé miesto | Mapa, výsledky v zadanom polomere a súhrn |
| **Protokol obce** | Merania LTE a GSM, mriežka CSV a šablóna obce XLSX. Pre priame 5G aj meranie 5G | Excel s tabuľkami GSM, LTE a 5G NR |
| **Protokol stanovíšť** | Jedno meranie LTE alebo 5G za každé miesto a šablóna stanovíšť XLSX. Pri NSA aj zodpovedajúce LTE v rovnakom poradí | Excel s riadkom za každé miesto |
| **Frekvencie LTE + 5G** | Meranie LTE alebo 5G, prípadne obe. Potrebné sú fyzické frekvencie v Hz | Dve CSV s najsilnejším meraním za každú frekvenciu |
| **Pôvodné zóny** | Merania s kanálom, PCI a signálom | Pôvodný formát `*_zones.csv` a `*_stats.csv` |

Pre **5G NSA** pridajte aj samostatný záznam LTE s príznakom NR. V kroku s podkladmi otvorí **Čo má byť v súboroch?** vysvetlenie stĺpcov pre vybranú úlohu.

## Prvé spustenie

Rozbaľte celý ZIP pre Windows x64 a otvorte `100mscript.exe`. Prenosný balík obsahuje aj `measure.exe`, filtre a [krátke skúšky na ukážkových dátach](examples/AKO_ZACAT.txt). Samostatný súbor EXE potrebuje priečinky `filters` a `filtre_5G` vedľa aplikácie, ak chcete používať dodané pravidlá.

### Ako vytvoriť protokol

1. V časti **Protokoly** vyberte **Protokol obce** alebo **Protokol stanovíšť**. Vyberte hlavné meranie LTE, 5G SA alebo 5G NSA. Pri obci s priamym 5G zvoľte DB len pre vzor s nepokrytím vnútri budov.
2. Vložte pôvodné exporty z prístroja, každý do svojho riadka. Každý riadok predstavuje jeden druh podkladu. Pridajte vzor XLSX. Pri obci môžete zadať názov do Excelu a obmedziť výpočet kódom obce. [Podklady a rozloženie šablón](docs/pokrytie.md#protokoly-v-exceli).
3. Vyberte **Skontrolovať podklady**. Overte priradenie sietí a prípadné upozornenia. V nastaveniach skontrolujte prahy a korekcie a vyberte **Pripraviť protokol**.
4. Porovnajte náhľad s riadkami šablóny. Pri stanovištiach náhľad zobrazí prvých päť miest. Cez **Uložiť protokol → Uložiť XLSX** uložíte celý zošit. Pôvodná šablóna ostane nezmenená.

### Ako vytvoriť zóny a prezrieť merania na mape

1. Vo **Výbere úlohy** vyberte obec, trasu alebo stanovištia v časti **Zóny a merania**. Pod oboma skupinami sú aj nástroje **Frekvencie LTE + 5G** a **Pôvodné zóny**.
2. **Súbory.** Vyberte CSV alebo ho presuňte do poľa s meraním. Pri území pridajte samostatnú mriežku. Ak sú súbory naopak, použite **Zameniť súbory**. Pri meraní nájdete **Stĺpce**, **Filtre**, **Čas** a [mapu pôvodných meraní](docs/mapa.md). Pri kontrole frekvencií vyberte hodnoty v Hz, napríklad `Frequency` alebo `SSRef`.
3. **Kontrola dát.** Stlačte **Skontrolovať dáta**. Pri chybách skontrolujte názov súboru, čísla riadkov a príčinu. Ak vypnuté pravidlo vie doplniť sieť, môžete ho zapnúť a porovnať počty po opakovanej kontrole. Pri pokračovaní s upozorneniami sa vyradené merania nepoužijú. Zdrojové CSV ostáva nezmenené.
4. **Nastavenia.** Zvoľte prahy podľa metodiky. Pri pokrytí hneď vidíte požiadavku na výkon vonku a vnútri. Pri 5G skontrolujte dvojicu stĺpcov RSRP a SINR. Zmena stĺpcov, filtrov či rozsahu spôsobí novú kontrolu. Ďalšie možnosti vysvetľuje [návod pre merania, QGIS a Excel](docs/pokrytie.md).
5. **Výsledky.** Po výpočte vyberte sieť, ktorú chcete vidieť na mape. Stĺpec **Nevyhoveli** znamená, že máme meranie, ktoré nesplnilo podmienky. Pri **Bez meraní** silu signálu nepoznáme. Obe skupiny sa v pokrytí počítajú medzi nepokryté miesta.

**Súbory sa v desktopovej aplikácii uložia až po potvrdení.** Vyberte **Uložiť výsledky**, skontrolujte názvy a priečinok a stlačte **Uložiť súbory**. Prázdne cesty znamenajú automatické názvy pri prvom meraní. Pri kolízii môžete zmeniť cestu alebo potvrdiť prepísanie uvedených výstupov. Ak je súbor zamknutý v Exceli, po jeho zatvorení stačí zopakovať uloženie.

Cez **Výber úlohy** môžete prepínať medzi meraniami, protokolom obce a protokolom stanovíšť. Každý z týchto troch postupov si počas práce drží vlastné podklady, nastavenia a posledný výsledok. Na úvode nájdete neuložené výsledky pri **Čaká na uloženie**. Ďalší úspešný výpočet nahradí výsledok v aktuálnom postupe. Tlačidlo **Nové meranie** alebo **Nový protokol** umožní začať odznova alebo použiť rovnaké prahy, korekcie a veľkosť zón či polomer s novými súbormi. Technický denník obsahuje priebeh aj podrobnosti chýb. Pred jeho odoslaním skontrolujte, či neobsahuje súkromné cesty a názvy súborov.

Ak chcete použiť rovnaké parametre aj po zatvorení, otvorte **Výsledky → Podrobnosti výpočtu → Zapamätať parametre**. Na úvode ďalšieho spustenia vyberte **Použiť parametre**. Aplikácia si môže zapamätať jednu voľbu úlohy s hlavnými prahmi a geometriou, pri frekvenciách aj šírky pásma. Vstupy, cesty k súborom, filtre, časové výrezy a výber stĺpcov si pri novom meraní skontrolujte znova. Ikona koša pri skratke odstráni zapamätané parametre.

Nástroj `measure` ukladá výstupy priamo pri výpočte. Existujúci JSON so šablónou naďalej vytvorí CSV aj zošit XLSX. Starý JSON bez `mode` si ponecháva pôvodné správanie.

### Výber času na mape

Otvorte **Súbory → Čas → Vybrať na mape** alebo stlačte **Časový výrez** na mape výsledkov. Kliknite na dva body a skontrolujte zvýraznené merania. Po potvrdení cez **Použiť časový výrez** sa pri ďalšom výpočte vynechá označený čas vrátane oboch hraníc. Na trase sa vynechajú celé dotknuté úseky. [Návod pre opakované prejazdy a úpravu výrezu](docs/mapa.md#výber-časového-výrezu).

Nad mapou môžete zvoliť **Freemap → Zapnúť Freemap** pre podrobnú online mapu s reliéfom, **Offline** pre vstavanú mapu Slovenska alebo **Bez mapy** pre samotné údaje. Pri Freemap uvidí server prezeranú oblasť. CSV, Excel aj výpočty zostávajú v počítači. [Voľba podkladu a podmienky Freemap](docs/mapa.md#ako-zmeniť-podklad).

Na oboch mapách môžete zapnúť **Tunely**. V režime **Časový výrez** skúste kliknúť na názov alebo na fialovú čiaru tunela. Ak sú pri oboch portáloch vhodné merania, aplikácia navrhne začiatok a koniec. Skontrolujte prejazd pred potvrdením. [Ako funguje návrh času](docs/mapa.md#prejazd-tunelom).

| Akcia | macOS | Windows |
|---|---|---|
| Pridať CSV | ⌘ O | Ctrl O |
| Pokračovať v aktuálnom kroku | ⌘ Enter | Ctrl Enter |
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
