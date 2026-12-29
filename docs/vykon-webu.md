# Ako rýchlo spracuje 100mscript meranie

Meranie z 29. 12. 2026 na Macu s čipom Apple M4, arm64, Chrome 156.0.8078.80. Porovnanie používa [natívne funkcie desktopovej aplikácie](../web/bench/native.rs) v režime release a [webové jadro](../web/bench/browser.mjs) spustené v prehliadači cez rovnaké pracovné vlákno ako v aplikácii. Testovaná zostava webu má označenie `31cce399299d5665`.

## Celkový čas

Tabuľka ukazuje medián siedmich behov po jednom zahrievacom behu. Kladné číslo znamená, že web potreboval viac času. Počítame náhľad súborov, kontrolu, výpočet vrátane prípravy údajov pre mapu a export CSV alebo XLSX.

| Úloha | Desktop | Web | Zmena času |
|---|---:|---:|---:|
| Trasa 5G NSA, dve CSV | 903,4 ms | 927,0 ms | +2,6 % |
| Frekvencie LTE + 5G, dve CSV | 770,2 ms | 853,1 ms | +10,8 % |
| Trasa 5G NSA, jedno SQC | 552,6 ms | 473,8 ms | −14,3 % |
| Protokol obce, malá šablóna XLSX | 10,1 ms | 12,3 ms | +22,4 % |

Obidva súbory CSV majú po 250 000 riadkov meraní, spolu približne 38,9 MB. Pri NSA je jeden hlavný a druhý doplnkový. SQC má 50 000 polôh GPS, ku každej jednu správu LTE a jednu NR. Táto syntetická jazda sa veľmi dobre komprimuje. Skúška protokolu používa malý vzor s jednou navštívenou zónou, SQC, GSM a mriežkou. Pri ňom je dôležitejší rozdiel v milisekundách než percentá. Na veľkom zošite môže byť pomer odlišný.

## Čo trvalo najdlhšie

Mediány jednotlivých krokov sú v milisekundách. Ich súčet sa môže mierne líšiť od mediánu celého behu.

| Úloha | Náhľad | Kontrola | Výpočet s vrstvami | Export |
|---|---:|---:|---:|---:|
| Trasa 5G NSA z CSV · desktop | 3,0 | 288,6 | 572,5 | 37,8 |
| Trasa 5G NSA z CSV · web | 4,7 | 523,3 | 370,9 | 27,7 |
| Frekvencie LTE + 5G · desktop | 2,9 | 254,2 | 491,3 | 19,2 |
| Frekvencie LTE + 5G · web | 4,7 | 552,7 | 292,3 | 2,7 |
| Trasa 5G NSA zo SQC · desktop | 1,0 | 241,2 | 287,6 | 22,8 |
| Trasa 5G NSA zo SQC · web | 0,9 | 397,7 | 62,4 | 11,6 |
| Protokol obce · desktop | 1,0 | 2,1 | 1,8 | 5,1 |
| Protokol obce · web | 0,7 | 7,6 | 4,0 | 0,2 |

Pri trase a frekvenciách web medzi kontrolou a prvým výpočtom ponechá v pamäti už načítané a priestorovo priradené merania. Po zmene prahov vyhodnotí podmienky nanovo. Kontrola webu tak môže byť dlhšia a následný výpočet kratší. Na desktope uvoľní kontrola načítané riadky a výpočet súbory znova prečíta. Pri protokoloch web prípravu zopakuje, pretože závery za doplnkové siete závisia aj od nastavených prahov.

Pri exporte desktop dokončí zápis na lokálny disk, web pripraví súbory v pamäti pre stiahnutie. Čas na výber priečinka, uloženie prehliadačom, spustenie programov, obsluhu formulárov, vykreslenie mapy a vytvorenie PDF nie je súčasťou porovnania. Preto tento výsledok opisuje bežný postup od zvolených dát po pripravený výstup. Nie je univerzálnym porovnaním rýchlosti strojového kódu a WebAssembly.

## Štart a mapa

Samostatná skúška cez lokálny HTTP server načítala a pripravila modul WebAssembly za 21,6 ms. Pri otvorení mapy 250 000 pôvodných bodov z jednej jazdy trvalo čítanie dát a vykreslenie vrátane lokálneho podkladu 824 ms. Pri 60 meraných krokoch zmeny mierky bol medián odstupu snímok 16,6 ms a 95. percentil 18,3 ms. Ide o jednu opakovanú trasu v prehliadači bez viditeľného okna. Prvé otvorenie cez internet, hustá mestská mapa aj iné zariadenie môžu trvať dlhšie.

Pri troch otvoreniach [verejnej verzie](https://app-100mscript.jakubvysocan.chatgpt.site/) cez internet v čistých profiloch Chrome bol medián zobrazenia výberu úlohy **245 ms**. Od začiatku načítania stránky po otvorenie ukážkového CSV cez výber súboru ubehlo **1,15 s** vrátane automatizovaného ovládania. Po uložení aplikácie a odpojení siete sa výber úlohy zobrazil za **51 ms**. Časy cez internet závisia aj od pripojenia a stavu vyrovnávacej pamäte hostingu.

## Zopakovanie

Po [zostavení webu a inštalácii prehliadača](web.md#zostavenie-a-testy) spustite z koreňa repozitára v prostredí Bash alebo Zsh nasledujúci príkaz.

```sh
MEASURE_CHANNEL=chrome MEASURE_RUNS=7 MEASURE_ROWS=250000 MEASURE_FIXES=50000 npm --prefix web run bench -- --map
```

Premennú `MEASURE_CHANNEL` vynechajte pre Chromium nainštalované Playwrightom. Premennou `MEASURE_BENCH_OUT` môžete určiť cestu pre JSON so všetkými nameranými časmi. Príkaz vygeneruje vlastné vstupy v dočasnom priečinku. Strieda poradie desktopu a webu. Po každom behu porovná počty prečítaných riadkov, priradení, zón, výsledkov a bodov a kontrolné súčty celých CSV alebo rozbalených častí XLSX. Pri nezhode test skončí chybou. Súkromné merania na tento test netreba.
