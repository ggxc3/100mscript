# Mapa meraní a výsledkov

[Začiatok](../README.md) · [Pokrytie](pokrytie.md) · [Pôvodné zóny a frekvencie](spracovanie.md)

Mapu nájdete v **Zónach a meraniach** aj vo **Výsledkoch** protokolu obce a stanovíšť. Pri protokoloch môžete vybrať čas priamo nad ich vlastnými meraniami cez **Vybrať na mape** v časti **Časové intervaly** (na webe **Časové úseky**). V kroku **Súbory** použite **Ukázať na mape** (pri menšom okne **Mapa**). CSV alebo [SQC](sqc.md) môžete pretiahnuť aj priamo na mapu. Pri CSV stačia na základnú kontrolu dva stĺpce GPS. Ak úloha využíva obe technológie z jedného SQC, v zozname meraní ich odlíšite podľa označenia LTE a 5G NR. Otvorenie mapy nič neexportuje.

| Pohľad | Čo skontroluješ |
|---|---|
| **Merania** | Kde sa meralo a čo prístroj zapísal do každého riadka pred filtrami, výrezmi, opravou siete a priemerovaním. |
| **Výsledky** | Ako dopadol posledný úspešný výpočet. Vyber sieť, prípadne aj technológiu a prostredie **Vonku** alebo **Vnútri**. |
| **Obe vrstvy** | Kde sa voči výsledkom nachádzajú pôvodné merania. Modré body vyberáš v časti **Vstupné CSV**. Zvolená sieť výsledku sa tým nemení. |

V kroku **Výsledky** vyberte riadok siete alebo **Pozrieť na mape**. Odtiaľ môžete prepnúť na **Obe vrstvy**. Ak je tlačidlo nedostupné, skontroluj, či výpočet vytvoril aspoň jeden bod a či sa nezmenili vstupné súbory alebo mapovanie stĺpcov. Po úprave CSV na disku použi kruhovú šípku pri nadpise a výpočet zopakuj. Aplikácia pri čítaní porovnáva cesty, nastavenia importu, veľkosť a čas poslednej úpravy súborov. Zmeny obsahu so zachovanou veľkosťou a časom úpravy takto nemusí rozpoznať.

## Ako upraviť mapu pre protokol

