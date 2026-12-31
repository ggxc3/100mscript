# 100mscript v prehliadači

**[Otvoriť web](https://app-100mscript.jakubvysocan.chatgpt.site/)** · [Podklady a postup pre každú úlohu](../README.md#čo-chcete-vytvoriť) · [Meranie výkonu](vykon-webu.md)

Na začiatku si vyberte zóny, protokol, frekvencie alebo pôvodné zóny. Web pracuje so súbormi CSV aj ROMES SQC. Šablóny XLSX podľa druhu protokolu a definičnú mriežku pre obec treba vybrať rovnako ako na desktope. Mapa a PDF sú dostupné vo výsledkoch.

**Výsledky si stiahnite pred zatvorením alebo obnovením karty.** Rozpracované úlohy môžete počas práce striedať. V stĺpci `Zdrojovy_subor` pri frekvenciách uvidíte názov súboru. Prehliadač neposkytuje cestu v počítači. Pri viacerých súboroch s rovnakým názvom ich pred importom pomenujte odlišne, aby sa dali rozlíšiť aj v exporte. Prehliadač riadi cieľový priečinok a môže druhé automatické stiahnutie zablokovať. Oba súbory ostanú na obrazovke **Pripravené súbory** s vlastnými tlačidlami **Stiahnuť**. Skontrolujte, či sú v stiahnutých súboroch obidva.

## Práca bez internetu

1. Pri prvom otvorení použite internet a bežné okno prehliadača. V hornej lište vyberte **Mapa offline a informácie o aplikácii**.
2. Počkajte na správu **Aplikácia je pripravená na prácu offline**. Program si uloží potrebné súbory. Bez kompletného podkladu môžete počítať aj exportovať, na mape sú dostupné iba už načítané oblasti.
3. Na cestu stlačte **Stiahnuť celú mapu** alebo **Doplniť celú mapu**. Freemap Slovenska zaberie približne 255 MB plus priestor na samotný program. Prerušené sťahovanie sa dá doplniť.
4. Po potvrdení odpojte internet, otvorte rovnakú adresu v tom istom profile a vyskúšajte výrez, ktorý budete potrebovať. Pri neúplnom podklade web upozorní na chýbajúcu časť mapy. PDF je vtedy možné uložiť aj bez mapovej prílohy.

Prehliadač môže úložisko vyprázdniť pri nedostatku miesta, po vymazaní dát stránky alebo pri ukončení súkromného prehliadania. Ak je práca bez siete nevyhnutná, prenosný desktop má celý mapový podklad priamo v balíku. Obe verzie vychádzajú z rovnakej [databázy Freemap Slovakia a OpenStreetMap](../assets/freemap/), zdroj a licenciu ODbL nájdete aj [priamo pri mapových dátach](https://app-100mscript.jakubvysocan.chatgpt.site/atlas/ODbL.txt).

### Pri návrate na mapu

Na prvé otvorenie výrezu potrebuje web príslušné časti Freemap. Tie, ktoré už v tomto profile má, použije znova aj po obnovení stránky. Pri posúvaní načíta iba chýbajúce časti. V otvorenej karte si ponecháva aj nedávno vykreslené dlaždice. Opätovné vykreslenie bodov, popisov a výberov preto zvyčajne trvá kratšie. Pri inej mierke, po zmene podkladu alebo pri nedostatku miesta môže byť potrebné niektoré časti dočítať. Výber meraní a rozpracované výsledky sa do tohto úložiska nezapisujú.

## Súkromie a limity

- Pri novej úlohe začnite bez filtrov alebo otvorte **Súbory → Filtre sietí → Pridať TXT**. Zapnúť sa dajú iba platné nahrané pravidlá. Pri ďalšej úlohe ich vyberte znova.
- Program číta výhradne vybrané súbory. Merania, tabuľky, filtre používateľa a vygenerované výsledky spracúva lokálne. Aplikácia nemá službu na odosielanie meraní ani zdieľané úložisko výsledkov.
- Hosting prijíma bežné požiadavky na otvorenie stránky, verziu programu a verejné súbory. Na verejnej stránke prebieha aj bezpečnostné overenie prehliadača zo strany hostingu. Mapa pri pripojení doťahuje potrebné časti podkladu z rovnakého webu. Z požadovaných častí sa môže dať odvodiť približná oblasť. Ak chcete pracovať bez takýchto požiadaviek, stiahnite celý podklad ešte pred otvorením meraní a odpojte internet.
- V prehliadači ostáva vzhľad, na vyžiadanie parametre výpočtu a vyrovnávacia pamäť verejných podkladov. Denník v karte môže obsahovať názvy súborov. Pred skopírovaním alebo poslaním ho skontrolujte.
- Použite moderný prehliadač s WebAssembly SIMD, webovými pracovnými vláknami a podporou lokálnych súborov. Výpočty bežia mimo hlavnej stránky. Veľké nahrávky sa čítajú po 256 KiB. Dekódované merania, vrstvy mapy, náhľady a výstupy potrebujú operačnú pamäť. Adresný priestor jedného 32-bitového modulu je obmedzený a prehliadač môže nastaviť nižší limit. Pri nedostatku pamäte použite desktop, najmä ak sa súbory musia vyhodnotiť spolu.
- Web a desktop používajú samostatné rozhrania. Výber súborov, sťahovanie, niektoré systémové skratky, mierka a vyhladzovanie mapy závisia od prehliadača. Dávkový nástroj `measure` zostáva natívny.

## Projekt

| Umiestnenie | Úloha |
|---|---|
| `blood/src`, `blood/workflow`, `blood/cartography` | Spoločné spracovanie meraní, filtrovanie, navigácia a výpočty mapy |
| `blood/src/session.blood`, `blood/src/job.blood` | Kontrola údajov, plán výpočtu, výsledky, mapové vrstvy, CSV, XLSX a PDF |
| `web/panel`, `web/src/panel.ts` | Samostatný modul Bloodu pre formuláre, ovládanie a mapu, vložený do `app.js` |
| `desktop`, `native`, `disk` | Natívne rozhranie, dávkový nástroj a súborové operácie mimo prehliadača |
| `web/engine` | Modul Bloodu pre `wasm32-unknown-unknown`. Spracúva príkazy z pracovného vlákna a používa zdieľané jadro |
| `web/src` | Rozhranie v TypeScripte a Preacte, webové pracovné vlákno, súborové operácie v pamäti a režim offline |
| `web/src/map` | Freemap, vrstvy a výber bodov, úprava značiek, mapové prílohy pre PDF |
| `web/build`, `web/tests`, `web/bench` | Zostavenie, overenie zhody s natívnymi výstupmi, skúšky rozhrania a výkonu |

Metodiku upravujeme v [spoločnom jadre](blood.md). Zmeny obrazoviek overujeme v Preacte aj v [natívnom okne](desktop.md). Web aj desktop si po kontrole môžu ponechať pripravené merania pre jeden výpočet. Pred použitím sa kontrolujú vstupy a pravidlá. Ak sa zmenili účinné prahy alebo korekcie pomocnej siete LTE, jej výber sa zopakuje. Protokoly so šablónou sa pripravujú znova. Aplikácia nepoužíva údaje jednej jazdy na spracovanie ďalšej.

## Zostavenie a testy

Použite Node.js 24 alebo novší, npm, Python 3.9 alebo novší, Git, Blood 0.0.28 a LLVM 21 s LLD. Pre web musí byť dostupný príkaz `wasm-ld`. [Príprava zostavy](blood.md#zostavenie) opisuje aj beh bez siete.

```sh
python3 scripts/setup_blood.py --web
npm --prefix web ci --ignore-scripts
npm --prefix web run check
npm --prefix web run build
python3 scripts/build.py native
npm --prefix web test
python3 tests/replay.py --web
node web/node_modules/playwright-core/cli.js install chromium
npm --prefix web run test:browser
python3 -m http.server 8080 --bind 127.0.0.1 --directory web/dist
```

Otvorte [lokálnu adresu](http://127.0.0.1:8080/). Prehliadač potrebuje HTTP na lokálnej slučke alebo HTTPS na hostingu. Dvojité kliknutie na HTML nestačí. Pri zmene iba kódu v `web/src` použite `node web/build/app.mjs --ui-only` po prvom úplnom zostavení.

Premenná `MEASURE_CHANNEL=chrome` vyberie systémový Chrome. Pre ďalšie prehliadače nainštalujte príslušné binárky Playwrightu a nastavte `MEASURE_BROWSER=firefox` alebo `webkit`. Voľba `MEASURE_TEST_OFFLINE=full` uloží pri skúške aj celý podklad. `MEASURE_TEST_URL` zvolí namiesto lokálnej zostavy adresu už nasadeného webu. Skúšky pracujú s umelými meraniami a ukladajú náhľady do ignorovaného priečinka `output/playwright`.

## Nasadenie

Pri bežnom odoslaní do `main` a pri pull requeste sa spustia samostatné kontroly [desktopu](../.github/workflows/ci.yml) a [webu](../.github/workflows/web.yml). Úspešná úloha Web ponúkne zostavu `100mscript-web` na sedem dní. Verejná adresa sa samotným pushom nemení. Desktopové vydanie má vlastný postup.

1. Skontrolujte výsledok automatických testov a identitu zostavy. Publikujte iba obsah overeného `web/dist`, bez zdrojových meraní, pracovných priečinkov, konfigurácie používateľa a testovacích dát. Na Sites má rozbalený archív limit 256 MiB vrátane hlavičiek TAR. Veľkosť celého pripraveného archívu v bajtoch overíte cez `gzip -dc cesta/k/baliku.tar.gz | wc -c`. Pri balení na Macu pomáha nastaviť `COPYFILE_DISABLE=1`, aby sa nepridávali pomocné súbory `._*`.
2. V existujúcom projekte **100mscript** na ChatGPT Sites nahraďte statický adresár `dist` overenou zostavou. Zachovajte adresu aj nastavenie prístupu. Uložte verziu, nasaďte ju a overte dokončenie nasadenia. Prístupové údaje do repozitára nepatria.
3. Na verejnej adrese zopakujte skúšky s `MEASURE_TEST_URL` v čistom profile. Pri probléme vráťte poslednú funkčnú verziu v Sites.
4. Pri otvorení stránky a návrate na kartu prehliadač skontroluje aktualizácie. Keď sú všetky súbory pripravené, uvidíte okno **Nová verzia je pripravená**. Počas výpočtu sa zobrazí až po jeho skončení. **Aktualizovať teraz** obnoví iba túto kartu. V ostatných môžete pokračovať aj bez pripojenia. Neuložené výsledky si môžete najprv stiahnuť cez **Najprv uložiť**. Po voľbe **Neskôr** okno znovu otvoríte tlačidlom **Nová verzia** hore. V obnovenej karte treba súbory opäť vybrať. Uložené nezmenené časti Freemap zostanú dostupné.

Ak prechádzate zo staršej verzie, ktorá ešte písala o zatvorení všetkých kariet, po dokončení sťahovania uložte výsledky a obnovte iba tú kartu, ktorú chcete aktualizovať.
