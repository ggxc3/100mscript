# Ako 100mscript vyhodnocuje merania

[Prvé spustenie](../README.md) · [Príklady](../examples/AKO_ZACAT.txt) · [Vývoj a testy](desktop.md)

Tento dokument opisuje **Pôvodné zóny** a **Frekvencie LTE + 5G**. Prvý režim používa priemery za kanál a PCI, druhý najsilnejšie jednotlivé RSRP na fyzickej frekvencii. Pre **Pokrytie** platí [samostatný návod pre trasu, územie a stanovištia](pokrytie.md). Zahŕňa rozdiely pri dopĺňaní sietí, filtrovaní a overení NSA.

## Vstupy a mapovanie

Pri [priamom importe SQC](sqc.md) sa najskôr načítajú záznamy vybraného skenera. Zvyšok spracovania vrátane filtrov, časových výrezov a priemerovania je spoločný s CSV.

Pri CSV predstavuje jeden fyzický riadok jeden záznam. Oddeľovač sa určí raz pre každý súbor podľa hlavičky. Podporovaná je bodkočiarka, čiarka a tabulátor. Text s oddeľovačom uzavri do úvodzoviek a úvodzovku v takom poli zdvoj. Desatinná čiarka aj bodka fungujú pri číselných hodnotách. Úvodné poznámky, BOM a prázdne riadky môžu predchádzať hlavičke.

Pri pridávaní CSV aplikácia prečíta úvodnú vzorku veľkosti najviac 1 MiB. Hlavička by mala byť v nej. Pri ďalšom pridávaní dokáže použiť uložený náhľad, ak sa nezmenila veľkosť, čas úpravy ani výber kódovania. Pri spracovaní prečíta súbor celý, vrátane neskorších nepomenovaných stĺpcov `extra_col_1`, `extra_col_2` a ďalších. Samotné riadky merania môžu byť dlhšie než jeden blok.

Automatická voľba uprednostní platné UTF-8. Pri starších exportoch odhaduje kódovanie podľa výskytu typických znakov. Ak sú niektoré písmená chybné, nastav príslušnému súboru v **Súbory → Stĺpce** CP1250, ISO-8859-2 alebo ISO-8859-1. V JSON môžeš použiť `"encoding_overrides": {"cesta.csv": "cp1250"}`. Kľúč musí zodpovedať použitej vstupnej ceste.

| Logický názov | Bežné hlavičky |
|---|---|
| `latitude` | Latitude, Lat |
| `longitude` | Longitude, Lon, Lng |
| `mcc`, `mnc`, `pci` | MCC, MNC, PCI |
| `frequency` v štandardnom režime | NR-ARFCN, EARFCN, Frequency |
| `rsrp` | SSS-RSRP, RSRP, SS-RSRP, NR-SS-RSRP |
| `sinr`, voliteľné | SSS-SINR, SINR, SS-SINR, NR-SS-SINR |

Pri viacerých súboroch sa stĺpce spájajú podľa názvov. Poradie môže byť rôzne. Ak chýba presný názov, použije sa jednoznačná alternatíva. Ak sú `EARFCN` aj `Frequency` v jednom riadku, ostanú samostatné. Povinné stĺpce sa overujú pre každý vstup. Vo frekvenčnom režime má LTE a 5G samostatné mapovanie a každý súbor vlastný stĺpec v Hz aj voľbu PLMN.

Merania z viacerých súborov sa stabilne zoradia podľa času. Riadky bez použiteľného času idú za časovo určené záznamy. Pri rovnakom čase alebo bez času rozhoduje vstupné poradie. Pri jedinom súbore sa zachová jeho poradie. Riadky bez súradníc alebo číselného RSRP sa pri výpočte geometrie preskočia. Chybné GPS môže zastaviť spracovanie s údajom o riadku. Skupina potrebuje aj vyplnené kľúče operátora, frekvencie a PCI.

## Čas, synchronizácia a výrezy

Prednosť má platná dvojica `Date` a `Time` v pásme `Europe/Bratislava`. Dátum môže byť `10.9.2026` alebo `2026-09-10`. Čas môže byť `14:05`, `14:05:06` alebo napríklad `14:05:06,123`. Náhradou je `UTC` s časovou značkou ako `2026-09-10T12:05:06Z` alebo číslo v sekundách, milisekundách, mikrosekundách či nanosekundách od unixovej epochy. Výpočty pracujú s milisekundami.

