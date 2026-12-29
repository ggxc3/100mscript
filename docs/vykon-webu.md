# Ako rýchlo spracuje 100mscript meranie

Meranie z 29. 12. 2026 na Macu s čipom Apple M4, arm64, Chrome 156.0.8078.80. Porovnanie používa [natívne funkcie desktopovej aplikácie](../web/bench/native.rs) v režime release a [webové jadro](../web/bench/browser.mjs) spustené v prehliadači cez rovnaké pracovné vlákno ako v aplikácii. Testovaná zostava webu má označenie `cc841566af6590d1`.

## Celkový čas

Tabuľka ukazuje medián siedmich behov po jednom zahrievacom behu. Kladné číslo znamená, že web potreboval viac času. Počítame náhľad súborov, kontrolu, výpočet vrátane prípravy údajov pre mapu a export CSV alebo XLSX.

| Úloha | Desktop | Web | Zmena času |
|---|---:|---:|---:|
| Trasa 5G NSA, dve CSV | 902,3 ms | 915,2 ms | +1,4 % |
| Frekvencie LTE + 5G, dve CSV | 761,3 ms | 855,3 ms | +12,3 % |
| Trasa 5G NSA, jedno SQC | 551,3 ms | 467,2 ms | −15,3 % |
| Protokol obce, malá šablóna XLSX | 9,9 ms | 12,6 ms | +27,0 % |

Obidva súbory CSV majú po 250 000 riadkov meraní, spolu približne 38,9 MB. Pri NSA je jeden hlavný a druhý doplnkový. SQC má 50 000 polôh GPS, ku každej jednu správu LTE a jednu NR. Táto syntetická jazda sa veľmi dobre komprimuje. Skúška protokolu používa malý vzor s jednou navštívenou zónou, SQC, GSM a mriežkou. Pri ňom je dôležitejší rozdiel v milisekundách než percentá. Na veľkom zošite môže byť pomer odlišný.

## Čo trvalo najdlhšie

Mediány jednotlivých krokov sú v milisekundách. Ich súčet sa môže mierne líšiť od mediánu celého behu.

| Úloha | Náhľad | Kontrola | Výpočet s vrstvami | Export |
|---|---:|---:|---:|---:|
| Trasa 5G NSA z CSV · desktop | 3,0 | 280,0 | 574,9 | 38,7 |
| Trasa 5G NSA z CSV · web | 4,6 | 519,4 | 364,2 | 27,5 |
| Frekvencie LTE + 5G · desktop | 2,8 | 250,4 | 489,1 | 19,1 |
| Frekvencie LTE + 5G · web | 4,8 | 557,4 | 290,6 | 2,7 |
| Trasa 5G NSA zo SQC · desktop | 0,9 | 241,9 | 285,4 | 22,4 |
| Trasa 5G NSA zo SQC · web | 0,9 | 393,0 | 61,6 | 11,5 |
| Protokol obce · desktop | 0,9 | 2,1 | 1,8 | 5,2 |
| Protokol obce · web | 0,7 | 7,7 | 4,1 | 0,2 |

Pri trase a frekvenciách web medzi kontrolou a prvým výpočtom ponechá v pamäti už načítané a priestorovo priradené merania. Po zmene prahov vyhodnotí podmienky nanovo. Kontrola webu tak môže byť dlhšia a následný výpočet kratší. Na desktope uvoľní kontrola načítané riadky a výpočet súbory znova prečíta. Pri protokoloch web prípravu zopakuje, pretože závery za doplnkové siete závisia aj od nastavených prahov.

Pri exporte desktop dokončí zápis na lokálny disk, web pripraví súbory v pamäti pre stiahnutie. Čas na výber priečinka, uloženie prehliadačom, spustenie programov, obsluhu formulárov, vykreslenie mapy a vytvorenie PDF nie je súčasťou porovnania. Preto tento výsledok opisuje bežný postup od zvolených dát po pripravený výstup. Nie je univerzálnym porovnaním rýchlosti strojového kódu a WebAssembly.

## Štart a mapa

Samostatná skúška cez lokálny HTTP server načítala a pripravila modul WebAssembly za 21,6 ms. Pri otvorení mapy 250 000 pôvodných bodov z jednej jazdy trvalo čítanie dát a vykreslenie vrátane lokálneho podkladu 824 ms. Pri 60 meraných krokoch zmeny mierky bol medián odstupu snímok 16,7 ms a 95. percentil 18,5 ms. Ide o jednu opakovanú trasu v prehliadači bez viditeľného okna. Prvé otvorenie cez internet, hustá mestská mapa aj iné zariadenie môžu trvať dlhšie.

## Zopakovanie

Po [zostavení webu a inštalácii prehliadača](web.md#zostavenie-a-testy) spustite z koreňa repozitára v prostredí Bash alebo Zsh nasledujúci príkaz.

```sh
MEASURE_CHANNEL=chrome MEASURE_RUNS=7 MEASURE_ROWS=250000 MEASURE_FIXES=50000 npm --prefix web run bench -- --map
```

Premennú `MEASURE_CHANNEL` vynechajte pre Chromium nainštalované Playwrightom. Premennou `MEASURE_BENCH_OUT` môžete určiť cestu pre JSON so všetkými nameranými časmi. Príkaz vygeneruje vlastné vstupy v dočasnom priečinku. Strieda poradie desktopu a webu. Po každom behu porovná počty prečítaných riadkov, priradení, zón, výsledkov a bodov a kontrolné súčty celých CSV alebo rozbalených častí XLSX. Pri nezhode test skončí chybou. Súkromné merania na tento test netreba.
