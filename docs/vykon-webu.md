# Ako rýchlo spracuje 100mscript meranie

[Zmeny oproti starším verziám](vykon-blood.md) · [Postup merania](blood.md#zopakovanie-benchmarkov) · [Namerané hodnoty](benchmarks/none.json)

Nové jadro Blood beží na Macu priamo a v prehliadači cez WebAssembly. Pri siedmich väčších úlohách bez filtrov potreboval Chrome v mediáne **o 54,4 % viac času** než natívna verzia na tom istom počítači. Pri bežnej trase 5G NSA je to približne 0,33 s oproti 0,23 s. Pri dvoch súboroch po milióne riadkov je to 1,43 s oproti 0,93 s. Všetky výpočty prebiehajú lokálne.

## Od výberu dát po prípravu výsledkov

Časy sú v milisekundách. Každý riadok je medián siedmich behov po jednom zahrievacom behu. Percentá porovnávajú medián prehliadača s mediánom natívnej verzie. Súhrn v úvode je medián percentuálnych rozdielov siedmich úloh s CSV alebo SQC. Malé šablóny XLSX majú samostatné riadky, kde aj pár milisekúnd výrazne zmení percentá.

| Úloha | Mac | Chrome | Rozdiel | Čas navyše |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 225,4 | 329,8 | 104,4 | +46,3 % |
| Frekvencie LTE + 5G | 313,7 | 467,7 | 154,0 | +49,1 % |
| Trasa 5G NSA zo SQC | 98,0 | 182,7 | 84,7 | +86,4 % |
| Protokol obce XLSX | 1,5 | 6,1 | 4,6 | +299,7 % |
| Zóny z CSV | 219,9 | 339,5 | 119,6 | +54,4 % |
| Štvorce 5G NSA | 147,2 | 232,4 | 85,2 | +57,9 % |
| Územie s mriežkou | 193,2 | 312,9 | 119,7 | +62,0 % |
| Stanovištia z CSV | 256,8 | 362,1 | 105,3 | +41,0 % |
| Protokol stanovíšť XLSX | 1,3 | 4,5 | 3,2 | +257,1 % |

Obidva súbory CSV majú po 250 000 riadkov, spolu 38,9 MB. Pri 5G NSA je jeden hlavný a druhý doplnkový. SQC má 50 000 polôh GPS so správou LTE aj NR. Táto syntetická jazda sa dobre komprimuje. Veľká mriežka má 252 000 štvorcov. Pri skúške stanovíšť je polomer 2 000 m, aby sa dalo použiť celé rovnaké meranie. Pri oboch protokoloch ide o malé skúšobné zošity. Pri väčších šablónach sa časy môžu líšiť.

### Dve vlastné pravidlá filtrovania

Znova sme merali obe verzie so zhodnými [skúšobnými filtrami](../web/tests/fixtures.mjs). Používateľovi sa nijaké z týchto pravidiel v aplikácii automaticky nezapnú. [Podrobné merania s filtrami](benchmarks/rules.json)

| Úloha | Mac | Chrome | Rozdiel | Čas navyše |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 215,3 | 321,4 | 106,1 | +49,3 % |
| Frekvencie LTE + 5G | 314,5 | 471,5 | 157,0 | +49,9 % |
| Trasa 5G NSA zo SQC | 99,3 | 184,8 | 85,5 | +86,0 % |
| Protokol obce XLSX | 1,7 | 7,1 | 5,4 | +324,1 % |
| Zóny z CSV | 214,2 | 330,8 | 116,6 | +54,4 % |
| Štvorce 5G NSA | 136,8 | 227,8 | 91,0 | +66,6 % |
| Územie s mriežkou | 184,0 | 311,8 | 127,8 | +69,4 % |
| Stanovištia z CSV | 261,8 | 373,9 | 112,1 | +42,8 % |
| Protokol stanovíšť XLSX | 1,6 | 5,6 | 4,0 | +256,0 % |

### Väčšia jazda

Každé CSV má teraz milión riadkov a SQC má 250 000 polôh GPS. Kontrolný zošit zostáva malý. Pri 5G NSA z CSV sa do výsledkov zapísalo 148 852 riadkov a pripravilo 186 065 značiek pre mapu. [Všetky behy aj s kontrolou súradníc](benchmarks/million.json)

| Úloha | Mac | Chrome | Rozdiel | Čas navyše |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 929,0 | 1 427,2 | 498,2 | +53,6 % |
| Frekvencie LTE + 5G | 1 353,9 | 2 001,8 | 647,9 | +47,9 % |
| Trasa 5G NSA zo SQC | 493,1 | 900,7 | 407,6 | +82,6 % |
| Protokol obce XLSX | 1,5 | 6,2 | 4,7 | +320,9 % |

### Ďalšie prehliadače

Rovnaké základné vstupy bez filtrov, bez rozšíreného testu mriežky a stanovíšť. Merané v Chrome 156.0.8078.80, [Firefoxe 162.0.1](benchmarks/firefox.json) a [WebKite 27.2](benchmarks/webkit.json) cez Playwright. Výsledok WebKitu je údaj z testovacieho prehliadača. Rýchlosť konkrétnej verzie Safari závisí aj od jej nastavení a systému.

| Úloha | Mac | Chrome | Firefox | WebKit |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 225,4 | 329,8 | 367,0 | 321,0 |
| Frekvencie LTE + 5G | 313,7 | 467,7 | 526,0 | 452,0 |
| Trasa 5G NSA zo SQC | 98,0 | 182,7 | 219,0 | 175,0 |
| Protokol obce XLSX | 1,5 | 6,1 | 7,0 | 9,0 |

## Kde sa čas spotrebuje

Pri dlhých trasách väčšina času pripadá na kontrolu vstupov. Aplikácia počas nej už číta a pripravuje merania. Ak sa nezmenia vstupy ani relevantné nastavenia, tieto údaje použije pri výpočte. Mediány jednotlivých krokov sa nemusia presne sčítať na medián celku.

| Úloha | Kde | Náhľad | Kontrola | Výpočet s vrstvami | Export |
| --- | --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | Mac | 1,4 | 161,9 | 54,0 | 8,2 |
| Trasa 5G NSA z CSV | Chrome | 2,8 | 253,7 | 63,3 | 9,7 |
| Frekvencie LTE + 5G | Mac | 1,4 | 163,9 | 141,5 | 6,5 |
| Frekvencie LTE + 5G | Chrome | 2,7 | 269,0 | 194,7 | 1,4 |
| Trasa 5G NSA zo SQC | Mac | 0,1 | 76,3 | 17,4 | 4,6 |
| Trasa 5G NSA zo SQC | Chrome | 0,7 | 155,5 | 22,6 | 4,0 |
| Protokol obce XLSX | Mac | 0,1 | 0,2 | 0,2 | 1,0 |
| Protokol obce XLSX | Chrome | 0,6 | 3,9 | 1,4 | 0,1 |
| Zóny z CSV | Mac | 1,4 | 120,8 | 94,3 | 3,9 |
| Zóny z CSV | Chrome | 2,8 | 204,0 | 131,5 | 1,1 |
| Štvorce 5G NSA | Mac | 1,4 | 122,8 | 20,4 | 2,1 |
| Štvorce 5G NSA | Chrome | 2,7 | 205,9 | 22,9 | 0,7 |
| Územie s mriežkou | Mac | 1,4 | 168,4 | 20,5 | 2,7 |
| Územie s mriežkou | Chrome | 2,8 | 283,9 | 24,6 | 1,5 |
| Stanovištia z CSV | Mac | 1,4 | 249,1 | 3,9 | 2,6 |
| Stanovištia z CSV | Chrome | 2,6 | 355,8 | 3,3 | 0,3 |
| Protokol stanovíšť XLSX | Mac | 0,06 | 0,2 | 0,1 | 0,9 |
| Protokol stanovíšť XLSX | Chrome | 0,4 | 3,3 | 0,8 | 0,1 |

## Pamäť a rozptyl časov

Prvé dva stĺpce s číslami udávajú medián maxima v MiB (1 MiB = 1 048 576 bajtov). Na Macu je to maximum rezidentnej pamäte procesu výpočtu podľa `/usr/bin/time -l`. Vo webovom teste je to veľkosť lineárnej pamäte výpočtovej inštancie WebAssembly po exporte. Ďalšiu pamäť používajú prehliadač, vstupy, súbory na stiahnutie aj samotná mapa. Tieto dve metriky nemožno priamo porovnávať. Posledné dva stĺpce ukazujú časový interval prostrednej polovice behov v ms.

| Úloha | Mac · RSS | Chrome · Wasm | Mac · 25.–75. percentil času | Chrome · 25.–75. percentil času |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 208,7 | 170,0 | 225,1 – 225,8 | 328,1 – 330,1 |
| Frekvencie LTE + 5G | 219,8 | 155,1 | 312,0 – 314,9 | 466,0 – 468,1 |
| Trasa 5G NSA zo SQC | 65,0 | 44,9 | 97,7 – 98,9 | 182,6 – 183,7 |
| Protokol obce XLSX | 4,2 | 4,6 | 1,5 – 1,6 | 6,0 – 6,3 |
| Zóny z CSV | 173,5 | 129,6 | 219,8 – 221,1 | 338,6 – 342,6 |
| Štvorce 5G NSA | 137,8 | 115,1 | 146,3 – 148,0 | 231,7 – 232,4 |
| Územie s mriežkou | 115,0 | 110,8 | 192,1 – 193,5 | 312,6 – 313,1 |
| Stanovištia z CSV | 75,1 | 73,2 | 256,6 – 259,5 | 361,3 – 363,5 |
| Protokol stanovíšť XLSX | 4,0 | 4,5 | 1,2 – 1,5 | 4,5 – 4,8 |

Pri väčšej jazde platia rovnaké jednotky.

| Úloha | Mac · RSS | Chrome · Wasm | Mac · 25.–75. percentil času | Chrome · 25.–75. percentil času |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 816,9 | 616,1 | 927,1 – 929,8 | 1 420,5 – 1 428,8 |
| Frekvencie LTE + 5G | 849,6 | 609,4 | 1 350,6 – 1 358,1 | 2 000,8 – 2 004,0 |
| Trasa 5G NSA zo SQC | 311,9 | 193,8 | 491,0 – 493,8 | 900,3 – 902,3 |
| Protokol obce XLSX | 4,2 | 4,6 | 1,4 – 1,7 | 5,8 – 6,3 |

## Ako čítať výsledky

- Merané 31. 12. 2026 na Apple M4 s 24 GiB RAM, arm64, Darwin 27.2.0, Blood 0.0.28 a Node.js 26.0.0. Všetky časy vychádzajú zo syntetických meraní. Závisia aj od rýchlosti úložiska, prehliadača a zložitosti trasy.
- [Natívny test](../web/bench/native/src/main.blood) volá funkcie aplikácie v zostave release. [Webový test](../web/bench/browser.mjs) používa súbory `File`, skutočné pracovné vlákno a vrátené súbory `Blob`. Spustenie programu, prvá kompilácia WebAssembly, výber priečinka, ručné kroky, kontrolné súčty ani kreslenie obrazovky nie sú súčasťou uvedených časov.
- Výstupom natívnej verzie sú súbory na disku. Web dokončí meranie po príprave výsledkov na stiahnutie. Čas zápisu do cieľového priečinka prehliadačom závisí od zvoleného postupu.
- [Samostatné meranie otvorenia a opakovaného zobrazenia mapy](vykon-blood.md#rýchlosť-mapy) zahŕňa načítanie podkladu aj vykreslenie. [Podrobnosti o práci offline](mapa.md) vysvetľujú, ktoré časti mapy už má zariadenie uložené.
