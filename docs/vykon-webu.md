# Ako rýchlo spracuje 100mscript meranie

Meranie z 29. 12. 2026 na Macu s čipom Apple M4, arm64. Porovnanie používa [natívne funkcie desktopovej aplikácie](../web/bench/native.rs) v režime release a [webové jadro](../web/bench/browser.mjs) spustené v prehliadači cez rovnaké pracovné vlákno ako v aplikácii. Zostava `656e8d8151f18ac5` je zhodná s nasadeným webom. Hlavná tabuľka používa Chrome 156.0.8078.80, nižšie sú aj výsledky z Firefoxu a WebKitu.

## Celkový čas

Tabuľka ukazuje medián siedmich behov po jednom zahrievacom behu. Kladné číslo znamená, že web potreboval viac času. Počítame náhľad súborov, kontrolu, výpočet vrátane prípravy údajov pre mapu a export CSV alebo XLSX.

| Úloha | Desktop | Web | Zmena času |
|---|---:|---:|---:|
| Trasa 5G NSA, dve CSV | 895,8 ms | 917,6 ms | +2,4 % |
| Frekvencie LTE + 5G, dve CSV | 769,4 ms | 850,6 ms | +10,6 % |
| Trasa 5G NSA, jedno SQC | 557,0 ms | 470,1 ms | −15,6 % |
| Protokol obce, malá šablóna XLSX | 10,5 ms | 12,6 ms | +20,0 % |

Obidva súbory CSV majú po 250 000 riadkov meraní, spolu približne 38,9 MB. Pri NSA je jeden hlavný a druhý doplnkový. SQC má 50 000 polôh GPS, ku každej jednu správu LTE a jednu NR. Táto syntetická jazda sa veľmi dobre komprimuje. Skúška protokolu používa malý vzor s jednou navštívenou zónou, SQC, GSM a mriežkou. Pri ňom je dôležitejší rozdiel v milisekundách než percentá. Na veľkom zošite môže byť pomer odlišný.

## Čo trvalo najdlhšie

Mediány jednotlivých krokov sú v milisekundách. Ich súčet sa môže mierne líšiť od mediánu celého behu.

| Úloha | Náhľad | Kontrola | Výpočet s vrstvami | Export |
|---|---:|---:|---:|---:|
| Trasa 5G NSA z CSV · desktop | 2,9 | 287,4 | 568,8 | 38,5 |
| Trasa 5G NSA z CSV · web | 4,7 | 518,8 | 365,7 | 27,6 |
| Frekvencie LTE + 5G · desktop | 2,9 | 257,5 | 492,0 | 18,1 |
| Frekvencie LTE + 5G · web | 4,7 | 551,4 | 291,3 | 2,6 |
| Trasa 5G NSA zo SQC · desktop | 1,0 | 245,0 | 286,2 | 22,6 |
| Trasa 5G NSA zo SQC · web | 1,0 | 395,6 | 62,0 | 11,6 |
| Protokol obce · desktop | 1,0 | 2,2 | 1,8 | 5,5 |
| Protokol obce · web | 0,7 | 7,7 | 4,1 | 0,2 |

Pri trase a frekvenciách web medzi kontrolou a prvým výpočtom ponechá v pamäti už načítané a priestorovo priradené merania. Po zmene prahov vyhodnotí podmienky nanovo. Kontrola webu tak môže byť dlhšia a následný výpočet kratší. Na desktope uvoľní kontrola načítané riadky a výpočet súbory znova prečíta. Pri protokoloch web prípravu zopakuje, pretože závery za doplnkové siete závisia aj od nastavených prahov.

Pri exporte desktop dokončí zápis na lokálny disk, web pripraví súbory v pamäti pre stiahnutie. Čas na výber priečinka, uloženie prehliadačom, spustenie programov, obsluhu formulárov, vykreslenie mapy a vytvorenie PDF nie je súčasťou porovnania. Preto tento výsledok opisuje bežný postup od zvolených dát po pripravený výstup. Nie je univerzálnym porovnaním rýchlosti strojového kódu a WebAssembly.

## Štart a mapa

Samostatná skúška cez lokálny HTTP server načítala a pripravila modul WebAssembly za 18,2 ms. Pri otvorení mapy 250 000 pôvodných bodov z jednej jazdy trvalo čítanie dát a vykreslenie vrátane lokálneho podkladu 829 ms. Pri 60 meraných krokoch zmeny mierky bol medián odstupu snímok 16,7 ms a 95. percentil 18,4 ms. Ide o jednu opakovanú trasu v prehliadači bez viditeľného okna. Prvé otvorenie cez internet, hustá mestská mapa aj iné zariadenie môžu trvať dlhšie.

