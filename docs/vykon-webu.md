# Ako rýchlo spracuje 100mscript meranie

[Zmeny oproti starším verziám](vykon-blood.md) · [Postup merania](blood.md#zopakovanie-benchmarkov) · [Namerané hodnoty](benchmarks/none.json)

Nové jadro Blood beží na Macu priamo a v prehliadači cez WebAssembly. Pri siedmich väčších úlohách bez filtrov potreboval Chrome v mediáne **o 56,1 % viac času** než natívna verzia na tom istom počítači. Pri bežnej trase 5G NSA je to približne 0,33 s oproti 0,22 s. Pri dvoch súboroch po milióne riadkov je to 1,41 s oproti 0,92 s. Všetky výpočty prebiehajú lokálne.

## Od výberu dát po prípravu výsledkov

Časy sú v milisekundách. Každý riadok je medián siedmich behov po jednom zahrievacom behu. Percentá porovnávajú medián prehliadača s mediánom natívnej verzie. Súhrn v úvode je medián percentuálnych rozdielov siedmich úloh s CSV alebo SQC. Malé šablóny XLSX majú samostatné riadky, kde aj pár milisekúnd výrazne zmení percentá.

| Úloha | Mac | Chrome | Rozdiel | Čas navyše |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 225,0 | 329,5 | 104,5 | +46,5 % |
| Frekvencie LTE + 5G | 313,3 | 465,3 | 152,0 | +48,5 % |
| Trasa 5G NSA zo SQC | 98,6 | 181,5 | 82,9 | +84,1 % |
| Protokol obce XLSX | 1,5 | 6,2 | 4,7 | +303,6 % |
| Zóny z CSV | 218,8 | 341,6 | 122,8 | +56,1 % |
| Štvorce 5G NSA | 147,1 | 230,6 | 83,5 | +56,8 % |
| Územie s mriežkou | 192,2 | 312,3 | 120,2 | +62,5 % |
| Stanovištia z CSV | 257,3 | 361,4 | 104,1 | +40,5 % |
| Protokol stanovíšť XLSX | 1,3 | 4,5 | 3,2 | +251,6 % |

Obidva súbory CSV majú po 250 000 riadkov, spolu 38,9 MB. Pri 5G NSA je jeden hlavný a druhý doplnkový. SQC má 50 000 polôh GPS so správou LTE aj NR. Táto syntetická jazda sa dobre komprimuje. Veľká mriežka má 252 000 štvorcov. Pri skúške stanovíšť je polomer 2 000 m, aby sa dalo použiť celé rovnaké meranie. Pri oboch protokoloch ide o malé skúšobné zošity. Pri väčších šablónach sa časy môžu líšiť.

### Dve vlastné pravidlá filtrovania

Znova sme merali obe verzie so zhodnými [skúšobnými filtrami](../web/tests/fixtures.mjs). Používateľovi sa nijaké z týchto pravidiel v aplikácii automaticky nezapnú. [Podrobné merania s filtrami](benchmarks/rules.json)

| Úloha | Mac | Chrome | Rozdiel | Čas navyše |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 212,6 | 319,7 | 107,1 | +50,4 % |
| Frekvencie LTE + 5G | 315,9 | 470,5 | 154,6 | +48,9 % |
| Trasa 5G NSA zo SQC | 99,7 | 184,4 | 84,7 | +85,0 % |
| Protokol obce XLSX | 1,5 | 6,9 | 5,4 | +367,5 % |
| Zóny z CSV | 211,4 | 329,0 | 117,6 | +55,6 % |
| Štvorce 5G NSA | 135,7 | 223,7 | 88,0 | +64,9 % |
| Územie s mriežkou | 184,3 | 311,4 | 127,1 | +68,9 % |
| Stanovištia z CSV | 259,8 | 372,7 | 112,9 | +43,4 % |
| Protokol stanovíšť XLSX | 1,4 | 5,1 | 3,7 | +267,7 % |

### Väčšia jazda

Každé CSV má teraz milión riadkov a SQC má 250 000 polôh GPS. Kontrolný zošit zostáva malý. Pri 5G NSA z CSV sa do výsledkov zapísalo 148 852 riadkov a pripravilo 186 065 značiek pre mapu. [Všetky behy aj s kontrolou súradníc](benchmarks/million.json)

| Úloha | Mac | Chrome | Rozdiel | Čas navyše |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 916,9 | 1 411,3 | 494,4 | +53,9 % |
| Frekvencie LTE + 5G | 1 342,8 | 1 980,6 | 637,8 | +47,5 % |
| Trasa 5G NSA zo SQC | 491,9 | 896,4 | 404,4 | +82,2 % |
| Protokol obce XLSX | 1,4 | 6,2 | 4,8 | +341,9 % |

### Ďalšie prehliadače

Rovnaké základné vstupy bez filtrov, bez rozšíreného testu mriežky a stanovíšť. Merané v Chrome 156.0.8078.80, [Firefoxe 162.0.1](benchmarks/firefox.json) a [WebKite 27.2](benchmarks/webkit.json) cez Playwright. Výsledok WebKitu je údaj z testovacieho prehliadača. Rýchlosť konkrétnej verzie Safari závisí aj od jej nastavení a systému.

| Úloha | Mac | Chrome | Firefox | WebKit |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 225,0 | 329,5 | 368,0 | 318,0 |
| Frekvencie LTE + 5G | 313,3 | 465,3 | 524,0 | 452,0 |
| Trasa 5G NSA zo SQC | 98,6 | 181,5 | 219,0 | 174,0 |
| Protokol obce XLSX | 1,5 | 6,2 | 8,0 | 9,0 |

## Kde sa čas spotrebuje

Pri dlhých trasách väčšina času pripadá na kontrolu vstupov. Aplikácia počas nej už číta a pripravuje merania. Ak sa nezmenia vstupy ani relevantné nastavenia, tieto údaje použije pri výpočte. Mediány jednotlivých krokov sa nemusia presne sčítať na medián celku.

| Úloha | Kde | Náhľad | Kontrola | Výpočet s vrstvami | Export |
| --- | --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | Mac | 1,4 | 161,0 | 53,9 | 8,4 |
| Trasa 5G NSA z CSV | Chrome | 2,8 | 253,0 | 63,2 | 9,7 |
| Frekvencie LTE + 5G | Mac | 1,4 | 165,2 | 140,3 | 7,0 |
| Frekvencie LTE + 5G | Chrome | 2,8 | 267,2 | 193,5 | 1,9 |
| Trasa 5G NSA zo SQC | Mac | 0,1 | 76,5 | 17,3 | 4,6 |
| Trasa 5G NSA zo SQC | Chrome | 0,8 | 154,2 | 22,5 | 4,0 |
| Protokol obce XLSX | Mac | 0,10 | 0,2 | 0,2 | 1,0 |
| Protokol obce XLSX | Chrome | 0,6 | 4,0 | 1,5 | 0,1 |
| Zóny z CSV | Mac | 1,4 | 119,4 | 94,4 | 4,0 |
| Zóny z CSV | Chrome | 2,7 | 202,8 | 135,7 | 1,1 |
| Štvorce 5G NSA | Mac | 1,4 | 122,4 | 20,1 | 2,6 |
| Štvorce 5G NSA | Chrome | 2,6 | 204,4 | 22,9 | 0,7 |
| Územie s mriežkou | Mac | 1,4 | 168,0 | 20,3 | 2,6 |
| Územie s mriežkou | Chrome | 2,9 | 283,6 | 24,5 | 0,9 |
| Stanovištia z CSV | Mac | 1,4 | 249,7 | 4,0 | 2,8 |
| Stanovištia z CSV | Chrome | 2,6 | 355,2 | 3,3 | 0,3 |
| Protokol stanovíšť XLSX | Mac | 0,06 | 0,2 | 0,1 | 0,9 |
| Protokol stanovíšť XLSX | Chrome | 0,4 | 3,2 | 0,9 | 0,1 |

## Pamäť a rozptyl časov

Prvé dva stĺpce s číslami udávajú medián maxima v MiB (1 MiB = 1 048 576 bajtov). Na Macu je to maximum rezidentnej pamäte procesu výpočtu podľa `/usr/bin/time -l`. Vo webovom teste je to veľkosť lineárnej pamäte výpočtovej inštancie WebAssembly po exporte. Ďalšiu pamäť používajú prehliadač, vstupy, súbory na stiahnutie aj samotná mapa. Tieto dve metriky nemožno priamo porovnávať. Posledné dva stĺpce ukazujú časový interval prostrednej polovice behov v ms.

| Úloha | Mac · RSS | Chrome · Wasm | Mac · 25.–75. percentil času | Chrome · 25.–75. percentil času |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 212,7 | 170,0 | 224,5 – 226,3 | 328,1 – 329,6 |
| Frekvencie LTE + 5G | 219,9 | 155,1 | 312,6 – 315,3 | 464,6 – 465,6 |
| Trasa 5G NSA zo SQC | 65,0 | 44,9 | 98,2 – 98,9 | 181,2 – 181,8 |
| Protokol obce XLSX | 4,2 | 4,6 | 1,4 – 1,7 | 5,9 – 6,3 |
| Zóny z CSV | 173,5 | 129,6 | 218,5 – 219,6 | 338,2 – 344,1 |
| Štvorce 5G NSA | 137,9 | 115,1 | 146,4 – 147,6 | 230,1 – 230,8 |
| Územie s mriežkou | 115,1 | 110,8 | 191,1 – 193,2 | 312,0 – 312,6 |
| Stanovištia z CSV | 75,1 | 73,2 | 256,6 – 259,1 | 361,1 – 362,1 |
| Protokol stanovíšť XLSX | 4,0 | 4,5 | 1,3 – 1,4 | 4,5 – 4,6 |

Pri väčšej jazde platia rovnaké jednotky.

| Úloha | Mac · RSS | Chrome · Wasm | Mac · 25.–75. percentil času | Chrome · 25.–75. percentil času |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 832,9 | 616,1 | 913,3 – 918,6 | 1 410,6 – 1 420,8 |
| Frekvencie LTE + 5G | 849,6 | 609,4 | 1 333,9 – 1 344,7 | 1 977,5 – 1 982,3 |
| Trasa 5G NSA zo SQC | 311,9 | 193,8 | 491,0 – 492,7 | 896,3 – 897,1 |
| Protokol obce XLSX | 4,2 | 4,6 | 1,2 – 1,6 | 6,0 – 6,4 |

## Ako čítať výsledky

- Merané 31. 12. 2026 na Apple M4 s 24 GiB RAM, arm64, Darwin 27.2.0, Blood 0.0.28 a Node.js 26.0.0. Všetky časy vychádzajú zo syntetických meraní. Závisia aj od rýchlosti úložiska, prehliadača a zložitosti trasy.
- [Natívny test](../web/bench/native/src/main.blood) volá funkcie aplikácie v zostave release. [Webový test](../web/bench/browser.mjs) používa súbory `File`, skutočné pracovné vlákno a vrátené súbory `Blob`. Spustenie programu, prvá kompilácia WebAssembly, výber priečinka, ručné kroky, kontrolné súčty ani kreslenie obrazovky nie sú súčasťou uvedených časov.
- Výstupom natívnej verzie sú súbory na disku. Web dokončí meranie po príprave výsledkov na stiahnutie. Čas zápisu do cieľového priečinka prehliadačom závisí od zvoleného postupu.
- [Samostatné meranie otvorenia a opakovaného zobrazenia mapy](vykon-blood.md#rýchlosť-mapy) zahŕňa načítanie podkladu aj vykreslenie. [Podrobnosti o práci offline](mapa.md) vysvetľujú, ktoré časti mapy už má zariadenie uložené.
