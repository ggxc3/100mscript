# Výkon pred prepisom a po ňom

[Porovnanie webu s desktopom](vykon-webu.md) · [Ako zopakovať merania](blood.md#zopakovanie-benchmarkov) · [Kontrola údajov](blood.md#kontrola-uložených-časov)

Pri siedmich úlohách s CSV alebo SQC bez filtrov sa čas spracovania skrátil v mediáne o **55,9 % na Macu** a o **35,9 % v Chrome** oproti [poslednej kombinovanej verzii 7cf4b6f](https://github.com/ggxc3/100mscript/commit/7cf4b6f331ebfd031f4a29d754cea0eca46ebd84). Tá už niektoré výpočty vykonávala v jazyku Blood. Pri porovnaní s [predchádzajúcim jadrom v Ruste 23f5d11](https://github.com/ggxc3/100mscript/commit/23f5d1121903ea598480834ba9e13c6beea3ea83) sa čas skrátil o **74,2 % na Macu** a o **62,7 % v Chrome**.

Sú to výsledky celého programu pri rovnakých úlohách. Nová verzia šetrí opakované čítanie záznamov, používa iné rozloženie dát v pamäti a upravuje prístup k archívom SQC aj kreslenie mapy. Z týchto čísel nemožno určiť, koľko z rozdielu spôsobil samotný jazyk.

## Výsledky v skratke

Záporné čísla znamenajú kratší čas po zmene. V každom riadku je medián percentuálnych zmien pre jednotlivé úlohy s CSV alebo SQC. Pri veľkej jazde, Firefoxe, WebKite a opakovanom čítaní sú to tri úlohy, pri ostatných sedem. Súbory JSON obsahujú jednotlivé časy, merania pamäte, verzie, odtlačky zostáv a výsledkov. Ide iba o syntetické dáta.

| Predchádzajúca verzia | Dáta | Mac | Prehliadač | Web | Merania |
| --- | --- | ---: | ---: | ---: | ---: |
| 7cf4b6f | Bez filtrov | −55,9 % | Chrome | −35,9 % | [JSON](benchmarks/none.json) |
| 7cf4b6f | Dva filtre | −57,3 % | Chrome | −31,2 % | [JSON](benchmarks/rules.json) |
| 7cf4b6f | Veľká jazda | −56,0 % | Chrome | −30,3 % | [JSON](benchmarks/million.json) |
| 7cf4b6f | Bez filtrov | −55,8 % | Firefox | −25,3 % | [JSON](benchmarks/firefox.json) |
| 7cf4b6f | Bez filtrov | −56,8 % | WebKit | −33,7 % | [JSON](benchmarks/webkit.json) |
| 23f5d11 | Bez filtrov | −74,2 % | Chrome | −62,7 % | [JSON](benchmarks/pure-none.json) |
| 23f5d11 | Dva filtre | −72,1 % | Chrome | −60,0 % | [JSON](benchmarks/pure-rules.json) |
| 7cf4b6f | Opakované čítanie | −24,3 % | Chrome | −33,6 % | [JSON](benchmarks/reparse.json) |

Každá dvojica sa merala samostatne. [Porovnávací program](../web/bench/blood.mjs) najprv obe verzie zahrial, potom sedemkrát zmeral každú z nich. V jednotlivých kolách striedal poradie. Všetky časy nižšie sú mediány v milisekundách. Zmena je čas novej verzie delený časom staršej verzie, znížený o jednotku a vyjadrený v percentách. Percentá vychádzajú z [mediánov zaznamenaných v JSON](benchmarks/none.json) pred zaokrúhlením na jedno desatinné miesto v tabuľkách.

### Posledná kombinovaná verzia a nové jadro

Dve CSV majú po 250 000 riadkov. SQC má 50 000 polôh GPS a ku každej správu LTE aj NR. Pri území sa porovnáva aj mriežka s 252 000 záznamami. Oba testy XLSX majú malé vzorové šablóny.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 511,0 | 225,4 | −55,9 % | 482,2 | 329,8 | −31,6 % |
| Frekvencie LTE + 5G | 563,1 | 313,7 | −44,3 % | 674,4 | 467,7 | −30,6 % |
| Trasa 5G NSA zo SQC | 263,3 | 98,0 | −62,8 % | 263,9 | 182,7 | −30,8 % |
| Protokol obce XLSX | 8,2 | 1,5 | −81,3 % | 8,7 | 6,1 | −29,9 % |
| Zóny z CSV | 494,2 | 219,9 | −55,5 % | 594,9 | 339,5 | −42,9 % |
| Štvorce 5G NSA | 361,8 | 147,2 | −59,3 % | 362,5 | 232,4 | −35,9 % |
| Územie s mriežkou | 667,0 | 193,2 | −71,0 % | 1 079,5 | 312,9 | −71,0 % |
| Stanovištia z CSV | 528,5 | 256,8 | −51,4 % | 740,6 | 362,1 | −51,1 % |
| Protokol stanovíšť XLSX | 7,3 | 1,3 | −82,6 % | 6,3 | 4,5 | −28,6 % |

S dvoma používateľskými filtrami na sieť a frekvenciu vychádzajú tieto časy.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 503,8 | 215,3 | −57,3 % | 467,1 | 321,4 | −31,2 % |
| Frekvencie LTE + 5G | 563,1 | 314,5 | −44,2 % | 683,0 | 471,5 | −31,0 % |
| Trasa 5G NSA zo SQC | 268,0 | 99,3 | −62,9 % | 265,3 | 184,8 | −30,3 % |
| Protokol obce XLSX | 8,2 | 1,7 | −79,5 % | 9,4 | 7,1 | −24,5 % |
| Zóny z CSV | 422,4 | 214,2 | −49,3 % | 453,4 | 330,8 | −27,0 % |
| Štvorce 5G NSA | 359,9 | 136,8 | −62,0 % | 355,4 | 227,8 | −35,9 % |
| Územie s mriežkou | 674,0 | 184,0 | −72,7 % | 1 086,4 | 311,8 | −71,3 % |
| Stanovištia z CSV | 549,4 | 261,8 | −52,4 % | 761,5 | 373,9 | −50,9 % |
| Protokol stanovíšť XLSX | 7,2 | 1,6 | −78,2 % | 7,6 | 5,6 | −26,3 % |

Pri väčšej jazde majú oba súbory CSV po milióne riadkov a SQC má 250 000 polôh GPS. Posledný riadok je rovnaký malý kontrolný zošit ako vyššie.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 2 112,0 | 929,0 | −56,0 % | 1 976,4 | 1 427,2 | −27,8 % |
| Frekvencie LTE + 5G | 2 477,5 | 1 353,9 | −45,4 % | 2 873,5 | 2 001,8 | −30,3 % |
| Trasa 5G NSA zo SQC | 1 279,6 | 493,1 | −61,5 % | 1 310,0 | 900,7 | −31,2 % |
| Protokol obce XLSX | 8,1 | 1,5 | −81,8 % | 8,6 | 6,2 | −27,9 % |

### Firefox a WebKit

Rovnaké základné úlohy bez filtrov. Každý prehliadač porovnáva tú istú dvojicu zostáv.

| Úloha | Firefox predtým | Firefox teraz | Zmena | WebKit predtým | WebKit teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 498,0 | 367,0 | −26,3 % | 484,0 | 321,0 | −33,7 % |
| Frekvencie LTE + 5G | 701,0 | 526,0 | −25,0 % | 654,0 | 452,0 | −30,9 % |
| Trasa 5G NSA zo SQC | 293,0 | 219,0 | −25,3 % | 281,0 | 175,0 | −37,7 % |
| Protokol obce XLSX | 11,0 | 7,0 | −36,4 % | 12,0 | 9,0 | −25,0 % |

### Koľko zaváži opakované čítanie meraní

Pri bežnom spracovaní môžu výpočty využiť kontrolu už načítaných dát. Pri zmene súborov alebo rozhodujúcich parametrov sa údaje musia overiť znova. Meranie s `--reparse` vypína odovzdanie týchto údajov z kontroly do výpočtu. V pôvodnej natívnej verzii sa vstupy už predtým opakovane čítali. Pri webovom teste je odovzdávanie vypnuté na oboch stranách.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 512,0 | 387,7 | −24,3 % | 845,8 | 561,2 | −33,6 % |
| Frekvencie LTE + 5G | 562,3 | 479,8 | −14,7 % | 1 125,3 | 722,8 | −35,8 % |
| Trasa 5G NSA zo SQC | 262,9 | 173,6 | −34,0 % | 486,7 | 340,9 | −30,0 % |
| Protokol obce XLSX | 8,5 | 1,4 | −83,4 % | 10,2 | 7,6 | −25,5 % |

### Porovnanie s verziou 23f5d11

Pred prvým presunom výpočtov do Bloodu trvali rovnaké úlohy dlhšie. Obe zostavy sme spustili znova na tom istom počítači, s rovnakými vstupmi a prehliadačom.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 882,4 | 227,4 | −74,2 % | 918,2 | 328,5 | −64,2 % |
| Frekvencie LTE + 5G | 752,5 | 312,3 | −58,5 % | 830,7 | 465,6 | −44,0 % |
| Trasa 5G NSA zo SQC | 541,2 | 98,3 | −81,8 % | 458,4 | 182,2 | −60,3 % |
| Protokol obce XLSX | 8,0 | 1,6 | −80,6 % | 8,6 | 6,0 | −30,2 % |
| Zóny z CSV | 891,6 | 221,0 | −75,2 % | 929,5 | 338,8 | −63,5 % |
| Štvorce 5G NSA | 521,3 | 146,7 | −71,9 % | 544,9 | 231,1 | −57,6 % |
| Územie s mriežkou | 979,3 | 193,4 | −80,3 % | 1 477,8 | 312,6 | −78,8 % |
| Stanovištia z CSV | 679,2 | 257,6 | −62,1 % | 971,1 | 361,9 | −62,7 % |
| Protokol stanovíšť XLSX | 7,4 | 1,3 | −82,8 % | 6,4 | 4,4 | −31,3 % |

Rovnaká dvojica so skúšobnými filtrami.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 835,4 | 214,7 | −74,3 % | 871,7 | 322,7 | −63,0 % |
| Frekvencie LTE + 5G | 752,6 | 316,2 | −58,0 % | 833,5 | 471,2 | −43,5 % |
| Trasa 5G NSA zo SQC | 542,6 | 99,4 | −81,7 % | 460,4 | 184,3 | −60,0 % |
| Protokol obce XLSX | 8,6 | 1,5 | −82,1 % | 9,6 | 6,8 | −29,2 % |
| Zóny z CSV | 760,5 | 211,9 | −72,1 % | 751,5 | 330,3 | −56,0 % |
| Štvorce 5G NSA | 471,2 | 136,9 | −70,9 % | 484,9 | 225,6 | −53,5 % |
| Územie s mriežkou | 857,5 | 185,4 | −78,4 % | 1 347,6 | 312,4 | −76,8 % |
| Stanovištia z CSV | 685,9 | 261,5 | −61,9 % | 982,9 | 373,8 | −62,0 % |
| Protokol stanovíšť XLSX | 7,8 | 1,2 | −84,9 % | 7,5 | 5,4 | −28,0 % |

## Rýchlosť mapy

Pri [meraní rozhrania](benchmarks/map.json) na trase so 150 000 bodmi v Chrome sa východisková obrazovka otvorila za 41,6 ms v pôvodnej verzii a za 41,9 ms v novej. Zobrazenie mapy po kliknutí sa skrátilo z 289,6 na 197,7 ms. Pri pohybe mapy zostal medián odstupu snímok v oboch verziách 16,7 ms. Na 95. percentile boli odstupy 18,1 ms a 18,2 ms.

Samostatná skúška [predchádzajúcej](benchmarks/cache-previous.json) a [novej](benchmarks/cache.json) vyrovnávacej pamäte používa nový profil pre každé zo siedmich kôl. V každom kole sa trasa otvorí trikrát. Po prvom otvorení sa prejde späť na vstupy a znova na mapu. Nakoniec sa zavrie karta a otvorí nová bez pripojenia. Merania sú opäť vybrané zo súboru. Počet požiadaviek sa týka častí podkladu Freemap.

| Otvorenie toho istého výrezu | Predtým | Teraz | Zmena | Stiahnuté časti teraz |
| --- | ---: | ---: | ---: | ---: |
| Prvýkrát | 287,1 | 188,0 | −34,5 % | 9 |
| Opäť v rovnakej karte | 65,4 | 32,0 | −51,1 % | 0 |
| Nová karta bez internetu | 273,5 | 178,0 | −34,9 % | 0 |

Čas sa počíta od kliknutia po vykreslený snímok. Lokálny server oddeľuje rýchlosť spracovania od rýchlosti internetu. Obe verzie sťahovali podklad zo siete iba pri prvom zobrazení. Nová verzia si pri rovnakom výreze ponechá aj vykreslený podklad v pamäti karty. Merania a výsledky vykreslí nanovo. Po zmene územia alebo mierky môže byť potrebná ďalšia časť podkladu. [Používanie celej mapy offline](web.md)

## Pamäť a veľkosť súborov

Údaje sú v MiB. Na Macu ide o medián maximálnej rezidentnej pamäte procesu výpočtu. Na webe ide o maximum lineárnej pamäte výpočtového modulu, ktoré nezahŕňa celý prehliadač. Porovnávajte vždy rovnakú platformu. Referenciou je 7cf4b6f.

| Úloha | Mac predtým | Mac teraz | Web predtým | Web teraz |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 248,6 | 208,7 | 168,4 | 170,0 |
| Frekvencie LTE + 5G | 278,8 | 219,8 | 165,2 | 155,1 |
| Trasa 5G NSA zo SQC | 72,7 | 65,0 | 46,2 | 44,9 |
| Protokol obce XLSX | 12,1 | 4,2 | 4,6 | 4,6 |
| Zóny z CSV | 236,9 | 173,5 | 176,1 | 129,6 |
| Štvorce 5G NSA | 183,9 | 137,8 | 120,6 | 115,1 |
| Územie s mriežkou | 187,7 | 115,0 | 116,8 | 110,8 |
| Stanovištia z CSV | 147,1 | 75,1 | 88,4 | 73,2 |
| Protokol stanovíšť XLSX | 11,9 | 4,0 | 3,8 | 4,5 |

Nasledujú hodnoty pre veľkú jazdu.

| Úloha | Mac predtým | Mac teraz | Web predtým | Web teraz |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 875,0 | 816,9 | 664,3 | 616,1 |
| Frekvencie LTE + 5G | 1 029,8 | 849,6 | 649,3 | 609,4 |
| Trasa 5G NSA zo SQC | 308,1 | 311,9 | 199,3 | 193,8 |
| Protokol obce XLSX | 12,1 | 4,2 | 4,6 | 4,6 |

Pamäť pri niektorých úlohách mierne stúpla. Napríklad pri malej šablóne stanovíšť potrebuje web približne o 0,7 MiB viac. Veľká jazda SQC spotrebovala na Macu približne o 4 MiB viac. Pri miliónových CSV sa pamäť na oboch platformách znížila.

Veľkosti súborov v bajtoch na tomto Macu a vo webovej zostave. Pole `cli` v správach o teste označuje merací program `compare_web`. Riadok `measure` uvádza samostatnú dávkovú aplikáciu. Výpočtový modul Wasm sa načítava oddelene od rozhrania. Mapový podklad Freemap je samostatný a tvorí väčšinu dát pri sťahovaní celej mapy.

| Súbor | Predtým | Teraz | Zmena |
| --- | ---: | ---: | ---: |
| Výpočtový modul Wasm | 9 895 160 | 2 331 792 | −76,4 % |
| Ten istý modul po gzip na úrovni 9 | 3 412 538 | 903 350 | −73,5 % |
| Rozhranie app.js | 690 147 | 716 402 | +3,8 % |
| Skutočný program measure pre Mac | 10 030 960 | 2 122 548 | −78,8 % |
| Natívny test compare_web | 10 115 024 | 2 188 792 | −78,4 % |

## Zhoda výstupov

- Pri každom opakovaní sa overujú počty riadkov, priradení, zón a bodov a odtlačky exportovaných CSV. Na rovnakej platforme boli CSV zo všetkých porovnaní zhodné po bajtoch. Pri XLSX sa porovnával obsah vrátane poradia, typov buniek, vzorcov a spojených oblastí. V skúšobných zošitoch to bolo 127 a 31 buniek. Zbalené archívy XLSX nemusia mať rovnaké bajty.
- Pri porovnaní Macu s webom pri veľkej jazde sa líši posledná číslica 88 súradníc. V CSV pre 5G NSA ide o 48 zemepisných dĺžok a 32 súradníc X v S-JTSK. Frekvencie majú štyri rozdiely v dĺžke polohy úseku a SQC ďalšie štyri v súradnici X. [Kontrola zaokrúhľovania](../web/bench/platform.mjs) vyžaduje, aby pôvodné programy mali presne tie isté rozdiely v tých istých riadkoch. Zhodovali sa aj rozhodnutia o pokrytí a výbere siete.
- Pri opakovanom otvorení sa nová mapa vo všetkých 21 zobrazeniach zhodovala pixel po pixeli. Pri porovnaní so staršou verziou sa mierne líšili vyhladené okraje. Najvyšší priemerný rozdiel v [kontrole obrazu](../web/bench/blood-ui.mjs) bol približne 0,0 014 % stupnice farieb.
- Meranie používa [rovnaký hardvér a metodiku ako porovnanie platforiem](vykon-webu.md#ako-čítať-výsledky). Zahŕňa prípravu dát pre mapu. Otváranie okna, manuálne vyberanie súborov, sťahovanie z internetu ani tlač PDF nie sú súčasťou časov spracovania. Správnosť PDF má [vlastnú skúšku](../web/bench/documents.mjs).
