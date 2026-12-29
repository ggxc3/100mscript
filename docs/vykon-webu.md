# Ako rýchlo spracuje 100mscript meranie

Meranie z 29. 12. 2026 na Macu s čipom Apple M4, arm64, Chrome 156.0.8078.80. Porovnanie používa [natívne funkcie desktopovej aplikácie](../web/bench/native.rs) v režime release a [webové jadro](../web/bench/browser.mjs) spustené v prehliadači cez rovnaké pracovné vlákno ako v aplikácii. Zostava `58036a6c0e57bb46` použitá pri meraní a publikovaná `656e8d8151f18ac5` majú zhodné rozhranie, výpočtový modul aj mapy. Novšia kontroluje súlad súborov pri ukladaní pre prácu offline.

## Celkový čas

Tabuľka ukazuje medián siedmich behov po jednom zahrievacom behu. Kladné číslo znamená, že web potreboval viac času. Počítame náhľad súborov, kontrolu, výpočet vrátane prípravy údajov pre mapu a export CSV alebo XLSX.

| Úloha | Desktop | Web | Zmena času |
|---|---:|---:|---:|
| Trasa 5G NSA, dve CSV | 862,2 ms | 895,8 ms | +3,9 % |
| Frekvencie LTE + 5G, dve CSV | 752,4 ms | 840,9 ms | +11,8 % |
| Trasa 5G NSA, jedno SQC | 575,8 ms | 469,8 ms | −18,4 % |
| Protokol obce, malá šablóna XLSX | 10,4 ms | 12,8 ms | +22,8 % |

Obidva súbory CSV majú po 250 000 riadkov meraní, spolu približne 38,9 MB. Pri NSA je jeden hlavný a druhý doplnkový. SQC má 50 000 polôh GPS, ku každej jednu správu LTE a jednu NR. Táto syntetická jazda sa veľmi dobre komprimuje. Skúška protokolu používa malý vzor s jednou navštívenou zónou, SQC, GSM a mriežkou. Pri ňom je dôležitejší rozdiel v milisekundách než percentá. Na veľkom zošite môže byť pomer odlišný.

## Čo trvalo najdlhšie

Mediány jednotlivých krokov sú v milisekundách. Ich súčet sa môže mierne líšiť od mediánu celého behu.

| Úloha | Náhľad | Kontrola | Výpočet s vrstvami | Export |
|---|---:|---:|---:|---:|
| Trasa 5G NSA z CSV · desktop | 2,7 | 272,7 | 551,6 | 37,6 |
| Trasa 5G NSA z CSV · web | 4,4 | 507,0 | 359,0 | 27,1 |
| Frekvencie LTE + 5G · desktop | 2,7 | 250,6 | 480,6 | 18,9 |
| Frekvencie LTE + 5G · web | 4,7 | 546,4 | 287,8 | 2,7 |
| Trasa 5G NSA zo SQC · desktop | 1,0 | 245,1 | 300,3 | 22,7 |
| Trasa 5G NSA zo SQC · web | 0,9 | 395,4 | 61,8 | 11,7 |
| Protokol obce · desktop | 1,0 | 2,2 | 1,8 | 5,4 |
| Protokol obce · web | 0,8 | 7,7 | 4,1 | 0,2 |

Pri trase a frekvenciách web medzi kontrolou a prvým výpočtom ponechá v pamäti už načítané a priestorovo priradené merania. Po zmene prahov vyhodnotí podmienky nanovo. Kontrola webu tak môže byť dlhšia a následný výpočet kratší. Na desktope uvoľní kontrola načítané riadky a výpočet súbory znova prečíta. Pri protokoloch web prípravu zopakuje, pretože závery za doplnkové siete závisia aj od nastavených prahov.

Pri exporte desktop dokončí zápis na lokálny disk, web pripraví súbory v pamäti pre stiahnutie. Čas na výber priečinka, uloženie prehliadačom, spustenie programov, obsluhu formulárov, vykreslenie mapy a vytvorenie PDF nie je súčasťou porovnania. Preto tento výsledok opisuje bežný postup od zvolených dát po pripravený výstup. Nie je univerzálnym porovnaním rýchlosti strojového kódu a WebAssembly.

## Štart a mapa

Samostatná skúška cez lokálny HTTP server načítala a pripravila modul WebAssembly za 22,9 ms. Pri otvorení mapy 250 000 pôvodných bodov z jednej jazdy trvalo čítanie dát a vykreslenie vrátane lokálneho podkladu 830 ms. Pri 60 meraných krokoch zmeny mierky bol medián odstupu snímok 16,7 ms a 95. percentil 18,4 ms. Ide o jednu opakovanú trasu v prehliadači bez viditeľného okna. Prvé otvorenie cez internet, hustá mestská mapa aj iné zariadenie môžu trvať dlhšie.

Pri troch otvoreniach [verejnej verzie](https://app-100mscript.jakubvysocan.chatgpt.site/) cez internet v čistých profiloch Chrome bol medián zobrazenia výberu úlohy **245 ms**. Od začiatku načítania stránky po otvorenie ukážkového CSV cez výber súboru ubehlo **1,15 s** vrátane automatizovaného ovládania. Po uložení aplikácie a odpojení siete sa výber úlohy zobrazil za **51 ms**. Časy cez internet závisia aj od pripojenia a stavu vyrovnávacej pamäte hostingu.

## Dlhý časový úsek na mape

Pri samostatnej skúške som označil približne 201 000 po sebe idúcich meraní na trase s 250 000 bodmi. Pred úpravou kreslenia trvala snímka pri zmene mierky so zvýrazneným úsekom **312 ms**, po úprave **17 ms**. Ide o porovnanie dvoch webových zostáv na rovnakom počítači. Pri troch opakovaniach na každej verzii sa vždy vybral rovnaký čas od 09:14:03.000 do 20:24:50.200. Čas snímky je medián z troch behov, v každom sa použil medián ôsmich zmien mierky.

Pri veľkom počte bodov kreslí mapa jednu značku pre prekrývajúce sa merania v políčku 3 × 3 obrazové body. Zvýraznený úsek má v políčku prednosť. Všetky pôvodné merania ostávajú v štatistikách a pri výbere času. [Skúška s opakovanými prejazdmi](../web/tests/browser.mjs) kontroluje počet meraní každej siete, dostupné časy, výber na milisekundu aj počet prekreslení značiek.

## Zopakovanie

Po [zostavení webu a inštalácii prehliadača](web.md#zostavenie-a-testy) spustite z koreňa repozitára v prostredí Bash alebo Zsh nasledujúci príkaz.

```sh
MEASURE_CHANNEL=chrome MEASURE_RUNS=7 MEASURE_ROWS=250000 MEASURE_FIXES=50000 npm --prefix web run bench -- --map
```

Premennú `MEASURE_CHANNEL` vynechajte pre Chromium nainštalované Playwrightom. Premennou `MEASURE_BENCH_OUT` môžete určiť cestu pre JSON so všetkými nameranými časmi. Príkaz vygeneruje vlastné vstupy v dočasnom priečinku. Strieda poradie desktopu a webu. Po každom behu porovná počty prečítaných riadkov, priradení, zón, výsledkov a bodov a kontrolné súčty celých CSV alebo rozbalených častí XLSX. Pri nezhode test skončí chybou. Súkromné merania na tento test netreba.
