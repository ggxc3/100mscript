# Mapa meraní a výsledkov

[Začiatok](../README.md) · [Pokrytie](pokrytie.md) · [Pôvodné zóny a frekvencie](spracovanie.md)

Pre mapu zvoľte na úvode **Zóny a merania**. Pri protokoloch môžete vybrať čas priamo nad ich vlastnými meraniami cez **Čas → Vybrať na mape**. V kroku **Súbory** použite **Ukázať na mape** (pri menšom okne **Mapa**). CSV môžete pretiahnuť aj priamo na mapu. Na základnú kontrolu stačia dva stĺpce GPS. Otvorenie mapy nič neexportuje.

| Pohľad | Čo skontroluješ |
|---|---|
| **Merania** | Kde sa meralo a čo prístroj zapísal do každého riadka pred filtrami, výrezmi, opravou siete a priemerovaním. |
| **Výsledky** | Ako dopadol posledný úspešný výpočet. Vyber sieť, prípadne aj technológiu a prostredie **Vonku** alebo **Vnútri**. |
| **Spolu** | Kde sa voči výsledkom nachádzajú pôvodné merania. Modré body vyberáš v časti **Vstupné CSV**. Zvolená sieť výsledku sa tým nemení. |

V kroku **Výsledky** vyberte riadok siete alebo **Pozrieť na mape**. Odtiaľ môžete prepnúť na **Spolu**. Ak je tlačidlo nedostupné, skontroluj, či výpočet vytvoril aspoň jeden bod a či sa nezmenili vstupné súbory alebo mapovanie stĺpcov. Po úprave CSV na disku použi kruhovú šípku pri nadpise a výpočet zopakuj. Aplikácia pri čítaní porovnáva cesty, nastavenia importu, veľkosť a čas poslednej úpravy súborov. Zmeny obsahu so zachovanou veľkosťou a časom úpravy takto nemusí rozpoznať.

## Ako zmeniť podklad

V riadku **Podklad** si vyberte mapu. Body, hranice, výsledky a rozpracovaný výber času ostanú zachované aj pri zmene podkladu.

| Voľba | Čo sa zobrazí |
|---|---|
| **Freemap → Zapnúť Freemap** | Farebná mapa Freemap Outdoor s reliéfom, vrstevnicami, cestami a trasami. Vyžaduje internet. Názvy sú súčasťou obrázkov. |
| **Offline** | Vstavaná mapa Slovenska. Funguje aj bez pripojenia. Tlačidlo **Názvy** skryje alebo zobrazí texty. |
| **Bez mapy** | Vidíte len údaje, prípadne zóny a pomocnú mriežku. |

Mapa sa prvýkrát otvorí v režime **Offline**. Voľba **Freemap** najprv vysvetlí pripojenie. Až po potvrdení sa aplikácia pripojí na server Freemap. Z požadovaných častí mapy vie prevádzkovateľ určiť prezeranú oblasť a priblíženie. Súbory, jednotlivé GPS záznamy, časy, siete a výsledky aplikácia neodosiela. Po odchode z online mapy sa opäť použije offline podklad.

**Ak Freemap neodpovedá**, pokračujte na offline mape. Tlačidlo **Skúsiť znova** obnoví pripojenie. Pri hlásení o obmedzení počtu požiadaviek skúste pripojenie neskôr. Na prepnutie podkladu nemusíte opakovať výpočet.