Pri troch otvoreniach [verejnej verzie](https://app-100mscript.jakubvysocan.chatgpt.site/) cez internet v čistých profiloch Chrome bol medián zobrazenia výberu úlohy **224 ms**. Od začiatku načítania stránky po otvorenie ukážkového CSV cez výber súboru ubehlo **1,10 s** vrátane automatizovaného ovládania. Po uložení aplikácie a odpojení siete sa výber úlohy zobrazil za **49 ms**. Časy cez internet závisia aj od pripojenia a stavu vyrovnávacej pamäte hostingu.

## Dlhý časový úsek na mape

Pri samostatnej skúške som označil približne 201 000 po sebe idúcich meraní na trase s 250 000 bodmi. Pred úpravou kreslenia trvala snímka pri zmene mierky so zvýrazneným úsekom **312 ms**, po úprave **17 ms**. Ide o porovnanie dvoch webových zostáv na rovnakom počítači. Pri troch opakovaniach na každej verzii sa vždy vybral rovnaký čas od 09:14:03.000 do 20:24:50.200. Čas snímky je medián z troch behov, v každom sa použil medián ôsmich zmien mierky.

Pri veľkom počte bodov kreslí mapa jednu značku pre prekrývajúce sa merania v políčku 3 × 3 obrazové body. Zvýraznený úsek má v políčku prednosť. Všetky pôvodné merania ostávajú v štatistikách a pri výbere času. [Skúška s opakovanými prejazdmi](../web/tests/browser.mjs) kontroluje počet meraní každej siete, dostupné časy, výber na milisekundu aj počet prekreslení značiek.

## Firefox a WebKit

Rovnaké úlohy som zmeral aj vo Firefoxe 162.0.1 a WebKite 27.2 z Playwrightu. V oboch prípadoch ide o sedem behov po zahriatí. Prehliadače bežali postupne, pri každom som znovu meral aj desktop. Časy sú v milisekundách. Zmena v zátvorke sa vzťahuje na desktop v tom istom meraní.

| Úloha | Desktop pri teste Firefoxu | Firefox | Desktop pri teste WebKitu | WebKit |
|---|---:|---:|---:|---:|
| Trasa 5G NSA, dve CSV | 901,2 | 976 (+8,3 %) | 892,9 | 850 (−4,8 %) |
| Frekvencie LTE + 5G, dve CSV | 769,6 | 897 (+16,6 %) | 768,0 | 781 (+1,7 %) |
| Trasa 5G NSA, jedno SQC | 560,5 | 571 (+1,9 %) | 562,2 | 438 (−22,1 %) |
| Protokol obce, malá šablóna XLSX | 10,2 | 15 (+47,5 %) | 10,4 | 19 (+82,7 %) |

Mapa 250 000 pôvodných bodov sa vo Firefoxe otvorila za 476 ms a vo WebKite za 416 ms. Pri zmene mierky bol medián odstupu snímok 38 ms vo Firefoxe a 14 ms vo WebKite. Pri posudzovaní plynulosti treba zohľadniť aj grafické zrýchlenie a rozlíšenie konkrétneho zariadenia. Testovacia zostava WebKitu používa rovnaké jadro ako Safari, výsledky pre nainštalované Safari sa môžu líšiť.

## Zopakovanie

Po [zostavení webu](web.md#zostavenie-a-testy) spustite z koreňa repozitára v prostredí Bash alebo Zsh skúšku pre vybraný prehliadač. Pri porovnávaní rôznych prehliadačov spúšťajte skúšky postupne.

```sh
node web/node_modules/playwright-core/cli.js install firefox webkit
MEASURE_CHANNEL=chrome MEASURE_RUNS=7 MEASURE_ROWS=250000 MEASURE_FIXES=50000 npm --prefix web run bench -- --map
MEASURE_BROWSER=firefox MEASURE_RUNS=7 MEASURE_ROWS=250000 MEASURE_FIXES=50000 npm --prefix web run bench -- --map
MEASURE_BROWSER=webkit MEASURE_RUNS=7 MEASURE_ROWS=250000 MEASURE_FIXES=50000 npm --prefix web run bench -- --map
```

Premennú `MEASURE_CHANNEL` vynechajte pre Chromium nainštalované Playwrightom. Premennou `MEASURE_BENCH_OUT` môžete určiť cestu pre JSON so všetkými nameranými časmi. Príkaz vygeneruje vlastné vstupy v dočasnom priečinku. Strieda poradie desktopu a webu. Po každom behu porovná počty prečítaných riadkov, priradení, zón, výsledkov a bodov a kontrolné súčty celých CSV alebo rozbalených častí XLSX. Pri nezhode test skončí chybou. Súkromné merania na tento test netreba.