1. V **Výsledkoch** použite **Na mape** pri položke [Aspoň jedna sieť](pokrytie.md#aspoň-jedna-sieť) alebo vyberte konkrétneho operátora. Skontrolujte technológiu a voľbu **Vonku** alebo **Vnútri**. Prepínač **Obe vrstvy** ukazuje pôvodné merania nad vrstvou výsledkov. Spoločné pokrytie operátorov vyberáte samostatne.
2. Priblížte miesto a otvorte **Vzhľad** vedľa prepínača názvov. V pohľade **Obe vrstvy** si vyberte, či upravujete výsledky alebo merania. Obe vrstvy môžu mať odlišné značky.
3. Vyberte kruh, elipsu, štvorec, kosoštvorec alebo trojuholník. Pomocou plus a mínus nastavte šírku a lem značky. Pri elipse má výška samostatné nastavenie. **Auto** vráti automatický tvar a veľkosť.
4. V časti **Natočenie podľa trasy GPS** zvoľte **V smere** alebo **Kolmo 90°**. Prvá voľba zarovná dlhšiu os elipsy alebo špičku trojuholníka so smerom jazdy. Druhá ich otočí o 90° doprava. Ak chcete úzke priečne značky cez cestu, skúste elipsu so šírkou 24 a výškou 6. Pri oboch voľbách použije **Auto** elipsy. **Pevné** vypne natáčanie. Na kruhoch otočenie nevidno.
5. V časti **Farba na mape** najprv zvoľte, čo chcete prefarbiť, napríklad **Nevyhovuje**. Vyberte vzorku alebo zadajte kód, napríklad `#AD304B`, a stlačte **Použiť**. Farby mriežky, tunelov a referenčných zón sú dostupné, keď sú príslušné vrstvy zapnuté.
6. Pod paletou môžete upraviť hranice a krytie výplne zón, stavové značky aj zvýraznenie výberu. V menšom okne sa pravý panel posúva. **Obnoviť pôvodný vzhľad** vráti predvolené značky a farby.
7. Vyberte **Protokol PDF**. Ak ste mapu otvorili z formulára protokolu, použite **Použiť mapu v PDF**. Pri voľbe **Podľa tabuliek** sa rovnaký výrez a vzhľad použijú pre všetky siete a technológie. Ak potrebujete len zvolenú vrstvu, vyberte **Iba aktuálna mapa**. [Návod na uloženie](protokol-pdf.md).

Smer sa určuje zo susedných odlišných polôh GPS v poradí jazdy. Na zákrute sa berie do úvahy príchod aj odchod. Ak prístroj na jednej polohe zaznamená viac lúčov 5G, značky dostanú rovnaký smer aj pri rôznom poradí časov jednotlivých lúčov. Samostatné jazdy ani úseky oddelené časovým výrezom sa pri určovaní smeru výsledkov nespájajú.

Pri meraniach sa vychádza z pôvodnej stopy, pri výsledkoch z prijatých meraní. Pri vrstve **Aspoň jedna sieť** sa použije smer [najlepšieho operátora daného miesta](pokrytie.md#uloženie-a-rozsah). Jeho kód aj namerané hodnoty uvidíte v detaile bodu. Samostatná indikácia NR odvodená z LTE používa prvý dostupný smer v mieste. Bez zistiteľného smeru zostane značka neotočená. Pri výsledkoch pevných stanovíšť sa prepínač nezobrazuje.

Vzhľad sa mení pre celú zvolenú vrstvu alebo kategóriu. Súradnice meraní, rozmery hodnotených miest, výsledky a hodnotené časové úseky ostávajú rovnaké. Zmenenú mapu si uchováte uložením protokolu.

## Freemap Slovensko

**Na desktope** je Freemap súčasťou balíka. Funguje bez internetu aj pri prvom spustení. Všetky obrazovky používajú rovnaký podklad.

**Na webe** sa pri prvom zobrazení stiahnu potrebné oblasti. Prehliadač ich uloží do svojho úložiska. Pri návrate do rovnakého výrezu aplikácia znova využije aj pripravený podklad v pamäti. Značky, nastavenia a výsledky vykreslí podľa aktuálnej úlohy. Pri presune do nového regiónu alebo výraznom priblížení môže potrebovať ďalší súbor. Pred cestou si môžete [uložiť celé Slovensko](web.md#práca-bez-internetu).

- **Priblížte sa kolieskom** nad miestom, ktoré vás zaujíma. Postupne sa zobrazia ďalšie cesty, železnice, turistické trasy, potoky, vrstevnice, budovy, zastávky a orientačné body. Ikona zemegule zobrazí celé Slovensko. Kláves **0** vás vráti k bodom.
- **Tunely** zvýrazní tunely fialovou čiarou a označí portály. Pri výbere času môžete kliknúť aj na čiaru. [Ako skontrolovať prejazd](#prejazd-tunelom).
- **Názvy** skryje alebo zobrazí popisy a orientačné značky. Ak sa na jednom mieste stretáva veľa názvov, prednosť dostanú body merania a výber prejazdu.
- **Zóny a mriežka** vychádzajú z údajov úlohy. Pri výpočte pre obec alebo územie stále treba dodať požadovanú mriežku. Podklad Freemap neposkytuje počty obyvateľov pre výpočet pokrytia.

Aplikácia neodosiela merania ani výsledky na server. Web si zo svojho hostingu vyžiada chýbajúce súbory mapy. Podľa ich názvov sa dá nepriamo odhadnúť zobrazovaná oblasť. Ak chcete pracovať úplne bez siete, uložte celý podklad a odpojte internet alebo použite desktopovú aplikáciu.

## Prvá skúška

1. Vyber **Trasa alebo štvorce**. Pridaj [meranie_5g.csv](../examples/meranie_5g.csv) a otvor **Ukázať na mape → Merania**. Uvidíš štyri polohy. Prvý bod má výkon −92 dBm a je na druhom riadku CSV.
2. Vráť sa cez **Esc**. Pri 5G SA nechaj prahy −110 dBm a −5 dB, dĺžku úseku 100 m a nechaj zoznam filtrov prázdny. Stlač **Skontrolovať dáta**, prejdi do nastavení a vyber **Vypočítať výsledky**. Vznikne päť úsekov. Dve susedné merania môžu patriť do jedného úseku a dlhšia medzera v jazde môže obsahovať úseky bez merania.
3. Otvor **Výsledky → Pozrieť na mape → Obe vrstvy**. Pre sieť 231/1 vyber prvý úsek. Uvidíš výsledok −91 dBm z dvoch vzoriek. Kliknutím na modrý bod sa vrátiš k jednotlivému meraniu. Duté značky na úsekoch 2 a 3 znamenajú doplnené riadky.
4. Ak chceš skontrolovať štvorce, zmeň geometriu na **Štvorce · stred** a ešte pred ďalším spracovaním otvor **Mapa → Merania → Zóny**. Na mape sa objavia hranice štvorcov s pôvodnými bodmi.

## Výber časového výrezu

1. V kroku **Súbory** pridajte meranie s polohou a časom a otvorte **Vybrať na mape** v časti **Časové intervaly** (na webe **Časové úseky**). Ak už máte otvorenú mapu meraní alebo výsledkov, vyberte **Vybrať časový výrez** na desktope alebo **Vynechať časový úsek** na webe. Zobrazia sa pôvodné GPS body pred filtrami. Výber sa dá urobiť aj pred prvým výpočtom.
2. Kliknite na bod **A** a potom na bod **B**. Aplikácia zoradí časy od skoršieho po neskorší a vyznačí oranžovou body v tomto intervale. Pri oboch hraniciach vidíte dátum, čas, zdrojový súbor a riadok. Ak ste cez miesto išli viackrát, šípkami pri **Čas na mieste** zvoľte správny prejazd.
3. Skontrolujte trvanie. Cez **Zmeniť** môžete vybrať iný začiatok alebo koniec. **Znova** odstráni obe značky. **Zrušiť výber** alebo Esc ponechá pôvodné intervaly bez zmeny.
4. Na desktope stlačte **Potvrdiť výrez**, na webe **Pridať úsek** alebo **Zmeniť úsek**. Potom skontrolujte dáta. Výrez sa uplatní pri ďalšom výpočte. Pôvodný CSV aj predchádzajúci výsledok ostanú zachované. Pre ďalší výrez použite znova **Vybrať na mape**. Na úpravu existujúceho intervalu slúži **Zmeniť na mape**. Pri ručnom zadávaní potvrďte **Použiť interval**.

**Čo sa vynechá?** Časový interval platí pre všetky spracované siete a súbory vrátane oboch okamihov. Výber súboru alebo siete v bočnom paneli pomáha nájsť polohu a pri zmene vynuluje rozpracovaný výber. Na trase sa vynechajú celé dotknuté úseky vrátane medzier, takže výsledok môže zasiahnuť aj ďalšie body týchto úsekov. Oranžové body ukazujú časový rozsah pred výpočtom. Voľby **Od úseku** a **Po úsek** samostatne určujú, ktoré čísla úsekov sa majú spracovať.

**Keď chýba čas.** Potrebujete stĺpce `Date` a `Time` alebo `UTC`. Sivý bod bez času sa nedá zvoliť ako hranica. Pri výpočte pokrytia v obci, štvorcoch a na stanovištiach aktívny výrez vyradí aj merania bez použiteľného času. Ak sa CSV medzi načítaním a potvrdením zmenilo, obnovte merania kruhovou šípkou a vyberte body znova.

## Prejazd tunelom

1. Zapnite **Tunely** a priblížte sa k trase. Fialová prerušovaná čiara znázorňuje tunel, malé štvorce označujú jeho portály. Body merania sa kreslia nad touto vrstvou. Tunely sú dostupné aj bez internetu.
2. Otvorte **Časový výrez**. Ak už máte rozpracované hranice, stlačte **Znova**. Kliknite na názov tunela alebo na jeho čiaru medzi portálmi. Kliknutie na bod merania má prednosť a vyberie jeden čas ručne.
3. Vpravo skontrolujte oba riadky CSV, trvanie a čas prejazdu. Pri viacerých prejazdoch šípky pri **Prejazd** zmenia obe hranice spoločne. Pri tuneli s dvoma súbežnými rúrami s rovnakým názvom a blízkymi portálmi sa ponúknu prejazdy v oboch smeroch. Cez **Zmeniť** upravíte jednotlivú hranicu ručne.
4. Až **Použiť časový výrez** aktivuje interval. Platia rovnaké pravidlá ako pri výbere dvoch bodov, vrátane vynechania oboch hraničných okamihov vo všetkých spracovaných sieťach a celých dotknutých úsekov na trase.

**Ako vznikne návrh?** Aplikácia hľadá dva po sebe idúce GPS záznamy s rastúcim časom z rovnakého súboru a rovnakej siete pri opačných portáloch. Ak sieť chýba, porovnáva spolu záznamy bez siete. Medzi nimi môžu byť záznamy inej siete. Pre návrh sa prehľadáva okolie do 250 m zvonku pri každom portáli. Táto vzdialenosť slúži iba na hľadanie dvojice. Výpočet pokrytia ju nepoužíva.

Body pred tunelom a za ním môžu zahŕňať aj krátku časť jazdy mimo tunela. Návrh neoveruje skutočný prejazd. Ak chýba čas, trasa vedie po súbežnej ceste alebo vhodná dvojica chýba, vyberte vlastné body A a B. Aplikácia nedopočítava polohy ani čas podľa rýchlosti.

## Ako čítať mapu

- **Hľadanie podľa CSV.** Na mape výsledkov vyberte sieť. Vpravo pod sieťami, na webe v záložke **Detail**, zadajte číslo zóny, úseku alebo stanovišťa a stlačte Enter alebo **Nájsť**. Ak číslo v danej sieti chýba, ostane v poli na opravu. Vyhľadať môžete aj zónu s výsledkom **Bez meraní**. Pri úprave čísla slúžia šípky a nula na písanie. Esc najprv ukončí úpravu poľa. Pri štvorcoch určených dvojicou súradníc vyberte miesto kliknutím.
- **Pohyb po mape.** Šípky ← a → prechádzajú body. Tlačidlá + a − menia mierku, nula vráti celý výrez. Prepínanie sietí a hodnotenia **Vonku** či **Vnútri** zachová ručne zvolenú polohu mapy.
- **Pokrytie.** Plná značka s bodkou znamená vyhovujúce meranie. Pomlčka označuje nesplnenú podmienku, dutá značka chýbajúce meranie. Vpravo porovnajte výkon s minimom, kvalitu a pri NSA aj potvrdenie cez LTE. Pri agregovanom výsledku sa uvádza počet vzoriek a pôvod prvej vzorky výhernej skupiny.
- **Návrat k meraniu.** V kontrole dát môžete pri príklade riadka bez siete vybrať ikonu polohy. Mapa otvorí pôvodné meranie na danom riadku, ak má použiteľnú polohu. Tlačidlom **Späť na kontrolu** sa vrátite k problému.

- **Bod z CSV** má uvedený zdrojový súbor, fyzický riadok a súradnice. Podľa dostupných stĺpcov pribudne čas, MCC/MNC, výkon, SINR, PCI a frekvencia alebo číslo kanála. Pri jednej polohe môže byť viac vzoriek. Opakovaným kliknutím sa medzi nimi prepneš.
- **Farba vstupného bodu** je pomôcka na orientáciu v sile signálu. Rozhrania sú −120, −105 a −90 dBm. Sivá značí chýbajúci výkon. Voľba **Jedna farba** stupnicu vypne. O vyhovení rozhodujú nastavenia výpočtu.
- **Výsledok zóny alebo úseku** používa rovnaké rozhodnutie ako export. Pri pokrytí zelená značí vyhovujúci výsledok a červená nevyhovujúci. Dutá značka patrí doplnenému riadku. V detaile 5G NSA skontroluj aj príslušné LTE. Pri frekvenciách vidíš najsilnejší signál i jednotlivé frekvencie so zhodou v strede a na okrajoch pásma.
- **Štvorce** majú hranice v S-JTSK podľa nastavenej veľkosti aj v režime s prvým bodom. **Stanovištia** ukazujú vo výsledkoch stred a kruh podľa nastaveného polomeru. Stred závisí od spracovaných vzoriek. Medzi samostatnými bodmi mapa nedokresľuje odhadovanú trasu.
- **Územie** používa 100 m štvorce definičného súboru v UTM 34N. V pohľade **Merania** alebo **Obe vrstvy** zapni **Zóny**. Kliknutím do plochy štvorca zistíš ID, počet obyvateľov a kód obce, ak je uvedený. Pri meraní mimo výberu sa zobrazí upozornenie. Tlačidlo **Celá mriežka** zobrazí celý výber aj bez meraní. Pri veľkom oddialení sa obrysy skryjú, aby mapa zostala čitateľná.
- **Mriežka s ikonou mriežky** je pravouhlá pomôcka na meranie vzdialeností. Jej rozstup zodpovedá mierke vľavo dole. Voľba **Zóny** zobrazuje skutočnú geometriu použitú pre daný režim. UTM štvorce môžu byť voči pomocnej mriežke pootočené.

**Príklad obce.** Definičný súbor má tri zóny. Platné merania zasiahli iba prvé dve. Tretia je v náhľade, do výpočtu za navštívené zóny nevstupuje. Ak v prvej zóne chýba meranie jednej hodnotenej siete, táto sieť tam má doplnený riadok a do štatistiky vstupuje ako nepokrytá. Podrobnosti vysvetľuje [metodika pokrytia](pokrytie.md).

## Ovládanie

| Ovládanie | Čo urobí |
|---|---|
| Klik na bod alebo plochu výsledku | Otvorí podrobnosti. Pri súradniciach bodu je tlačidlo na ich skopírovanie. |
| ← a → | Prejde na predchádzajúci alebo ďalší viditeľný záznam. |
| Koliesko alebo gesto priblíženia | Zmení mierku okolo kurzora. Ťahaním posunieš mapu. |
| **+** a **−** | Priblížia vybraný bod alebo oddialia mapu. |
| **0** alebo ikona rohov | Prispôsobí pohľad zobrazeným údajom. Zemeguľa zobrazí celé Slovensko. |
| **Názvy** | Skryje alebo zobrazí texty a orientačné body. Cesty, budovy a plochy zostanú na mape. |
| **Tunely** | Zapne alebo vypne zvýraznenie tunelov a výber prejazdu cez ich názov alebo čiaru. |
| **Esc** | Zruší rozpracovaný výber času. Pri bežnom prezeraní sa vráti na stránku, z ktorej ste otvorili mapu. |

Zmena zobrazenia, výber zdrojového CSV a prepnutie siete v mape nemenia štatistiku. Na trase môžeš výslovne nastaviť rozsah úsekov alebo pripraviť časový výrez pre ďalší výpočet podľa [návodu k trase](pokrytie.md#trasa-a-mapa).

### Keď body chýbajú

Skontroluj výber CSV a siete na pravej strane. Počet preskočených GPS zahŕňa chýbajúce alebo neplatné polohy, dvojicu 0 a 0 a súradnice mimo rozsahu zemepisnej šírky a dĺžky. Stĺpce s názvami Latitude alebo Lat a Longitude, Lon alebo Lng aplikácia hľadá automaticky. Vlastné názvy vyber na karte **Mapovanie**. Pri chybnom CSV sa chyba zobrazí pri súbore a ostatné čitateľné súbory zostanú na mape. Pri veľkom počte bodov na jednom pixeli sa časť značiek pri kreslení prekryje. Údaje zostávajú dostupné cez šípky.

## Podklad Slovenska

Aplikácia obsahuje mapu z [vektorového exportu Freemap Slovensko V5](https://www.freemap.sk/?tip=exports) z 22. decembra 2026. Zo zvolených prvkov skladá vlastný svetlý a tmavý podklad. Reliéf je orientačné tieňovanie odvodené z vrstevníc. Vzhľad a rozsah detailov sa môžu líšiť od webovej mapy Freemap Outdoor. Letecké snímky ani živé vrstvy nie sú súčasťou tejto mapy. Za hranicami Slovenska môže podklad chýbať. Obsah sa aktualizuje s novým zostavením aplikácie.

Mapové údaje © [Freemap Slovakia](https://www.freemap.sk/) a [OpenStreetMap contributors](https://www.openstreetmap.org/copyright). [Odvodená databáza](../assets/freemap) je sprístupnená pod licenciou [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Každý archív obsahuje `ODbL.txt` s pôvodom a kontrolným súčtom vstupu.

[Vrstva na výber tunelov](../assets/tunely.json) pochádza z [výrezu Geofabrik](https://download.geofabrik.de/europe/slovakia.html) z 18. decembra 2026 pod licenciou ODbL 1.0. Obsahuje vybrané cestné a koľajové línie s označením `tunnel=yes`. Samostatné rúry môžu byť zakreslené osobitne. Táto vrstva zachováva oba portály aj pri prechode cez okraje dlaždíc. Preto sa zoznam zvýraznených tunelov môže líšiť od základnej kresby.

### Obnova podkladu pre vývojára

Bežné zostavenie používa pripravené archívy v `assets/freemap/`. Pri obnove rozbaľte [mapu Slovensko V5](https://download.freemap.sk/LocusMap/freemapV5-slovakia.zip) mimo repozitára. Freemap na rovnakej adrese priebežne vydáva novšie dáta. Použitý súbor `freemapV5-slovakia.osm.map` má SHA-256 `f22150c3d0b9e37fe24209b37b04b95e73bdbf3c3e747eac9af1e30498cbd7b3`.

```sh
python3 scripts/build.py freemap
./target/release/build_freemap \
    /cesta/freemapV5-slovakia.osm.map target/nova-mapa
cp target/nova-mapa/freemap-*.zip assets/freemap/
python3 scripts/build.py desktop
blood test --frozen --offline --release -k Freemap
```

[Generátor](../scripts/freemap/src/main.blood) potrebuje prázdny alebo nový výstupný priečinok. Po aktualizácii skontrolujte dátum zdroja, nové kontrolné súčty a zobrazenie miest aj tunelov. Aplikáciu potom zostavte znova. Desktop ukladá podklad do balíka zdrojov. Web ho pri zostavení rozdelí na časti.

[Formát](../blood/cartography/src/atlas.blood) používa EPSG:5514. Dlaždice majú názov `úroveň/x/y`. Úrovne 0 až 2 obsahujú prehľad Slovenska, regióny a ulice. Úroveň 3 dopĺňa budovy, chodníky a body záujmu. Úroveň 4 obsahuje jemné vrstevnice. Úrovne 5 až 7 obsahujú tieňovanie, úroveň 8 predpočítané plochy pri pohľade na celé Slovensko. Súbor `ODbL.txt` je v každej časti rovnaký.

Každý vektorový záznam obsahuje typ prvku, dĺžku názvu UTF-8 v bajtoch a počet vrcholov v poradí `<BBH`. Za názvom je prvý bod ako dvojica `<HH` od juhozápadného rohu dlaždice. Ďalšie dvojice sú rozdiely súradníc voči predchádzajúcemu bodu, kódované pomocou ZigZag po sedembitových skupinách od najmenej významnej. Najvyšší bit bajtu označuje pokračovanie. Prstence plôch sa uzatvárajú pri kreslení. [Príprava balíka](../scripts/resources.py) a [overenie výsledku](../scripts/smoke_package.py) kontrolujú dlaždice použité v aplikácii.

### Obnova zvýraznenia tunelov

Stiahnite [pôvodný verejný výrez](https://download.geofabrik.de/europe/slovakia/slovakia-261218.osm.pbf) a pripravte samostatné prostredie Python 3.12. Použitý vstup má SHA-256 `0df38aa2d6a5be429f948fa69ed95e7fbf7d88f4fe6fe128cd1587ee3a8c4097`.

```sh
python3.12 -m venv .venv-map
.venv-map/bin/python -m pip install osmium==4.4.0 pyproj==3.8.0 shapely==2.2.0
.venv-map/bin/python scripts/build_tunnels.py slovakia-261218.osm.pbf assets/tunely.json
blood test --frozen --offline --release -k tunnel
```