**Pred nasadením** žiada Freemap vývojárov [vopred kontaktovať prevádzkovateľa](https://www.freemap.sk/?tip=exports) na freemap@freemap.sk. Online mapa © Freemap Slovakia a [© OpenStreetMap contributors](https://www.openstreetmap.org/copyright). Pri mape vidíte aj zdroj výškopisu pre zobrazenú oblasť. Pri viacerých zdrojoch prejdite myšou nad **Výškopis** a kliknutím otvoríte [zoznam zdrojov](https://outdoor.tiles.freemap.sk/licenses).

## Prvá skúška

1. Vyber **Trasa alebo štvorce**. Pridaj [meranie_5g.csv](../examples/meranie_5g.csv) a otvor **Ukázať na mape → Merania**. Uvidíš štyri polohy. Prvý bod má výkon −92 dBm a je na druhom riadku CSV.
2. Vráť sa cez **Esc**. Pri 5G SA nechaj prahy −110 dBm a −5 dB, dĺžku úseku 100 m a vypni automatické filtre. Stlač **Skontrolovať dáta**, prejdi do nastavení a vyber **Vypočítať výsledky**. Vznikne päť úsekov. Dve susedné merania môžu patriť do jedného úseku a dlhšia medzera v jazde môže obsahovať úseky bez merania.
3. Otvor **Výsledky → Pozrieť na mape → Spolu**. Pre sieť 231/1 vyber prvý úsek. Uvidíš výsledok −91 dBm z dvoch vzoriek. Kliknutím na modrý bod sa vrátiš k jednotlivému meraniu. Duté značky na úsekoch 2 a 3 znamenajú doplnené riadky.
4. Ak chceš skontrolovať štvorce, zmeň geometriu na **Štvorce · stred** a ešte pred ďalším spracovaním otvor **Mapa → Merania → Zóny**. Na mape sa objavia hranice štvorcov s pôvodnými bodmi.

## Výber časového výrezu

1. V kroku **Súbory** pridajte meranie s polohou a časom a otvorte **Čas → Vybrať na mape**. Ak už máte otvorenú mapu meraní alebo výsledkov, stlačte hore **Časový výrez**. Zobrazia sa pôvodné GPS body pred filtrami. Výber sa dá urobiť aj pred prvým výpočtom.
2. Kliknite na bod **A** a potom na bod **B**. Aplikácia zoradí časy od skoršieho po neskorší a vyznačí oranžovou body v tomto intervale. Pri oboch hraniciach vidíte dátum, čas, zdrojový súbor a riadok. Ak ste cez miesto išli viackrát, šípkami pri **Čas na mieste** zvoľte správny prejazd.
3. Skontrolujte trvanie. Cez **Zmeniť** môžete vybrať iný začiatok alebo koniec. **Znova** odstráni obe značky. **Zrušiť výber** alebo Esc ponechá pôvodné intervaly bez zmeny.
4. Stlačte **Použiť časový výrez** a potom **Skontrolovať dáta**. Výrez sa uplatní pri ďalšom výpočte. Pôvodný CSV aj predchádzajúci výsledok ostanú zachované. Pre ďalší výrez použite znova **Vybrať na mape**. Na úpravu existujúceho intervalu slúži **Zmeniť na mape**. Pri ručnom zadávaní potvrďte **Použiť interval**.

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

- **Detail zóny.** Pri vyhodnotení územia zadajte číslo zóny hore a stlačte Enter alebo **Nájsť**. Prepínanie sietí a hodnotenia **Vonku** či **Vnútri** zachová polohu mapy. Pri úprave čísla zóny slúžia šípky a nula na písanie. Esc najprv ukončí úpravu poľa.
- **Pokrytie.** Plná značka s bodkou znamená vyhovujúce meranie. Pomlčka označuje nesplnenú podmienku, dutá značka chýbajúce meranie. Vpravo porovnajte výkon s minimom, kvalitu a pri NSA aj potvrdenie cez LTE. Pri agregovanom výsledku sa uvádza počet vzoriek a pôvod prvej vzorky výhernej skupiny.
- **Návrat k meraniu.** V kontrole dát môžete pri príklade riadka bez siete vybrať ikonu polohy. Mapa otvorí pôvodné meranie na danom riadku, ak má použiteľnú polohu. Tlačidlom **Späť na kontrolu** sa vrátite k problému.

- **Bod z CSV** má uvedený zdrojový súbor, fyzický riadok a súradnice. Podľa dostupných stĺpcov pribudne čas, MCC/MNC, výkon, SINR, PCI a frekvencia alebo číslo kanála. Pri jednej polohe môže byť viac vzoriek. Opakovaným kliknutím sa medzi nimi prepneš.
- **Farba vstupného bodu** je pomôcka na orientáciu v sile signálu. Rozhrania sú −120, −105 a −90 dBm. Sivá značí chýbajúci výkon. Voľba **Jedna farba** stupnicu vypne. O vyhovení rozhodujú nastavenia výpočtu.
- **Výsledok zóny alebo úseku** používa rovnaké rozhodnutie ako export. Pri pokrytí zelená značí vyhovujúci výsledok a červená nevyhovujúci. Dutá značka patrí doplnenému riadku. V detaile 5G NSA skontroluj aj príslušné LTE. Pri frekvenciách vidíš najsilnejší signál i jednotlivé frekvencie so zhodou v strede a na okrajoch pásma.
- **Štvorce** majú hranice v S-JTSK podľa nastavenej veľkosti aj v režime s prvým bodom. **Stanovištia** ukazujú vo výsledkoch stred a kruh podľa nastaveného polomeru. Stred závisí od spracovaných vzoriek. Medzi samostatnými bodmi mapa nedokresľuje odhadovanú trasu.
- **Územie** používa 100 m štvorce definičného súboru v UTM 34N. V pohľade **Merania** alebo **Spolu** zapni **Zóny**. Kliknutím do plochy štvorca zistíš ID, počet obyvateľov a kód obce, ak je uvedený. Pri meraní mimo výberu sa zobrazí upozornenie. Tlačidlo **Celá mriežka** zobrazí celý výber aj bez meraní. Pri veľkom oddialení sa obrysy skryjú, aby mapa zostala čitateľná.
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

V režime **Offline** aplikácia vykresľuje orientačný podklad z lokálneho súboru zabudovaného v programe. Pri pohybe po mape ani pri priblížení sa nesťahujú dlaždice a polohy sa neposielajú na mapový server. Klik na údaj o autoroch otvorí v prehliadači všeobecnú stránku licencie bez súradníc. Pri väčšom oddialení vidíte sídla, lesy a hlavné cesty. Po priblížení sa pridajú ulice, rieky a potoky, polia, lúky, parky, športoviská, obytné a priemyselné plochy. V detaile vidno aj pôdorysy budov, chodníky, zastávky a názvy vybraných orientačných bodov. Mimo Slovenska alebo v miestach bez zvolených prvkov môže zostať pozadie prázdne. Geometria ciest je zjednodušená a neovplyvňuje zarovnanie meraní ani výpočet.

Mapové údaje © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright). Zdrojom je [výrez Slovenska od Geofabrik](https://download.geofabrik.de/europe/slovakia.html) z 18. decembra 2026. Odvodená databáza je rozdelená na [základnú mapu](../assets/slovensko.zip) a [miestny detail](../assets/slovensko-detail.zip). Obe časti sú dostupné pod licenciou [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). V každom archíve je aj súbor `ODbL.txt` s pôvodom a kontrolným súčtom vstupu.

Samostatná [vrstva tunelov](../assets/tunely.json) pochádza z rovnakého výrezu pod licenciou ODbL 1.0. Obsahuje vybrané cestné a koľajové línie s označením `tunnel=yes`. Jednotlivé rúry môžu byť zakreslené samostatne. Zoznam sa môže líšiť od aktuálneho online podkladu.

### Online podklad pre vývojára

Aplikácia číta cez HTTPS iba [zoznam zdrojov](https://outdoor.tiles.freemap.sk/licenses) a viditeľné XYZ dlaždice Freemap Outdoor. Používa vlastný `User-Agent` s názvom a verziou, priblíženia 5 až 18 a na hustých displejoch variant `@2x`. Údaje z hlavičky `X-Attribution` priradí k názvom zdrojov. V pamäti uchováva obrázky pre aktuálny pohľad a využije ich pri prekrývaní výrezov. Neprednačítava susedné oblasti a nevytvára diskový archív. Pri ďalšom priblížení nad úroveň 18 sa zväčší podklad, merania sa naďalej kreslia podľa vlastných súradníc.

### Obnova podkladu pre vývojára

Bežné zostavenie používa hotový archív. Pri obnove stiahni [pôvodný verejný výrez](https://download.geofabrik.de/europe/slovakia/slovakia-261218.osm.pbf) a priprav samostatné prostredie Python 3.12. Použitý vstup má SHA-256 `0df38aa2d6a5be429f948fa69ed95e7fbf7d88f4fe6fe128cd1587ee3a8c4097`.

```sh
python3.12 -m venv .venv-map
.venv-map/bin/python -m pip install osmium==4.4.0 pyproj==3.8.0 shapely==2.2.0
.venv-map/bin/python scripts/build_basemap.py slovakia-261218.osm.pbf assets/slovensko.zip
cargo test --locked --all-features --bin 100mscript offline_archive
cargo test --locked --all-features --bin 100mscript tunnel
```

Na samostatnú obnovu tunelov doplňte k príkazu generátora `--tunnels-only`. Súbor `tunely.json` vznikne vedľa zadaného archívu. Obsahuje pôvod údajov, licenciu a neorezané línie v EPSG:5514.

[Generátor](../scripts/build_basemap.py) prevedie vybrané prvky do EPSG:5514. Názov dlaždice je `úroveň/x/y`. Úrovne 0, 1, 2 majú stranu 524288, 65536 a 8192 m rozdelenú na 32768 jednotiek. Druhý archív generátor pomenuje príponou `-detail.zip`. Obsahuje úroveň 3, ktorá dopĺňa úroveň 2 pri priblížení od 0,32 obrazového bodu na meter. Detail má dlaždice so stranou 2048 m rozdelenou na 8192 jednotiek.

Každý záznam obsahuje typ prvku, dĺžku názvu UTF-8 v bajtoch a počet vrcholov v poradí `<BBH`. Za názvom je prvý bod ako dvojica `<HH` od juhozápadného rohu dlaždice. Ďalšie dvojice sú rozdiely súradníc voči predchádzajúcemu bodu, kódované pomocou ZigZag a po sedembitových skupinách od najmenej významnej. Najvyšší bit bajtu označuje pokračovanie. Prstence plôch sa uzatvárajú pri kreslení. Typy prvkov určuje poradie konštánt v generátore. [Čítačka a skúška archívu](../src/desktop/map/basemap.rs) kontrolujú všetky dlaždice.
