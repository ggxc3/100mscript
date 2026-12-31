# Výkon pred prepisom a po ňom

[Porovnanie webu s desktopom](vykon-webu.md) · [Ako zopakovať merania](blood.md#zopakovanie-benchmarkov) · [Kontrola údajov](blood.md#kontrola-uložených-časov)

Pri siedmich úlohách s CSV alebo SQC bez filtrov sa čas spracovania skrátil v mediáne o **55,9 % na Macu** a o **36,3 % v Chrome** oproti [poslednej kombinovanej verzii 7cf4b6f](https://github.com/ggxc3/100mscript/commit/7cf4b6f331ebfd031f4a29d754cea0eca46ebd84). Tá už niektoré výpočty vykonávala v jazyku Blood. Pri porovnaní s [predchádzajúcim jadrom v Ruste 23f5d11](https://github.com/ggxc3/100mscript/commit/23f5d1121903ea598480834ba9e13c6beea3ea83) sa čas skrátil o **73,9 % na Macu** a o **62,8 % v Chrome**.

Sú to výsledky celého programu pri rovnakých úlohách. Nová verzia šetrí opakované čítanie záznamov, používa iné rozloženie dát v pamäti a upravuje prístup k archívom SQC aj kreslenie mapy. Z týchto čísel nemožno určiť, koľko z rozdielu spôsobil samotný jazyk.

## Výsledky v skratke

Záporné čísla znamenajú kratší čas po zmene. V každom riadku je medián percentuálnych zmien pre jednotlivé úlohy s CSV alebo SQC. Pri veľkej jazde, Firefoxe, WebKite a opakovanom čítaní sú to tri úlohy, pri ostatných sedem. Súbory JSON obsahujú jednotlivé časy, merania pamäte, verzie, odtlačky zostáv a výsledkov. Ide iba o syntetické dáta.

| Predchádzajúca verzia | Dáta | Mac | Prehliadač | Web | Merania |
| --- | --- | ---: | ---: | ---: | ---: |
| 7cf4b6f | Bez filtrov | −55,9 % | Chrome | −36,3 % | [JSON](benchmarks/none.json) |
| 7cf4b6f | Dva filtre | −57,7 % | Chrome | −31,1 % | [JSON](benchmarks/rules.json) |
| 7cf4b6f | Veľká jazda | −56,0 % | Chrome | −30,9 % | [JSON](benchmarks/million.json) |
| 7cf4b6f | Bez filtrov | −56,0 % | Firefox | −25,0 % | [JSON](benchmarks/firefox.json) |
| 7cf4b6f | Bez filtrov | −55,6 % | WebKit | −32,8 % | [JSON](benchmarks/webkit.json) |
| 23f5d11 | Bez filtrov | −73,9 % | Chrome | −62,8 % | [JSON](benchmarks/pure-none.json) |
| 23f5d11 | Dva filtre | −72,1 % | Chrome | −60,0 % | [JSON](benchmarks/pure-rules.json) |
| 7cf4b6f | Opakované čítanie | −25,6 % | Chrome | −33,3 % | [JSON](benchmarks/reparse.json) |

Každá dvojica sa merala samostatne. [Porovnávací program](../web/bench/blood.mjs) najprv obe verzie zahrial, potom sedemkrát zmeral každú z nich. V jednotlivých kolách striedal poradie. Všetky časy nižšie sú mediány v milisekundách. Zmena je čas novej verzie delený časom staršej verzie, znížený o jednotku a vyjadrený v percentách. Percentá vychádzajú z [mediánov zaznamenaných v JSON](benchmarks/none.json) pred zaokrúhlením na jedno desatinné miesto v tabuľkách.

### Posledná kombinovaná verzia a nové jadro

Dve CSV majú po 250 000 riadkov. SQC má 50 000 polôh GPS a ku každej správu LTE aj NR. Pri území sa porovnáva aj mriežka s 252 000 záznamami. Oba testy XLSX majú malé vzorové šablóny.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 510,6 | 225,0 | −55,9 % | 481,8 | 329,5 | −31,6 % |
| Frekvencie LTE + 5G | 559,3 | 313,3 | −44,0 % | 672,6 | 465,3 | −30,8 % |
| Trasa 5G NSA zo SQC | 262,3 | 98,6 | −62,4 % | 263,9 | 181,5 | −31,2 % |
| Protokol obce XLSX | 7,9 | 1,5 | −80,4 % | 8,5 | 6,2 | −27,1 % |
| Zóny z CSV | 496,2 | 218,8 | −55,9 % | 598,6 | 341,6 | −42,9 % |
| Štvorce 5G NSA | 360,2 | 147,1 | −59,2 % | 362,1 | 230,6 | −36,3 % |
| Územie s mriežkou | 664,2 | 192,2 | −71,1 % | 1 080,2 | 312,3 | −71,1 % |
| Stanovištia z CSV | 525,6 | 257,3 | −51,0 % | 743,1 | 361,4 | −51,4 % |
| Protokol stanovíšť XLSX | 6,9 | 1,3 | −81,5 % | 6,4 | 4,5 | −29,7 % |

S dvoma používateľskými filtrami na sieť a frekvenciu vychádzajú tieto časy.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 502,9 | 212,6 | −57,7 % | 464,0 | 319,7 | −31,1 % |
| Frekvencie LTE + 5G | 561,5 | 315,9 | −43,7 % | 679,9 | 470,5 | −30,8 % |
| Trasa 5G NSA zo SQC | 268,2 | 99,7 | −62,8 % | 264,6 | 184,4 | −30,3 % |
| Protokol obce XLSX | 8,1 | 1,5 | −81,8 % | 9,3 | 6,9 | −25,8 % |
| Zóny z CSV | 420,1 | 211,4 | −49,7 % | 449,8 | 329,0 | −26,9 % |
| Štvorce 5G NSA | 357,9 | 135,7 | −62,1 % | 353,1 | 223,7 | −36,6 % |
| Územie s mriežkou | 673,1 | 184,3 | −72,6 % | 1 083,2 | 311,4 | −71,3 % |
| Stanovištia z CSV | 550,1 | 259,8 | −52,8 % | 759,7 | 372,7 | −50,9 % |
| Protokol stanovíšť XLSX | 7,5 | 1,4 | −81,4 % | 7,0 | 5,1 | −27,1 % |

Pri väčšej jazde majú oba súbory CSV po milióne riadkov a SQC má 250 000 polôh GPS. Posledný riadok je rovnaký malý kontrolný zošit ako vyššie.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 2 082,6 | 916,9 | −56,0 % | 1 976,3 | 1 411,3 | −28,6 % |
| Frekvencie LTE + 5G | 2 458,4 | 1 342,8 | −45,4 % | 2 867,3 | 1 980,6 | −30,9 % |
| Trasa 5G NSA zo SQC | 1 276,7 | 491,9 | −61,5 % | 1 306,3 | 896,4 | −31,4 % |
| Protokol obce XLSX | 7,9 | 1,4 | −82,3 % | 8,6 | 6,2 | −27,9 % |

### Firefox a WebKit

Rovnaké základné úlohy bez filtrov. Každý prehliadač porovnáva tú istú dvojicu zostáv.

| Úloha | Firefox predtým | Firefox teraz | Zmena | WebKit predtým | WebKit teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 497,0 | 368,0 | −26,0 % | 473,0 | 318,0 | −32,8 % |
| Frekvencie LTE + 5G | 698,0 | 524,0 | −24,9 % | 644,0 | 452,0 | −29,8 % |
| Trasa 5G NSA zo SQC | 292,0 | 219,0 | −25,0 % | 281,0 | 174,0 | −38,1 % |
| Protokol obce XLSX | 11,0 | 8,0 | −27,3 % | 12,0 | 9,0 | −25,0 % |

### Koľko zaváži opakované čítanie meraní

Pri bežnom spracovaní môžu výpočty využiť kontrolu už načítaných dát. Pri zmene súborov alebo rozhodujúcich parametrov sa údaje musia overiť znova. Meranie s `--reparse` vypína odovzdanie týchto údajov z kontroly do výpočtu. V pôvodnej natívnej verzii sa vstupy už predtým opakovane čítali. Pri webovom teste je odovzdávanie vypnuté na oboch stranách.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 512,1 | 381,2 | −25,6 % | 845,2 | 563,8 | −33,3 % |
| Frekvencie LTE + 5G | 559,3 | 478,4 | −14,5 % | 1 126,2 | 725,0 | −35,6 % |
| Trasa 5G NSA zo SQC | 262,4 | 173,9 | −33,7 % | 483,0 | 330,7 | −31,5 % |
| Protokol obce XLSX | 7,4 | 1,6 | −78,9 % | 8,7 | 6,0 | −31,0 % |

### Porovnanie s verziou 23f5d11

Pred prvým presunom výpočtov do Bloodu trvali rovnaké úlohy dlhšie. Obe zostavy sme spustili znova na tom istom počítači, s rovnakými vstupmi a prehliadačom.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 854,1 | 222,8 | −73,9 % | 907,7 | 327,4 | −63,9 % |
| Frekvencie LTE + 5G | 747,5 | 310,4 | −58,5 % | 825,6 | 464,1 | −43,8 % |
| Trasa 5G NSA zo SQC | 540,0 | 97,7 | −81,9 % | 457,9 | 181,2 | −60,4 % |
| Protokol obce XLSX | 8,2 | 1,5 | −82,3 % | 8,5 | 6,0 | −29,4 % |
| Zóny z CSV | 891,8 | 221,0 | −75,2 % | 925,1 | 338,0 | −63,5 % |
| Štvorce 5G NSA | 521,7 | 146,5 | −71,9 % | 545,1 | 229,8 | −57,8 % |
| Územie s mriežkou | 974,4 | 191,5 | −80,3 % | 1 474,3 | 311,8 | −78,9 % |
| Stanovištia z CSV | 677,5 | 254,7 | −62,4 % | 971,8 | 361,7 | −62,8 % |
| Protokol stanovíšť XLSX | 7,8 | 1,3 | −82,8 % | 6,1 | 4,7 | −23,0 % |

Rovnaká dvojica so skúšobnými filtrami.

| Úloha | Mac predtým | Mac teraz | Zmena | Web predtým | Web teraz | Zmena |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 832,5 | 213,0 | −74,4 % | 870,3 | 319,7 | −63,3 % |
| Frekvencie LTE + 5G | 755,3 | 314,7 | −58,3 % | 832,8 | 471,2 | −43,4 % |
| Trasa 5G NSA zo SQC | 542,9 | 99,9 | −81,6 % | 460,8 | 184,4 | −60,0 % |
| Protokol obce XLSX | 8,8 | 1,5 | −82,6 % | 9,5 | 6,7 | −29,5 % |
| Zóny z CSV | 758,5 | 211,5 | −72,1 % | 752,7 | 330,7 | −56,1 % |
| Štvorce 5G NSA | 468,4 | 135,8 | −71,0 % | 486,8 | 224,7 | −53,8 % |
| Územie s mriežkou | 858,1 | 185,5 | −78,4 % | 1 347,9 | 311,3 | −76,9 % |
| Stanovištia z CSV | 686,7 | 258,8 | −62,3 % | 981,5 | 372,4 | −62,1 % |
| Protokol stanovíšť XLSX | 8,2 | 1,3 | −83,8 % | 7,5 | 5,5 | −26,7 % |

## Rýchlosť mapy

Pri [meraní rozhrania](benchmarks/map.json) na trase so 150 000 bodmi v Chrome sa východisková obrazovka zobrazila za 41,4 ms v oboch verziách. Zobrazenie mapy po kliknutí sa skrátilo z 288,1 na 198,4 ms. Medián odstupu snímok pri pohybe bol v oboch prípadoch 16,7 ms. Na 95. percentile bol odstup predtým 18,2 a teraz 18,1 ms.

Samostatná skúška [predchádzajúcej](benchmarks/cache-previous.json) a [novej](benchmarks/cache.json) vyrovnávacej pamäte používa nový profil pre každé zo siedmich kôl. V každom kole sa trasa otvorí trikrát. Po prvom otvorení sa prejde späť na vstupy a znova na mapu. Nakoniec sa zavrie karta a otvorí nová bez pripojenia. Merania sú opäť vybrané zo súboru. Počet požiadaviek sa týka častí podkladu Freemap.

| Otvorenie toho istého výrezu | Predtým | Teraz | Zmena | Stiahnuté časti teraz |
| --- | ---: | ---: | ---: | ---: |
| Prvýkrát | 290,9 | 188,7 | −35,1 % | 9 |
| Opäť v rovnakej karte | 65,4 | 32,0 | −51,1 % | 0 |
| Nová karta bez internetu | 274,6 | 178,1 | −35,1 % | 0 |

Čas sa počíta od kliknutia po vykreslený snímok. Lokálny server oddeľuje rýchlosť spracovania od rýchlosti internetu. Obe verzie sťahovali podklad zo siete iba pri prvom zobrazení. Nová verzia navyše opakovane používa pripravené časti mapy v pamäti karty a účinnejšie pracuje s polohami. Po zmene územia alebo mierky môže byť potrebná ďalšia časť podkladu. [Používanie celej mapy offline](web.md)

## Pamäť a veľkosť súborov

Údaje sú v MiB. Na Macu ide o medián maximálnej rezidentnej pamäte procesu výpočtu. Na webe ide o maximum lineárnej pamäte výpočtového modulu, ktoré nezahŕňa celý prehliadač. Porovnávajte vždy rovnakú platformu. Referenciou je 7cf4b6f.

| Úloha | Mac predtým | Mac teraz | Web predtým | Web teraz |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 248,5 | 212,7 | 168,4 | 170,0 |
| Frekvencie LTE + 5G | 278,8 | 219,9 | 165,2 | 155,1 |
| Trasa 5G NSA zo SQC | 72,7 | 65,0 | 46,2 | 44,9 |
| Protokol obce XLSX | 12,1 | 4,2 | 4,6 | 4,6 |
| Zóny z CSV | 237,0 | 173,5 | 176,1 | 129,6 |
| Štvorce 5G NSA | 183,9 | 137,9 | 120,6 | 115,1 |
| Územie s mriežkou | 187,7 | 115,1 | 116,8 | 110,8 |
| Stanovištia z CSV | 147,1 | 75,1 | 88,4 | 73,2 |
| Protokol stanovíšť XLSX | 11,9 | 4,0 | 3,8 | 4,5 |

Nasledujú hodnoty pre veľkú jazdu.

| Úloha | Mac predtým | Mac teraz | Web predtým | Web teraz |
| --- | ---: | ---: | ---: | ---: |
| Trasa 5G NSA z CSV | 875,0 | 832,9 | 664,3 | 616,1 |
| Frekvencie LTE + 5G | 1 029,8 | 849,6 | 649,3 | 609,4 |
| Trasa 5G NSA zo SQC | 308,1 | 311,9 | 199,3 | 193,8 |
| Protokol obce XLSX | 12,1 | 4,2 | 4,6 | 4,6 |

Pamäť pri niektorých úlohách mierne stúpla. Napríklad pri malej šablóne stanovíšť potrebuje web približne o 0,7 MiB viac. Veľká jazda SQC spotrebovala na Macu približne o 4 MiB viac. Pri miliónových CSV sa pamäť na oboch platformách znížila.

Veľkosti súborov v bajtoch na tomto Macu a vo webovej zostave. Pole `cli` v správach o teste označuje merací program `compare_web`. Riadok `measure` uvádza samostatnú dávkovú aplikáciu. Výpočtový modul Wasm sa načítava oddelene od rozhrania. Mapový podklad Freemap je samostatný a tvorí väčšinu dát pri sťahovaní celej mapy.

| Súbor | Predtým | Teraz | Zmena |
| --- | ---: | ---: | ---: |
| Výpočtový modul Wasm | 9 895 160 | 2 331 816 | −76,4 % |
| Ten istý modul po gzip na úrovni 9 | 3 412 538 | 903 352 | −73,5 % |
| Rozhranie app.js | 690 147 | 716 402 | +3,8 % |
| Skutočný program measure pre Mac | 10 030 960 | 2 122 548 | −78,8 % |
| Natívny test compare_web | 10 115 024 | 2 188 792 | −78,4 % |

## Zhoda výstupov

- Pri každom opakovaní sa overujú počty riadkov, priradení, zón a bodov a odtlačky exportovaných CSV. Na rovnakej platforme boli CSV zo všetkých porovnaní zhodné po bajtoch. Pri XLSX sa porovnával obsah vrátane poradia, typov buniek, vzorcov a spojených oblastí. V skúšobných zošitoch to bolo 127 a 31 buniek. Zbalené archívy XLSX nemusia mať rovnaké bajty.
- Pri porovnaní Macu s webom pri veľkej jazde sa líši posledná číslica 88 súradníc. V CSV pre 5G NSA ide o 48 zemepisných dĺžok a 32 súradníc X v S-JTSK. Frekvencie majú štyri rozdiely v dĺžke polohy úseku a SQC ďalšie štyri v súradnici X. [Kontrola zaokrúhľovania](../web/bench/platform.mjs) vyžaduje, aby pôvodné programy mali presne tie isté rozdiely v tých istých riadkoch. Zhodovali sa aj rozhodnutia o pokrytí a výbere siete.
- Pri opakovanom otvorení sa nová mapa vo všetkých 21 zobrazeniach zhodovala pixel po pixeli. Pri porovnaní so staršou verziou sa mierne líšili vyhladené okraje. Najvyšší priemerný rozdiel v [kontrole obrazu](../web/bench/blood-ui.mjs) bol približne 0,0014 % stupnice farieb.
- Meranie používa [rovnaký hardvér a metodiku ako porovnanie platforiem](vykon-webu.md#ako-čítať-výsledky). Zahŕňa prípravu dát pre mapu. Otváranie okna, manuálne vyberanie súborov, sťahovanie z internetu ani tlač PDF nie sú súčasťou časov spracovania. Správnosť PDF má [vlastnú skúšku](../web/bench/documents.mjs).
