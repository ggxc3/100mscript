# Pokrytie v 100mscripte

[Spustenie](../README.md) · [Pôvodné zóny a frekvencie](spracovanie.md) · [Príklady](../examples/AKO_ZACAT.txt)

Vyberte [meranie ROMES v SQC](sqc.md) alebo CSV so súradnicami GPS. Na úvodnej obrazovke vyberte **Zóny a merania** pre mapu a CSV alebo [**Protokoly**](#protokoly-v-exceli) pre vyplnený Excel. Ak máte v SQC 5G aj LTE, pri NSA stačí vybrať súbor raz. Vstupom pre nový protokol sú vždy jednotlivé merania.

| Čo ste merali | Čo vybrať | Čo predstavuje jedno miesto |
|---|---|---|
| Cestu alebo železnicu | **Trasa alebo štvorce → Úseky po trase** | Jeden dĺžkový úsek. Prvý nesie číslo 0. |
| Meranie v pravidelnom rastri bez zoznamu obyvateľov | **Trasa alebo štvorce → Štvorce** | Jeden štvorec v S-JTSK s vybranou veľkosťou. |
| Obec, územie alebo obyvateľstvo | **Obec alebo územie** | Jedno ID z dodanej mriežky UTM 34N so stredmi po 100 m. |
| Konkrétne miesta | **Stanovištia** | Jeden súbor SQC alebo CSV za miesto. Pre NSA sa použije LTE z toho istého SQC alebo zo samostatného súboru. |

Na kontrolu frekvencií a okrajov pásma slúži samostatný režim **Frekvencie LTE + 5G**. Na zopakovanie staršieho výpočtu vrátane starých stĺpcov a dopĺňania meraní vyberte **Pôvodné zóny**.

## Zóny a merania

1. V **Súboroch** pridajte hlavné merania jednej technológie. Skontrolujte voľbu **GSM**, **LTE**, **5G SA** alebo **5G NSA**. Pri rozpoznanom 5G sa ponúkne SA. Ak má byť pokrytie podmienené LTE, zvoľte NSA a pridajte aj príslušné LTE.
2. Pri obci pridajte mriežku. Kód obce obmedzí výber na zhodu so stĺpcom `KOD_OBEC` vrátane úvodných núl. Prázdny kód zahrnie všetky navštívené zóny.
3. Na [mape meraní](mapa.md) overte polohu. Pri území zapnite **Zóny** a kliknite na štvorec. Skontrolujte ID, kód obce a počet obyvateľov. Výber na mape nemení zoznam navštívených zón.
4. Ak chcete použiť vlastné pravidlá operátorov, vo **Filtroch** pridajte súbory TXT. Inak nechajte zoznam prázdny. Stlačte **Skontrolovať dáta**. Pri pokrytí sa najprv skontrolujú poloha, výkon a ďalšie požadované polia. Pri určovaní siete sa uplatnia pravidlá. Aj prázdne MCC a MNC môže filter doplniť. Ak po priradení chýba platná sieť, riadok sa vyradí. Čas a priestor môžu následne obmedziť použité merania.
5. Pri nepriradených riadkoch porovnajte frekvenciu s **Filtre → Podmienky**. Pri rozsahu sa spodná hranica započítava, horná sa vylučuje. Program skúša dostupné vypnuté pravidlá po jednom. Návrh ukáže iba pri jednoznačnom priradení. Zapnutie pravidla môže zmeniť aj iné siete. Po opakovanej kontrole je možné zmenu vrátiť. Voľba **Započítať zdieľanie siete** zachová aj pôvodného operátora, ak bol platný.
6. V **Nastaveniach** skontrolujte prahy pre každú použitú technológiu. Východiskové hodnoty sú −110 dBm a pri LTE a 5G aj SINR −5 dB. Pri 5G vyberte dvojicu výkonu a kvality z rovnakého druhu signálu. Ak sú v CSV napríklad úplné dvojice SS_PBCH aj SSS, automatický výber uprednostní SS_PBCH.
7. Po výpočte vo **Výsledkoch** prepínajte **Vonku** a **Vnútri**. Kliknutím na sieť otvoríte výsledkovú mapu. Režim **Obe vrstvy** pridá pôvodné polohy pred vyradením riadkov a aplikovaním pravidiel. Vyberte **Uložiť výsledky**, skontrolujte [zoskupenie a počet riadkov](#uloženie-a-rozsah) a potvrďte uloženie oboch CSV.

### Príklad obce

Mriežka obsahuje tri zóny. V prvej žije 90 ľudí, v druhej 10 a v tretej 100. Meranie sa podarilo priradiť k prvej aj druhej zóne, do tretej sa meraním nezasiahlo. Sieť 231/1 vyhovela len v prvej.

| Ukazovateľ pre 231/1 | Výpočet | Výsledok |
|---|---|---|
| Pokryté zóny | 1 z 2 navštívených zón | **50 %** |
| Pokrytí obyvatelia | 90 zo 100 obyvateľov navštívených zón | **90 %** |

Všetci operátori tej istej technológie používajú rovnaký základ. Sieť bez jediného merania dostane 0 % pokrytia. Opätovný prejazd prvou zónou rozšíri počet vzoriek, jej 90 obyvateľov sa započíta len raz. Nenavštívená tretia zóna do tohto výpočtu nevstúpi. **Výsledok vypovedá o navštívených zónach.** Ak GSM a LTE navštívili iné zóny, ich základy sa môžu navzájom líšiť.

## Výpočet

### Vstupy a kontrola

- Oddeľovač sa určí z hlavičky každého CSV. Prípustná je bodkočiarka, čiarka aj tabulátor. Desatinná bodka a čiarka sú rovnocenné. Ak je čiarka oddeľovač, hodnotu s desatinnou čiarkou uzavri do úvodzoviek.
- Poloha je vo WGS 84 v stupňoch. Aplikácia vyžaduje šírku a dĺžku v platnom rozsahu, odmieta dvojicu 0, 0. Meranie musí mať použiteľnú sieť MCC/MNC po filtrovaní a platnú frekvenciu alebo kanál. Názvy a poradie stĺpcov sa môžu líšiť. Akékoľvek ručne zvolené názvy musia sedieť vo všetkých zodpovedajúcich vstupoch.
- **LTE** používa `Frequency` v Hz, prípadne `EARFCN`, ďalej `PCI`, `RSRP` a pri zapnutej kontrole `SINR`. Príznak 5G sa číta zo stĺpca `5G NR` alebo `NR`. Možno zadať aj vlastný názov.
- **5G** používa prednostne `SSRef` v Hz, potom `Frequency` alebo `NR-ARFCN`. K PCI vyber dvojicu RSRP/SINR. Pri automatickom výbere má prednosť úplná dvojica. Poradie je `SS_PBCH`, `SSS`, `SSS_PBCH`, `DM_RS`, `PBCH`, `PSS`, potom `SS`, `NRSS` a všeobecné názvy. Aj ostatné dostupné dvojice sa priemerujú a ukladajú za vybranú skupinu.
- **GSM** používa `Frequency` alebo `ARFCN` a prednostne `TotalPower`. Možno zvoliť `SCHPower`. Pri zapnutej kontrole oboch výkonov musia byť obidva vyplnené. GSM nevyžaduje PCI ani SINR.
- Pre LTE a GSM sa vyradia hodnoty výkonu aspoň 40 dBm. Pri meraní územia a stanovíšť sa pri týchto dvoch technológiách predvolene akceptuje rýchlosť do 150 km/h vrátane. Pre rýchlu trasu a 5G nie je predvolený limit. Vlastný limit platí pre hodnotené vstupy s údajom o rýchlosti. Chýbajúcu rýchlosť aplikácia neposudzuje.
- Vo **Výsledkoch** a **Denníku** sú počty vyradených riadkov podľa technológie a príčiny. Ukážky uvádzajú názov súboru a fyzické číslo riadka. Pre každý neplatný riadok sa ráta prvá zistená chyba, aj keď je zapnuté zdieľanie siete. V CLI nájdeš rozpis v `diagnostics.invalid_by_reason`. Počty mimo mriežky, obce a polomeru sú samostatné. Pri zapnutom SINR sa neúplná dvojica vyradí pred priemerovaním. Pri vypnutom SINR stačí výkon.

### Ako sa vyberá signál

1. Po kontrole vstupu a filtroch sa použiteľné merania rozdelia podľa miesta, siete, frekvencie a PCI. Pri GSM sa PCI nepoužíva. Jeden záznam stačí. V každej skupine sa počíta aritmetický priemer priamo v dBm a dB. Zaokrúhľuje sa až priemer na dve desatinné miesta. Presná polovica sa zaokrúhli smerom od nuly, napríklad −111,855 na −111,86.
2. Pre každú sieť sa vyberá samostatne. Na trase, v štvorci a v území má prednosť skupina, ktorá vyhovuje vonku. V rámci rovnakej kategórie rozhoduje vyšší priemerný výkon. Ak žiadna nevyhovie, vo výsledku zostane skutočná najsilnejšia skupina. Pri rovnosti rozhoduje vyšší počet vzoriek, potom nižšia frekvencia a nižšie PCI.
3. **Na stanovištiach** sa predvolene vyberá najsilnejší priemer podľa postupu Zóny App. Prepínač **Uprednostniť vyhovujúcu bunku** použije rovnaké poradie ako pri území.
4. Vonku musí byť výkon aspoň na úrovni základného prahu plus korekcia antény. Vnútri sa navyše pripočíta korekcia budovy. Hodnoty sa pripočítavajú so zadaným znamienkom. SINR sa nemení. Pri všetkých prahoch platí aj rovnosť. NSA navyše potrebuje potvrdenie cez LTE.
5. Pre každé hodnotené miesto sa vyhodnotia aspoň siete **231/1, 231/2, 231/3 a 231/6**. Pri chýbajúcej sieti dostane LTE a 5G hodnoty **−175 dBm a −20 dB**, GSM **−174 dBm**. Také riadky majú `Generated=yes`, nula vzoriek a nikdy nevyhovejú. Skutočná slabá vzorka zostane nameraná aj pri nižšej hodnote.

**Do ktorých stĺpcov sa dopĺňajú hodnoty?** Pri výbere `SSS-RSRP` a `SSS-SINR` sa do tejto dvojice doplní −175 a −20. Všeobecné stĺpce `RSRP` a `SINR` ostanú v takom doplnenom riadku prázdne. Pri výbere obyčajných `RSRP` a `SINR` sa doplnia priamo tie. Ak chýba priradenie SINR a kontrola kvality je vypnutá, žiadna náhradná kvalita sa nedopĺňa. Pri skutočnom meraní naďalej nájdete priemery zvolenej dvojice aj vo všeobecných stĺpcoch.

**Príklad výberu bunky.** Pri prahoch −110 dBm a −5 dB má PCI 11 priemer −85 dBm a −12 dB. PCI 22 má −102 dBm a +3 dB. S kontrolou SINR vyhrá na území PCI 22. Po vypnutí kontroly vyhrá PCI 11.

### Tri spôsoby overenia 5G NSA

| Meranie | Kedy je pre rovnakú sieť potvrdené LTE |
|---|---|
| Trasa a štvorce | Stačí jeden kladný záznam v časovom okne. Predvolene ±1 000 ms vrátane oboch hraníc. Stačí doplnkové CSV s časom, MCC, MNC a príznakom NR. |
| Územie | V rovnakom ID musí existovať skupina LTE, ktorá sama vyhovie prahom LTE a má aspoň jedno NR áno. Posudzuje sa zvlášť pre exteriér a interiér. Čas meraní nemusí súhlasiť. |
| Stanovištia | V priradenom súbore LTE stačí jedno NR áno pre tú istú sieť v polomere stanovišťa. Časy sa nepárujú. |

Prednosť má aspoň jedno áno, aj keď sa vyskytne aj nie. Bez potvrdenia LTE je NSA nepokryté. Priame hodnoty 5G ostávajú viditeľné. **5G SA** sa vyhodnocuje samostatne. Podmienka `NR z LTE` v protokole bez priameho merania 5G je iba indikácia dostupnosti cez LTE.

### Trasa a mapa

- Pri jednom zázname sa meria od prvého použiteľného bodu. Vzdialenosť sa sčítava medzi po sebe idúcimi bodmi. Začiatky úsekov sa interpolujú. Aj úplne prázdny úsek medzi meraniami dostane riadky za všetky siete. Vo výsledkoch skontroluj počet úplne prázdnych úsekov a najdlhšiu súvislú medzeru.
- **Viac prístrojov alebo opakované prejazdy** vlož ako samostatné súbory. Aplikácia hľadá spoločné časti podľa GPS v oboch smeroch. Ak sa jazdy nedajú zarovnať, začne novú trasu od nuly. Štatistika spočíta úseky všetkých trás a vynechá vzdialenosť medzi nimi. Pri dvoch samostatných trasách s 5 a 3 úsekmi tak vyhodnotí 8 úsekov, aj keď sú od seba vzdialené stovky kilometrov. Spárovanie je geometrický odhad bez cestnej siete. Skontroluj ho na mape najmä pri súbežných komunikáciách, križovatkách a odbočkách.
- **Časti jednej jazdy** zapni len pre za sebou idúce časti toho istého záznamu. Skontroluj poradie v zozname. Súbor možno presunúť vyššie. Zachová sa poradie riadkov a započíta sa aj vzdialenosť a časový výrez medzi časťami.
- Na mape vyber miesto a klikni na **Od úseku** alebo **Po úsek**. Oba konce sa do ďalšieho výpočtu zahrnú. Over vybrané čísla a spusti výpočet znova. **Celá trasa** výber zruší. Pri zmene geometrie obnov mapu novým výpočtom.
- **[Časový výrez](mapa.md#výber-časového-výrezu)** v hornej lište mapy otvorí pôvodné merania. Kliknite na dva body a potvrďte **Použiť časový výrez**. Výber je dostupný aj pred výpočtom cez **Čas → Vybrať na mape**, vrátane postupov pre protokoly.
- **Začať výrez** a **Ukončiť výrez** na výsledkoch úsekov vyplnia návrh času podľa celých úsekov. Skontroluj ho a potvrď v **Časových výrezoch**. Vynechajú sa celé dotknuté úseky vrátane hraníc a medzier. Zvyšok si ponechá čísla. Pri ostatných geometriách sa vynechajú merania v intervale. [Formáty dátumov a časov](spracovanie.md) sú spoločné. Pri chýbajúcom miestnom čase sa použije `UTC` prepočítané na čas v Bratislave.
- Pri štvorcoch S-JTSK sa zvolí stred alebo prvý platný bod spoločný pre daný štvorec. Do výpočtu vstupujú iba štvorce s platným meraním.

### Územie

Prvý riadok mriežky je hlavička. Povinné sú `ID`, `POCET_OBYV`, `X_UTM` a `Y_UTM`. Vyžadujú sa nezáporné celočíselné ID a počty obyvateľov. Súradnice označujú **stredy** v UTM 34N (EPSG 32634) v metroch, v násobkoch 100. Opakované ID alebo duplicitný stred zastavia spracovanie. Ďalšie stĺpce v príklade sú voliteľné.

```csv
ID,POKRYTI,POCET_OBYV,KOD_OBEC,KOD_OKRES,SILNICE,ZELEZNICE,X_UTM,Y_UTM
41,1,90,0010,AA,0,1,209900,5339200
42,1,10,0010,AA,0,1,210000,5339200
43,1,100,0010,AA,0,0,210100,5339200
```

GPS sa prevedie do pevného pásma 34N aj na západe Slovenska. Obe súradnice sa zaokrúhlia na najbližšiu stovku metrov, presná polovica smerom nahor. Nájdený stred určí ID. Merania mimo mriežky sa spočítajú a vynechajú. Pri nulovej zhode nevznikne prázdny export.

Pole **Kód obce** je voliteľný filter. Používa presné znenie stĺpca `KOD_OBEC` vrátane prípadných núl na začiatku. Prázdne pole ponechá všetky navštívené zóny. Pole **Meraná obec** vypĺňa názov v zošite, samo o sebe rozsah nemení.

### Stanovištia

Vlož jeden hlavný súbor pre každé stanovište. Pri NSA skontroluj dvojice 5G a LTE podľa poradia, tlačidlom pri dvojici môžeš LTE presunúť vyššie. Pri každom súbore sa po filtrovaní vypočíta priemer GPS. Vzdialenosť sa meria geodeticky na WGS 84. Počítajú sa body vo zvolenom polomere vrátane hranice, predvolene **1,5 m**. LTE a 5G majú vlastné stredy. Dva súbory na rovnakom mieste ostanú dve samostatné stanovištia.

## Aspoň jedna sieť

Na obrazovke **Výsledky** je nad operátormi aj spoločné pokrytie. Tlačidlom **Na mape** zobrazíte, na ktorých miestach vyhovela aspoň jedna sieť. Po kliknutí na značku uvidíte, ktoré siete vyhoveli v zvolenom prostredí. Pri meranej technológii uvidíte aj najlepšieho operátora, ktorý sa uloží do podrobného CSV.

Pre každú technológiu sa najprv dokončí výpočet jednotlivých sietí vrátane filtrov, prahov, korekcií a prípadného potvrdenia LTE. Až potom sa spoja ich výsledky v rovnakej zóne, na rovnakom úseku alebo stanovišti. Pri 5G NSA musí meranie 5G aj príslušné potvrdenie LTE patriť tej istej sieti. Exteriér a interiér sa počítajú osobitne.

Príklad pre tri navštívené zóny jednej obce a jednu technológiu

| Zóna | Obyvatelia | Sieť A vonku | Sieť B vonku | Aspoň jedna sieť vonku |
|---|---:|---|---|---|
| 1 | 90 | Áno | Áno | Áno |
| 2 | 10 | Nie | Áno | Áno |
| 3 | 25 | Nie | Bez merania | Nie |

Pokryté sú 2 z 3 zón (66,67 %) a 100 zo 125 obyvateľov (80 %). V prvej zóne sa 90 obyvateľov počíta len raz. Výsledok za obyvateľov sa pri nulovom počte obyvateľov neuvádza.

**Základom sú navštívené zóny danej technológie.** Ak ste prešli len časťou obce, výsledok opisuje práve túto časť. Na vyhodnotenie jednej obce použite **Kód obce**. Pri viacerých navštívených obciach sa vďaka stĺpcu `KOD_OBEC` zobrazí aj rozpis za každú obec. Riadky bez vyplneného kódu sa v takom rozpise ukážu osobitne. Bez stĺpca s kódmi je dostupné spoločné hodnotenie celého merania.

### Uloženie a rozsah

Tlačidlo **Uložiť výsledky** otvorí export. Pred uložením skontrolujte zvolený rozsah a počet riadkov v podrobnom CSV. Oba súbory používajú rovnaké zoskupenie. Príklad pre 53 zón so štyrmi hodnotenými sieťami v jednej technológii

| Výber v exporte | Kedy sa ponúkne | Počet riadkov s výsledkami zón |
| --- | --- | ---: |
| **Operátori samostatne** | Pri jednej sieti na mape alebo priamo z výsledkov bez otvorenia mapy. Pôvodný formát zahŕňa každú hodnotenú sieť. | 212 |
| **Najlepší operátor** | Pri vrstve **Aspoň jedna sieť**. Jeden celý riadok vybranej siete za každú zónu. | 53 |
| **Obe možnosti** | Po ručnom výbere. Riadky jednotlivých operátorov aj vybraný najlepší riadok. | 265 |

Výber môžete zmeniť pred uložením. Ručná voľba sa v tomto výpočte zachová aj pri zmene mapy. Ak chcete opäť použiť zvolenú vrstvu, stlačte **Použiť návrh podľa mapy**. Priblíženie mapy, prepínač **Obe vrstvy** a výber **Vonku** alebo **Vnútri** nemenia rozsah CSV. Výstup pokrýva celý výpočet a obsahuje oba druhy pokrytia, pokiaľ ponecháte ich stĺpce.

**Ako sa vyberie najlepší operátor**

1. V každej zóne, na úseku alebo stanovišti sa porovnajú už vyhodnotené výsledky operátorov rovnakej technológie. Prednosť má sieť, ktorá vyhovela vonku aj vnútri, potom sieť vyhovujúca v jednom prostredí. Pri NSA sa zohľadní aj potvrdenie LTE tej istej siete.
2. Pri rovnakom pokrytí vyhrá vyšší priemer zvoleného výkonu, napríklad −90 dBm pred −102 dBm. Pri presnej zhode rozhodne viac vzoriek, nižšia frekvencia alebo číslo kanála, nižšie PCI a nakoniec nižšia dvojica MCC a MNC. Nastavený limit SINR zostáva súčasťou hodnotenia.
3. Ak nevyhovie nikto, uloží sa najsilnejšie skutočné meranie aj s nevyhovujúcim výsledkom. Úsek bez merania ktorejkoľvek siete má `Generated=yes`, `Samples=0` a prázdne MCC, MNC a PCI.

Napríklad sieť 231/1 má −82 dBm, ale nevyhovujúci SINR. Sieť 231/3 má −94 dBm a vyhovela vonku aj vnútri. Uloží sa celý riadok 231/3 vrátane jej frekvencie, PCI, hodnôt signálu, času, zdroja a čísla riadka. Súhrn pokrytia obce ďalej započítava každú zónu a jej obyvateľov len raz.

- Pri voľbe **Obe možnosti** rozlíšite riadky podľa stĺpca `Scope`. V [nastavení stĺpcov](spracovanie.md#výber-stĺpcov-pri-ukladaní) odporúčame ponechať `Scope`, `Technology`, `ID` a pri obciach `KOD_OBEC`.
- V rozšírenom CSV má `Scope` hodnotu `operator` pre sieť, `any_network` pre spoločný výsledok a v štatistikách aj `municipality` pre rozpis viacerých obcí. Jednotlivé druhy riadkov nesčítavajte. Na mapu v QGIS stačí filter `"Scope" = 'any_network' AND "Technology" = 'LTE'`.
- K vybranému riadku sa pripájajú počty sietí v `Networks_measured`, `Networks_outside`, `Networks_inside`. Stĺpce `NR_from_LTE_Outside` a `NR_from_LTE_Inside` sa týkajú vybraného operátora LTE. Samostatný súhrn `NR z LTE` hodnotí všetky siete, preto v ňom môže vyhovieť aj iný operátor.
- [Protokol PDF](protokol-pdf.md) má vlastný výber tabuliek. Predvolene priloží mapu každej siete a spoločného pokrytia podľa zvolených tabuliek. Bunky dodanej šablóny XLSX zostávajú v pôvodnom rozložení.

## Výstupy pre QGIS

V QGIS pridaj vrstvu s oddeleným textom. Otvor `*_zones.csv` v UTF-8, zvoľ bodkočiarku, desatinnú bodku a geometriu bodu. Nastav **X = X_SJTSK**, **Y = Y_SJTSK** a **EPSG 5514** (S-JTSK / Krovak East North). Záporné hodnoty sú v tomto systéme očakávané. Alternatívou sú `Longitude` ako X a `Latitude` ako Y v EPSG 4326.

Stĺpce `X_SJTSK` a `Y_SJTSK` už sú prepočítané. Ak si ich overuješ samostatným prevodom z WGS 84, na zhodu so 100mscriptom použi inverzný smer operácie **S-JTSK to WGS 84 (4)** a následne **Krovak East North**. Iné transformačné parametre môžu viesť k rozdielu niekoľkých metrov. [Parametre použité v aplikácii](spracovanie.md) sú spoločné s pôvodnými režimami.

Pre mapu jednej siete vyber napríklad `"Technology" = '5G NSA' AND "MCC" = 231 AND "MNC" = 1`. Inak sa na tom istom mieste môže prekryť viac operátorov aj technológií.

| Pole | Ako ho čítať |
|---|---|
| `ID` | Číslo zóny v mriežke, poradové číslo stanovišťa od 1, `segment_0` a ďalšie alebo roh štvorca. |
| `Route`, `Route_segment` | Číslo trasy od 1 a číslo úseku v rámci tejto trasy od 0. Na mape sa vzdialenosť ráta od začiatku danej trasy. Na výber rozsahu sa používa spoločné číslo z `ID` naprieč trasami. |
| `Outside`, `Inside` | Výsledok vonku a vnútri. Pri farbení mapy použi tieto polia s hodnotami `yes` a `no`. |
| `Generated`, `Samples` | Doplnený riadok a počet platných vzoriek vybranej skupiny. |
| `5G NR`, `LTE_Outside`, `LTE_Inside` | Príznak NR a výsledok samostatného overenia LTE pri NSA. Kladné NR pri slabom LTE ešte nemusí stačiť. |
| `NR_from_LTE_Outside`, `NR_from_LTE_Inside` | V riadkoch LTE pre územie ukazujú, či aspoň jedna vyhovujúca skupina tejto siete potvrdila NR. Slúžia na kontrolu časti `NR z LTE` v protokole. Vlastný príznak `5G NR` najsilnejšej bunky LTE môže byť pritom záporný. |
| `Frequency`, `Channel`, `PCI` | Fyzická frekvencia v Hz, číslo kanála pri zoskupení podľa kanála a identifikátor bunky. |
| `Power_column`, `SINR_column`, `Use_SINR` | Ktoré vstupné veličiny sa použili a či bol SINR podmienkou. |
| `Source`, `Row` | Zdrojový súbor a fyzický riadok prvej vzorky vybranej skupiny. Pri doplnenom stanovišti ostáva názov príslušného vstupu. |
| `POCET_OBYV`, `X_UTM`, `Y_UTM` | Počet obyvateľov a pôvodný stred z definície územia. Počet obyvateľov sa pri viacerých sieťach opakuje. |

Na celkové hodnoty použi `*_stats.csv`. Obsahuje počty aj percentá po technológiách a operátoroch. Pri nulovom počte obyvateľov zostáva ich percento v CSV prázdne a v JSON je `null`. Pre kompatibilitu so šablónou Zóny App sa do Excelu v takom prípade zapíše 0.

## Protokoly v Exceli

Na úvode vyberte **Protokoly → Protokol obce** alebo **Protokol stanovíšť**. Každý postup má svoje vlastné podklady. Použite **pôvodné merania SQC alebo CSV z prístroja**. Výsledkové CSV so zónami ani súhrn štatistík sem nepatria. Ak máte v zónach vhodné hlavné merania, môžete ich výslovne prevziať cez **Prevziať hlavné merania zo zón**. Filtre, stĺpce, časové obmedzenia a prahy si skontrolujte osobitne.

1. Zvoľte hlavné meranie **LTE**, **5G SA** alebo **5G NSA**. Zoznam povinných riadkov sa prispôsobí. Počítadlo sleduje druhy podkladov. V jednom riadku meraní môžete mať viac súborov.
2. Pre **obec** vždy vložte aj mriežku CSV a jednu šablónu obce XLSX. Pole **Meraná obec** vyplní názov v zošite. Územie obmedzuje iba **Kód obce** podľa `KOD_OBEC`, aj s prípadnými úvodnými nulami. Bez kódu sa spracujú všetky navštívené zóny. Pre **stanovištia** pridajte iba merania podľa tabuľky a jednu šablónu stanovíšť XLSX. Pri NSA skontrolujte poradie každej dvojice.
3. Vyberte **Skontrolovať podklady**. Ak aplikácia označí riadok, cez **Upraviť** zmeníte zoznam meraní a cez **Vymeniť** zmeníte mriežku alebo šablónu. Pri doplnkovom LTE a GSM sú v rozbalenom riadku aj voľby kontroly stĺpcov.
4. Po kontrole overte prahy a vyberte **Pripraviť protokol**. Náhľad vychádza z riadkov skutočne vyplnených v kópii prvého hárka. Pri stanovištiach ukáže najviac päť miest, v zošite sú všetky vyhodnotené miesta. Skontrolujte aj prípadné upozornenia.
5. Cez **Uložiť protokol → Uložiť XLSX** uložíte jeden nový zošit. Predvolene vznikne vedľa prvého hlavného merania. Zdrojová šablóna aj merania ostanú zachované. Cez **Pozrieť na mape** skontrolujte výsledok priamo v tomto postupe. **Protokol PDF** uloží samostatný dokument s mapami všetkých vyhodnotených sietí v rovnakom výreze.

**Pri zmene technológie alebo prepnutí voľby Protokol DB** vyberte šablónu XLSX znova. Aplikácia zruší jej výber vo formulári. Súbor na disku, pridané merania, mriežka aj pripravený výsledok zostanú zachované.

Pri zázname s oboma skenermi sa v riadku **LTE** zobrazí **Zo SQC**. Platí to aj pri protokole obce s 5G SA, kde treba vyplniť samostatnú tabuľku LTE. GSM sa pridáva ako CSV.

| Variant | Hlavné meranie | Doplnkové merania | Význam tabuľky 5G |
|---|---|---|---|
| Obec, LTE | LTE | GSM | Vyhovujúce LTE s kladným NR. V štatistikách je táto časť označená `NR z LTE`. |
| Obec, 5G SA | 5G | LTE a GSM | Priame 5G bez podmienky LTE. |
| Obec, 5G NSA | 5G | LTE a GSM | Priame 5G s potvrdením cez LTE v rovnakej zóne. |
| Obec, DB | 5G SA alebo NSA | LTE a GSM | Podiely **nepokrytých** zón a obyvateľov po oboch korekciách. |
| Stanovištia | LTE alebo 5G SA | Bez doplnku | Po troch stĺpcoch na sieť. |
| Stanovištia NSA | 5G NSA | Zodpovedajúce LTE podľa poradia | Navyše štvrtý stĺpec s príznakom NR. |

**Šablóna obce** má označenia `Meraná obec`, `Dátum merania`, `Korekcia výšky antény (dB)` a `Korekcia vnútorného prostredia (dB)`. Hodnoty sa zapíšu vpravo od popisu vrátane zlúčených buniek. Vyberie sa prvý dostupný dátum v poradí GSM, LTE, 5G. Pri viacerých dňoch ho skontroluj.

Tabuľky `GSM`, `LTE` a `5G NR` sú pod sebou. Pod každou hlavičkou v rovnakom stĺpci sú siete, napríklad `231 01` alebo `231/1`. Každá tabuľka má vlastné pole `Celkový počet zón 100x100m/obyvateľov`. Môže byť aj v zlúčených bunkách vedľa nadpisu technológie na tom istom riadku ako vo vzore v7 alebo nižšie pred začiatkom ďalšej tabuľky. Výsledok sa zapisuje do prvej bunky vpravo od tohto poľa. Ak pole chýba, skontrolujte uvedenú technológiu a riadok na prvom hárku. Formát percent nastav v šablóne. Hodnota 0,9 znamená 90 %.

- Štandard má napravo od siete osem buniek. Vždy sa uvedie podiel a potom počet. Za sebou idú pokryté zóny vonku, zóny vnútri, obyvatelia vonku a obyvatelia vnútri.
- DB má napravo od siete šesť buniek. Pre zóny je to nepokrytý podiel, pokrytý počet, nepokrytý počet. Nasledujú tie isté údaje za obyvateľov. Pred spustením over, že rozloženie sedí so zvoleným variantom.

**Šablóna stanovíšť** má hlavičku `Dátum`. Pod ňou sa zapisujú jednotlivé miesta v poradí vstupov. Prvé štyri stĺpce obsahujú dátum, čas, zemepisnú šírku a dĺžku. V riadku nad hlavičkou sú od piateho stĺpca dvojice samostatných buniek MCC a MNC. Pod každú skupinu patria RSRP v dBm, SINR v dB, frekvencia v MHz a iba pri NSA aj `yes` alebo `no`.

Ak v šablóne chýba sieť, aplikácia ju vypíše v upozornení. Do zošita vyplní len siete uvedené v šablóne. Nejednoznačné označenia, duplicitné siete, prekrývajúce sa oblasti a pokus prepísať vzorec vyvolajú chybu. Spoločný súčet sa určí raz na tabuľku. Program kontroluje aj zámenu šablón podľa rozpoznateľných názvov stĺpcov. Pri šablóne bez názvov stĺpcov rozhoduje tvoj výber typu protokolu. Pri prvom použití vlastnej šablóny skontroluj hodnoty, formátovanie a prípadné ďalšie vzorce v Exceli.

## Ako skontrolovať výsledok pred odovzdaním

Toto je odporúčaný postup pre body G2 a G3. Úradný kontrolný zoznam ani schválený vzor výsledku neboli k dispozícii.

| Čo overiť | Čo má sedieť |
|---|---|
| Vstupy | Dátum, miesto, technológia, zvolená dvojica signálu, zapnutie SINR, prahy, znamienka korekcií a filtre zodpovedajú meraniu. Pri NSA skontroluj aj príslušné LTE. |
| Rozsah | Vo Výsledkoch skontroluj príčiny vyradenia. Na mape porovnaj začiatok a koniec každej trasy, najdlhšiu medzeru a výrezy. Pri území over kód obce a polohy nepriradených meraní podľa čísla riadka. |
| Úplnosť | Po vyfiltrovaní jednej technológie má každé ID práve jeden riadok za každú hodnotenú sieť. Pri štyroch sieťach a piatich úsekoch je to 20 riadkov. Doplnený riadok musí mať nulový počet vzoriek a oba výsledky `no`. |
| Podiely | Pre jednu technológiu a sieť spočítaj riadky s `Outside=yes` a vydeľ ich počtom hodnotených ID. Rovnako over `Inside`. Pri obyvateľoch sčítaj `POCET_OBYV` za vyhovujúce ID a vydeľ súčtom za všetky navštívené ID tej istej siete. Porovnaj s `*_stats.csv`. |
| Excel | Skontroluj názov obce, dátum, polia sietí, jednotku MHz pri stanovištiach a formát percent. Pri DB porovnávaj nepokrytý podiel vnútri. Pri protokole z LTE porovnávaj tabuľku 5G NR s `NR z LTE`. |

Na prvé porovnanie s ručne skontrolovaným meraním stačí malý výrez. Vyber zónu so slabým signálom, zónu bez merania jednej siete a zónu s opakovaným prejazdom. Pre jednu sieť over frekvenciu, PCI, počet vzoriek aj priemery. Ak sa líši počet hodnotených zón, najskôr skontroluj priradenie ID a vyradené riadky. Ak počet sedí a líši sa výsledok, skontroluj výber bunky, korekcie a potvrdenie NSA.

## Dávkové spracovanie

Príkaz `measure konfiguracia.json` môžeš spúšťať aj bez rozhrania. Pre kompatibilitu so staršími dávkami sa so šablónou naďalej vytvoria dve CSV aj XLSX. Pri protokole obce zahŕňajú CSV aj doplnkové technológie. Cesty sa vyhodnocujú vzhľadom na pracovný priečinok. Pri úspechu CLI automaticky nahradí existujúce exporty. Výsledok JSON obsahuje `coverage_stats`, `diagnostics` a cesty k výstupom. V `diagnostics` sú aj počty nepriradených meraní, dôvody a upozornenia. V kombinovanom protokole sú počty za všetky načítané vstupy.

### Trasa 5G NSA s overením cez LTE

Spusti `measure examples/pokrytie.json` z priečinka s aplikáciou. [Konfigurácia](../examples/pokrytie.json) používa obe dodané CSV bez filtrov, toleranciu ±1 s a skúšobnú korekciu budovy +20 dB. Pri sieti 231/1 majú úseky 0 a 4 potvrdené NR. Vonku vyhovejú oba (2/5), vnútri len úsek 4 (1/5). Priemer −91 dBm v úseku 0 je pod skúšobným prahom −90 dBm pre vnútorné prostredie.

### Trasa 5G SA bez filtrov

Tento príklad sa dá spustiť z koreňa projektu. Pri 231/1 vyhovejú dva úseky z piatich. V súbore so zónami bude 20 riadkov za štyri siete.

```json
{
  "mode": "coverage",
  "input_file_paths": ["examples/meranie_5g.csv"],
  "zone_mode": "segments",
  "zone_size_m": 100,
  "rsrp_threshold": -110,
  "sinr_threshold": -5,
  "filter_paths": [],
  "coverage": {"technology": "5g_sa", "use_sinr": true}
}
```

### Obec s priamym 5G NSA a protokolom

Prispôsob cesty a prahy meraniu. Na výpočet samotného 5G NSA bez protokolu vynechaj `template_path`, `workbook_path`, `municipality` a `gsm`. Vtedy stačia hlavné merania 5G, mriežka a na potvrdenie NSA aj LTE.

```json
{
  "mode": "area",
  "input_file_paths": ["obec-5g.csv"],
  "rsrp_threshold": -110,
  "sinr_threshold": -5,
  "filter_paths": [],
  "coverage": {
    "technology": "5g_nsa",
    "grid_file_path": "mriezka.csv",
    "municipality": "Skúšobná obec",
    "antenna_db": 0,
    "building_db": 10,
    "lte": {
      "input_file_paths": ["obec-lte.csv"],
      "use_sinr": true,
      "power_threshold": -110,
      "sinr_threshold": -5
    },
    "gsm": {
      "input_file_paths": ["obec-gsm.csv"],
      "power_threshold": -98,
      "column_mapping_names": {"rsrp": "TotalPower"}
    },
    "template_path": "sablona.xlsx",
    "workbook_path": "protokol.xlsx"
  }
}
```

### Dve stanovištia s doplnkovým LTE

```json
{
  "mode": "points",
  "input_file_paths": ["bod-1-5g.csv", "bod-2-5g.csv"],
  "filter_paths": [],
  "coverage": {
    "technology": "5g_nsa",
    "radius_m": 1.5,
    "lte": {"input_file_paths": ["bod-1-lte.csv", "bod-2-lte.csv"]}
  }
}
```

### Ďalšie nastavenia JSON

| Umiestnenie | Nastavenie |
|---|---|
| `mode` | `coverage`, `area` alebo `points`. Bez `mode` sa použije starší výpočet `zones` alebo pri `frequency_mode_enabled=true` výpočet `frequencies`. |
| `coverage.technology` | `gsm`, `lte`, `5g_sa` alebo `5g_nsa`. V CLI je predvolené LTE. |
| `zone_mode` | Pri `coverage` použi `segments`, `center` alebo `original`. Pre `area` a `points` vyplýva geometria z typu úlohy. |
| `coverage.contiguous_files` | `true` spojí časti jednej jazdy podľa poradia `input_file_paths`. Bežne sa jazdy zarovnajú podľa GPS a nesúvisiace trasy sa oddelia. V súhrne JSON obsahuje `diagnostics.route_starts` čísla ich prvých úsekov. |
| `coverage.start_segment`, `coverage.end_segment` | Voliteľné čísla úsekov od nuly, hranice vrátane. `time_windows` sa aplikuje ešte pred výberom rozsahu. |
| `column_mapping_names` | Logické názvy `latitude`, `longitude`, `mcc`, `mnc`, `frequency`, `pci`, `rsrp`, `sinr`, `nr` a `speed`. Pri ručnom výbere 5G napríklad `{"rsrp":"SSS-RSRP","sinr":"SSS-SINR"}`. |
| `coverage.use_sinr` | Predvolene `true`. GSM SINR nepoužíva. Doplnková technológia preberá prahy a voľbu SINR, pokiaľ jej nezadáš vlastné hodnoty v `coverage.lte` alebo `coverage.gsm`. |
| `coverage.check_both_gsm_powers`, `coverage.point_prefer_passing` | Kontrola oboch výkonov je predvolene zapnutá, uprednostnenie vyhovujúcej bunky na stanovišti vypnuté. |
| `coverage.max_speed_kmh` | Voliteľný nezáporný limit. `coverage.antenna_db` aj `coverage.building_db` sú predvolene 0. |
| `coverage.municipality_code` | Voliteľný presný kód obce ako text. `coverage.db=true` zvolí protokol DB s priamym 5G. |
| `mobile_time_tolerance_ms` | Časové overenie NSA na trase alebo v štvorcoch, predvolene 1 000 ms. |
| `filter_paths`, `keep_original_rows` | Zadajte zoznam ciest k vlastným TXT. Pri vynechaní poľa, `null` alebo `[]` sa pokrytie vyhodnotí bez filtrov. `keep_original_rows=true` zapne zdieľanie siete. |
| `output_zones_file_path`, `output_stats_file_path` | Vlastné cesty oboch CSV. Bez nich sa do názvu doplní režim a technológia. So šablónou bude `.xlsx` vedľa súboru so zónami, ak nezadáš `coverage.workbook_path`. |

## Z čoho vychádzajú nastavenia

**Potvrdené pravidlá** zahŕňajú vyhodnotenie všetkých sietí, pevnú štvoricu vrátane 231/3, chýbajúce hodnoty LTE a 5G, možnosť vypnúť SINR, priemerovanie v dBm a dB, rovnosť s prahom, korekcie, spoločný základ navštívených ID a oddelené druhy overenia NSA. Pri 806 MHz s [ukážkovým pravidlom TXT](spracovanie.md#filtre-operátorov) sa meranie 231/3 priradí 231/1. Obe siete sa započítajú iba so zdieľaním.

**Pracovné rozhodnutia pri neúplných odpovediach** vychádzajú z [porovnávanej verzie Zóny App](https://github.com/Stano25/TauriZonyApp/tree/64af961e08a0894cd828dfa0645122884cc4e884) od Stana25 ([licencia MIT](zony-app-licencia.md)) a z existujúceho 100mscriptu.

- **B4, C1 až C4**. Prednosť má fyzická frekvencia v Hz. Číslo kanála je možné zvoliť v mapovaní, filtre naďalej používajú Hz. Poradie pri zhode ostáva podľa 100mscriptu. Dve desatinné miesta sú pracovná presnosť. Predvoľby signálu, kontrola oboch výkonov GSM, náhradných −174 dBm pri GSM a automatická kontrola rýchlosti vychádzajú zo Zóny App. Prahy v príkladoch sú skúšobné. Samotné predvyplnené čísla v [pôvodnom formulári Zóny App](https://github.com/Stano25/TauriZonyApp/blob/64af961e08a0894cd828dfa0645122884cc4e884/src/ui/mod.rs) nestačia na určenie záväzných prahov pre jednotlivé pásma.
- **D3, E2 až E4**. Pevné pásmo 34N, stredy mriežky, polomer 1,5 m, priemer GPS po filtrovaní a najsilnejšia skupina na stanovišti vychádzajú zo Zóny App. Pri zapnutom zdieľaní sa do stredu započítavajú aj priradené kópie. Pri NSA na území musí tá istá skupina LTE spĺňať prahy a mať kladné NR. Vyhovujúcu skupinu započítame aj vtedy, ak sa do samostatného prehľadu LTE vybrala iná silnejšia bunka.
- **F1 a F2**. Interval TXT zahŕňa začiatok a vylučuje koniec. Presná frekvencia sa kontroluje rovnosťou. Pri viacerých zhodách má prednosť najšpecifickejšie pravidlo, pri zhode počtu podmienok prvé. Ak sa pravidlo nenájde, Pokrytie ponechá platnú dvojicu MCC/MNC z riadka. Samostatný zoznam PLMN sa na opravu MNC používa iba v režime Frekvencie.
- **F3 až F5**. Pravidlá samostatnej kontroly frekvencií a BW zostali zachované. Automatická synchronizácia prejazdov je odhad. V Pokrytí sa vzdialenosť medzi samostatnými trasami vynecháva, aby do štatistiky nepribudla cesta, ktorou prístroj nemusel vôbec prejsť. Pre časti jednej jazdy možno zvoliť ich presné poradie. Pôvodný režim Zóny spája konce tak ako predtým.
- **G1 až G4**. Typy protokolov, rozloženie údajov a význam stĺpcov sú prevzaté zo správania Zóny App. Pôvod skratky DB, záväzné názvy súborov a výnimky neboli doložené. [Kontrola pred odovzdaním](#ako-skontrolovať-výsledok-pred-odovzdaním) a skúšobné šablóny slúžia na overenie výpočtu. Zhoda s úradným vzorom ani s úplným znením metodického pokynu č. 1/OŠD/2020 nebola overená.