### Synchronizovať 5G NR s NSA LTE

Hlavným vstupom býva 5G NR. Pridaj jeden alebo viac súbežne meraných NSA LTE súborov. Každý potrebuje použiteľný čas, MCC, MNC a príznak `5G NR` alebo `NR` v rovnakom riadku. Aspoň jeden záznam v spoločných NSA dátach musí mať kladný príznak. Rovnaké filtre sa použijú na hlavné aj pomocné súbory.

Pre príslušné MCC a MNC sa hľadá zhoda v časovom okne. Predvolená tolerancia je ±1000 ms vrátane hraníc. Pri chýbajúcom operátorovi v hlavnom zázname sa používa spoločná časová os všetkých NSA záznamov. `yes` v okne má prednosť pred `no` aj pri viacerých zariadeniach. Kladné hodnoty zahŕňajú `yes`, `true`, `1` a `áno`. Chýbajúca zhoda konkrétneho merania dostane `no`. Ak v niektorom hlavnom meraní nemá zhodu vôbec žiadny riadok, aplikácia ho označí a spracovanie zastaví.

### Časové výrezy

Ak nepoznáte presné časy, v kroku **Súbory** otvorte **Čas → Vybrať na mape** a [označte dva body](mapa.md#výber-časového-výrezu). Mapa použije presnosť na milisekundy. Pri prechode na zimný čas odlíši dve rovnaké miestne hodiny podľa posunu voči UTC, ak je vo vstupoch presný čas UTC. Ručne môžete interval zadať cez **Zadať čas ručne** a **Použiť interval**.

Každý interval určuje, čo sa má **vynechať**. Začiatok aj koniec sú zahrnuté. Ak koniec zadáš na celé sekundy, zahŕňa aj zostávajúcich 999 milisekúnd danej sekundy. V JSON napríklad `"time_windows": [{"start": "2026-09-10T14:00:11", "end": "2026-09-10T14:00:13"}]`.

- Pri štvorcoch sa odstránia iba časovo zodpovedajúce merania. Ostatné body v tej istej bunke ostanú.
- Pri úsekoch sa vypočíta poloha oboch hraníc na každej trase vrátane interpolácie cez medzery. Všetky dotknuté úseky sa vylúčia zo spoločnej trasy. Ďalšie úseky si zachovajú čísla a výrez sa nebude dopĺňať ako prázdne meranie.

## Geometria

Veľkosť v metroch musí byť kladná. Predvolená hodnota je 100. Vzdialenosti sa počítajú v S-JTSK (EPSG:5514). [Transformácia](../blood/src/projection.blood) používa WGS84, inverznú Helmertovu transformáciu na Besselov elipsoid a Křovákovo zobrazenie. Parametre prevodu S-JTSK na WGS84 sú posuny 485, 169,5 a 483,8 m, rotácie 7,786, 4,398 a 4,103 oblúkovej sekundy a nulová zmena mierky. Pri návrate k GPS sa spätný odhad spresní numericky.

| Voľba | `zone_mode` | Súradnice |
|---|---|---|
| Úseky po trase | `segments` | Interpolovaný začiatok úseku |
| Štvorce · stred | `center` | Stred bunky |
| Štvorce · prvý bod | `original` | V zónach prvý bod vybranej kombinácie. Vo frekvenčnom exporte prvý zostávajúci bod bunky ako spoločná poloha zóny. |

Mriežka používa celočíselné indexy `floor(x / veľkosť)` a `floor(y / veľkosť)` aj pre záporné súradnice. Štandardné spracovanie vráti aj rozsah mriežky v metroch, teoretický počet buniek v ohraničujúcom obdĺžniku a podiel obsadených buniek.

Úseky sa číslujú od `segment_0` podľa kumulatívnej vzdialenosti. Každý vstupný súbor predstavuje samostatnú trasu. [Spojenie trás](../blood/src/route.blood) zohľadňuje oba smery a berie vzorky podľa prejdenej vzdialenosti, aby opakované GPS body pri státí neskresľovali polohu. Pri hľadaní zhodných bodov používa toleranciu 75 m. Overí aj priebeh celého navrhnutého prekrytia, aby samotná križovatka nespojila dve odlišné cesty. Najmenej 90 % kontrolných bodov musí byť do 150 m a žiadny nesmie prekročiť 300 m. Nadväzujúce merania môžu byť pripojené cez koncové body. Medzery sa zachovajú aj pri vypnutom dopĺňaní.

Ak niekoľko trás začína v rovnakej milisekunde, pri spájaní sa najskôr použije najdlhšia z nich. Pri rovnakej dĺžke rozhodujú súradnice v poradí jazdy. Výber súborov tak neovplyvní geometriu súčasne začínajúcich trás. Pôvodné poradie riadkov stále rozhoduje o číslovaní zlúčenej tabuľky a výbere medzi meraniami s rovnakým časom a signálom. Ak čas chýba, zachová sa poradie výberu.

Poloha `segment_0` zodpovedá začiatku spoločnej trasy vo vzdialenosti 0 m. Pri zázname v opačnom smere to môže byť posledné platné meranie. Súradnice pre CSV sa zaokrúhľujú na šesť desatinných miest až po výpočte geometrie.

**Rozdelenie jedného merania do viacerých súborov môže posunúť hranice úsekov.** Ak potrebuješ pri porovnaní zachovať presne tie isté úseky, zachovaj pôvodné rozdelenie trás. Pri štvorcoch je mriežka pevná.

## Filtre operátorov

Na webe aj v desktope je pri novej úlohe zoznam filtrov prázdny. V kroku **Súbory → Filtre** pridaj jeden alebo viac vlastných súborov TXT. Pravidlá môžeš prezerať, zapínať, vypínať a odoberať. Odobratie zo zoznamu ponechá súbor na disku. Po zmene zopakuj kontrolu dát.

Bez filtrov vychádza priradenie siete z merania. Pri kontrole frekvencií zostáva v platnosti oprava MNC podľa PLMN. V starších inštaláciách môžu zostať priečinky s pravidlami. Aplikácia ich neprezerá.

V CLI použi napríklad `"filter_paths": ["moje-lte.txt", "moje-5g.txt"]`. Prázdny zoznam `[]` vypne všetky filtre. Ak pole chýba alebo má hodnotu `null`, režim Frekvencie ešte prijíma výslovne uvedené cesty v starších poliach `frequency_lte_filter_paths` a `frequency_5g_filter_paths`. Inak sa žiadne pravidlo nepoužije.

Nasledujúci príklad slúži iba na vysvetlenie zápisu TXT. Frekvencie a operátora nahraď aktuálnymi hodnotami pre svoje meranie.

```txt
<Query>("MCC" = 231 AND "MNC" = 1);
 ("Frequency" = 2110000000-2130000000) OR
 ("Frequency" = 806000000 AND "MCC" = 231 AND "MNC" = 3)
</Query>
```

Prvá bodkočiarka oddeľuje priradenia od podmienok. V rámci jednej skupiny musia platiť všetky podmienky. Medzi skupinami stačí jedna zhoda. Zhodné pravidlo s najväčším počtom podmienok má prednosť. Pri rovnosti rozhoduje názov súboru. Interval `[od, do)` zahŕňa začiatok a vylučuje koniec. Obrátené hranice sa vymenia, zhodné znamenajú presnú rovnosť.

- V **zónach** vznikne jeden upravený riadok pre každú kombináciu priradených hodnôt víťazného pravidla. Voľba **Ponechať aj pôvodné riadky** pridá k upraveným meraniam aj originály. Riadky bez zhody sa zachovajú.
- Vo **frekvenciách** sa porovná iba zhoda operátora po oprave MNC. Filter meranie neupravuje ani neduplikuje. Pre `Frequency`, `Freq` a `SSRef` sa skúša fyzická frekvencia v Hz. Podmienka `EARFCN` kontroluje príslušný kanál.

## Zóny a pokrytie

V zóne sa merania zoskupia podľa MCC, MNC, frekvencie a PCI. Zápisy rovnakého operátora ako 231/1 a 231/01 sa zjednotia pred priemerovaním a dopĺňaním prázdnych zón. Rovnako sa pri zoskupovaní posudzujú rôzne zápisy čísla kanála a PCI, napríklad `012`, `12` a `12,0`. RSRP sa spriemeruje zo všetkých platných meraní skupiny, SINR z dostupných číselných hodnôt. Pri výbere kombinácie pre operátora platí toto poradie.

1. Prednosť má skupina s priemerným RSRP aspoň **−110 dBm** a zároveň dostupným priemerným SINR aspoň **−5 dB**. Obe hranice sa dajú upraviť.
2. Rozhoduje vyšší priemer RSRP, potom väčší počet meraní, nižšia frekvencia a napokon nižšie PCI.
3. V štatistike sa pri chýbajúcom SINR použije iba prah RSRP. Pri synchronizácii musí mať víťazná skupina aspoň jeden príznak `5G NR = yes`.

### Výstup zón

`*_zones.csv` začína prázdnym riadkom. Na druhom je hlavička. V riadku zostanú metadáta prvého merania víťaznej skupiny, upravené súradnice, priemery s dvoma desatinnými miestami a prípadný príznak `5G NR`. `Riadky_v_zone` uvádza čísla meraní vo víťaznej skupine, `Frekvencie_v_zone` vybranú frekvenciu a počet meraní.

Ak spracuješ výstup zón znova, pôvodné stĺpce `Riadky_v_zone` a `Frekvencie_v_zone` dostanú prvú voľnú príponu od `_2`. Hodnoty z posledného výpočtu sú vždy v stĺpcoch bez prípony. Na nový výpočet priemerov odporúčame použiť pôvodné merania. Export zón už obsahuje iba víťazné skupiny s priemermi.

Štandardný režim zachováva historické číslovanie. Pri hlavičke na prvom riadku je prvé meranie číslo 1. Pri preambule sa pripočíta počet riadkov pred hlavičkou. Existujúci `original_excel_row` možno pri jednom súbore zachovať. Pri viacerých súboroch ide o poradie po zlúčení a časovom zoradení od 1. Pri dávkovom spracovaní môže `excluded_original_rows` vylúčiť vybrané čísla ešte pred filtrami.

**Doplniť prázdne zóny a úseky** vytvorí chýbajúce kombinácie zóna a operátor. Pri úsekoch môžu vzniknúť aj celé chýbajúce úseky cez medzeru. Pri štvorcoch sa dopĺňa v už obsadených bunkách. Generované riadky majú RSRP −174 dBm, prípadne SINR −50 dB a `5G NR = no`, prázdne `Riadky_v_zone` a popis v poslednom stĺpci. Ďalších operátorov zadávaj v tvare `MCC:MNC` alebo `MCC:MNC:PCI` oddelených medzerami, napríklad `231:7 231:8:42`.

`*_stats.csv` má na prvom riadku hlavičku s MNC, MCC a podmienkami pre vyhovujúce a nevyhovujúce zóny. Doplnené zóny sa počítajú medzi nevyhovujúce. V režime NSA LTE sa k predvolenému názvu oboch súborov pridá `_mobile`.

## Frekvencie LTE + 5G

Na spracovanie stačí aj jedna technológia. Zadaj `frequency_mode_enabled` a pre každý prvok `frequency_inputs` cestu `file_path`, technológiu `lte` alebo `5g`, `frequency_column` v Hz a prípadne `plmn_column`. Ukážku obsahuje [frekvencie.json](../examples/frekvencie.json). Hodnota BW v MHz sa pre kompatibilitu v JSON nazýva `frequency_lte_bv_mhz` alebo `frequency_5g_bv_mhz`.

1. Pri PLMN ako `231/02` sa opraví MNC na 2. Automatické hľadanie používa PLMN aj `extra_col_*`. Prázdna hodnota ponechá pôvodné MNC. Konflikt vyriešiš ručným výberom stĺpca pre konkrétne CSV.
2. Pre každú kombináciu zóny, MCC, MNC, technológie a fyzickej frekvencie sa vyberie jeden riadok s najvyšším RSRP. Pri zhode vyhrá prvý v poradí po načítaní a prípadnom časovom zoradení.
3. `Operator_sedi` kontroluje strednú frekvenciu `f`. Pri zapnutých pravidlách musí existovať zhoda a žiadne z priradení nesmie zmeniť MCC alebo MNC. Bez pravidiel zostáva v oboch stĺpcoch CSV kvôli kompatibilite `yes`. Vtedy to znamená prijatie riadka bez kontroly. Z takého exportu sa nedá určiť podiel zhody.
4. `Operator_sedi_BW` kontroluje všetky tri body `f`, `f − BW × 1 000 000` a `f + BW × 1 000 000`. BW je odchýlka **na každú stranu** v MHz. Hodnota sa nedelí dvoma. Pri prázdnom alebo nulovom BW je výsledok rovnaký ako pri kontrole samotného stredu. Vnútro intervalu medzi týmito bodmi sa nekontroluje.

Pri vyššie uvedenom ukážkovom pravidle pre operátora 231/1 a LTE 2112,5 MHz vychádza pri BW 2,5 MHz `yes / yes`. Pri BW 2,6 MHz dolná frekvencia 2109,9 MHz vypadne z pásma a výsledok je `yes / no`.

Výstupy `*_frequencies_lte.csv` a `*_frequencies_5g.csv` majú každý vlastnú zjednotenú hlavičku iba danej technológie. Oba začínajú prázdnym riadkom a hlavičkou aj vtedy, keď pre jednu technológiu neostali merania. Zdrojové GPS sa zachovajú. Za pôvodnými stĺpcami sa pridajú tieto údaje.

| Stĺpec | Význam |
|---|---|
| `Frekvencia_Hz` | Hodnota použitá na zoskupenie |
| `Usek` alebo `Zona` | Spoločný identifikátor pre LTE aj 5G |
| `Usek_latitude`, `Usek_longitude` alebo `Zona_latitude`, `Zona_longitude` | Poloha úseku alebo bunky |
| `Zdrojovy_subor`, `original_excel_row` | Cesta a fyzický riadok pôvodného súboru od 1 vrátane preambuly, hlavičky a prázdnych riadkov |
| `Pocet_merani` | Veľkosť skupiny |
| `Operator_sedi`, `Operator_sedi_BW` | Zhoduje sa operátor v strede a pri zadanom BW |
| `Ostatne_PCI` | Ostatné jedinečné PCI skupiny, číselne zoradené |

Tento režim nepoužíva prahy pokrytia, dopĺňanie prázdnych zón, vlastných operátorov, vylúčenie podľa čísel riadkov ani synchronizáciu NSA LTE.

## Výber stĺpcov pri ukladaní

Otvorte **Výsledky → Uložiť výsledky**. Pri pokrytí sa podľa zobrazenej siete ponúkne **Operátori samostatne** alebo **Najlepší operátor**. Môžete zvoliť aj **Obe možnosti**. [Príklad s počtom riadkov pre každú možnosť](pokrytie.md#uloženie-a-rozsah). Pri každom výstupnom CSV je samostatné tlačidlo **Vybrať stĺpce**.

- **Všetky** vráti úplný zoznam. **Základné** pri pokrytí ponechá identitu siete a zvolené stĺpce signálu. Ak ste hodnotili `SSS-RSRP` a `SSS-SINR`, práve v nich uvidíte aj doplnené hodnoty −175 a −20. Cez **Žiadne** si môžete vybrať vlastný krátky zoznam. Každý súbor s hlavičkou potrebuje aspoň jeden stĺpec.
- Stĺpce nájdete aj podľa slovenského vysvetlenia bez diakritiky. Napríklad `pokryte vonku` vyhľadá `Outside`. Vyhľadávanie len zúži zobrazený zoznam. Do CSV sa uložia všetky zaškrtnuté stĺpce v pôvodnom poradí, vrátane tých mimo vyhľadávania.
- Výber sa používa až pri uložení. Pokojne vynechajte aj údaje potrebné pre filtre. Mapa, [PDF](protokol-pdf.md) a štatistiky používajú kompletný výpočet. Z rovnakého výsledku môžete uložiť ďalšiu kópiu s inými stĺpcami, kým ho nenahradí nový výpočet.
- Pri frekvenciách sa 5G a LTE nastavujú zvlášť, aj keď oba skenery pochádzajú z jedného [SQC](sqc.md). Pri zónach sa zvlášť nastavujú podrobnosti a štatistiky. Vzory XLSX majú pevné bunky.

### Nastavenie pre measure

Do [konfigurácie pokrytia](../examples/pokrytie.json) môžete pridať tieto polia na najvyššej úrovni. Príklad uloží vybrané údaje najlepšej siete za každý úsek. Vzorové meranie 5G má signál `SSS`. Pri vlastnom meraní použite názvy zvolenej dvojice.

```json
{
  "coverage_export": "best_operator",
  "output_columns": {
    "zones": ["ID", "Technology", "MCC", "MNC", "Latitude", "Longitude", "PCI", "Frequency", "SSS-RSRP", "SSS-SINR", "Generated", "Outside", "Inside", "Scope"],
    "stats": ["Technology", "Zones", "Outside_percent", "Inside_percent", "KOD_OBEC", "Scope"]
  }
}
```

Pole `coverage_export` platí pre hodnotenie pokrytia. Predvolená hodnota `operators` uloží operátorov samostatne. `best_operator` aj pôvodné `any_network` uložia vždy [najlepšiu sieť za miesto a technológiu](pokrytie.md#uloženie-a-rozsah) a spoločný súhrn. Hodnota `both` zahrnie obe možnosti. V CSV zostáva označenie `Scope=any_network` pre existujúce filtre. V súhrne JSON sú `coverage_stats` pre operátorov, `overall_coverage` pre spoločné pokrytie a pri dostupných kódoch `municipal_coverage` pre obce.

Pre [frekvencie](../examples/frekvencie.json) sú polia nasledujúce.

```json
{
  "output_columns": {
    "frequencies_5g": ["MCC", "MNC", "Frekvencia_Hz", "Operator_sedi_BW"],
    "frequencies_lte": ["MCC", "MNC", "Frekvencia_Hz", "Operator_sedi", "Operator_sedi_BW"]
  }
}
```

Použite presné názvy hlavičiek z úplného CSV daného režimu. Ponechaním poľa mimo konfigurácie zachováte všetky stĺpce daného súboru. Prázdny zoznam, duplicitný výber alebo neznámy názov v príslušnom výstupe zastaví uloženie. Poradie určuje pôvodná hlavička.

## Mapa meraní a výsledkov

Na karte **[Mapa](mapa.md)** otvor **Merania** aj pred spustením výpočtu. **Výsledky** obsahujú polohy a hodnoty posledného úspešného výpočtu. Prepínač **Obe vrstvy** pridá k výsledku modré body z pôvodných meraní. Pri zmene vstupov obnov merania a zopakuj výpočet. Podklad Slovenska aj metrickú mriežku môžeš nezávisle vypnúť.

Mapa používa S-JTSK s rovnakou mierkou na oboch osiach. Mierka vľavo dole zodpovedá vzdialenosti medzi čiarami pomocnej mriežky. Kruhy označujú úseky a štvorce zóny. Značka má veľkosť vhodnú na čítanie. Samostatný obrys ukazuje hranice štvorca v nastavenej veľkosti aj pri umiestnení značky na prvom bode. Prázdne miesta medzi bodmi sa nespájajú čiarou.

- Pri **zónach** je každá vrstva jedným operátorom. Farba vychádza z rovnakých podmienok ako štatistika vrátane kontroly NSA LTE. Dutá značka označuje vygenerovaný riadok. Chýbajúce meranie nemá skutočnú hodnotu signálu.
- Pri **frekvenciách** vyberieš technológiu aj operátora. Jeden bod spája všetky frekvencie v danej zóne. Zobrazuje najsilnejšie RSRP a počet zhôd v strede aj v celom BW. Farba rozlišuje zhodu všetkých, niektorých alebo žiadnej z frekvencií podľa `Operator_sedi_BW`. Pri vypnutých filtroch sú body neutrálne.
- Pri zmene vrstvy sa zachová číslo úseku alebo bunka mriežky. Ak tam iný operátor nemá bod, aplikácia vyberie najbližšiu dostupnú polohu. Pri súradniciach je tlačidlo na ich skopírovanie. Šípky ← a → prechádzajú body v poradí úsekov alebo podľa indexov buniek.

## Súhrn spracovania

V štandardnom režime má položka `operator_stats` pre každú dvojicu MCC/MNC počet vyhovujúcich a nevyhovujúcich zón (`good`, `bad`). Vo frekvenčnom režime má `frequency_stats` pre každú technológiu počet riadkov (`rows`), zhôd strednej frekvencie (`matching`) a zhôd všetkých troch kontrolných bodov (`matching_bw`). Z týchto údajov vznikajú tabuľky v aplikácii.

V JSON vracia `exported_rows` skutočný počet dátových riadkov zón alebo súčet oboch frekvenčných exportov. `generated_rows` počíta doplnené riadky a `exported_zones` počet rôznych zón vo výsledných CSV. Pôvodné polia `total_zone_rows` a `unique_zones` ostali kvôli kompatibilite a môžu uvádzať menej položiek ako export s dopĺňaním. `corrected_mnc` udáva počet opravených MNC pred zoskupením. `excluded_measurements` a `excluded_zones` sa týkajú časových výrezov.
