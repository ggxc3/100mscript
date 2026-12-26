# Protokol o vyhodnotení meraní

[Začiatok](../README.md) · [Pokrytie](pokrytie.md) · [Úprava mapy](mapa.md#ako-upraviť-mapu-pre-protokol)

PDF vytvoríte z hotových výsledkov v desktopovej aplikácii. Funguje aj bez internetu. Pri úlohe **Obec alebo územie** stačí meranie SQC alebo CSV a mriežka. Na samotné PDF nepotrebujete šablónu Excelu.

Ak potrebujete vyplniť aj predpísaný zošit, začnite v časti **Protokoly** a pridajte [podklady pre príslušnú šablónu](pokrytie.md#protokoly-v-exceli). Z toho istého výpočtu môžete uložiť XLSX aj PDF.

## Ako uložiť PDF s vlastnou mapou

1. Po výpočte skontrolujte výsledky a upozornenia. Pre spoločné pokrytie obce zvoľte **Aspoň jedna sieť → Na mape**. Pre výsledky jedného operátora vyberte jeho riadok.
2. Vyberte technológiu a prostredie. Priblížte zvolenú časť obce. Ak chcete vidieť aj pôvodné merania, prepnite na **Obe vrstvy**. Tieto body ukazujú aj vzorky spred filtrovania a časových výrezov.
3. Cez **Vzhľad** upravte tvar a farbu značiek, hranice a výplň zón. Pri elipsách a trojuholníkoch vyberte natočenie podľa trasy GPS. Voľba **V smere** sleduje jazdu a **Kolmo 90°** otočí značky naprieč cestou. Ak chcete čistý výtlačok, vypnite zvýraznenie vybraného bodu.
4. Vyberte **Protokol PDF**. V časti **Tabuľky pokrytia** zvoľte **Oboje**, **Aspoň jedna sieť** alebo **Operátori**. Tento výber sa týka tabuliek. Pri prepínači **Vložiť mapu** vidíte, ktorá vrstva a koľko bodov sa dostane do prílohy. Zmeniť výrez môžete cez **Upraviť mapu → Použiť mapu v PDF**.
5. Podľa potreby doplňte miesto, dátum alebo obdobie merania, organizáciu, číslo protokolu a autora. Dátum vyhotovenia vyplní aplikácia. Názvy vstupných súborov sú predvolene skryté. Po zapnutí tejto voľby sa uvádzajú bez ciest k priečinkom.
6. Skontrolujte cieľový súbor a stlačte **Uložiť PDF**. Existujúci dokument prepíšete až po potvrdení. Vo výsledkoch môžete PDF otvoriť a skontrolovať. CSV a Excel sa ukladajú samostatne.

**Rýchle uloženie** je dostupné aj cez **Výsledky → Protokol PDF**. Ak ste mapu ešte neotvorili, aplikácia ponúkne výrez celého merania. Pri pokrytí predvolene ukáže spoločný výsledok hlavnej technológie. Ak ste už mapu upravili, prednosť má váš pohľad. Bez dostupných bodov sa uloží protokol s výsledkami bez mapovej prílohy.

## Ako čítať protokol

- **Výsledky** sa týkajú celého dokončeného výpočtu. Pri hodnotení pokrytia sa uvádza exteriér aj interiér a podľa dostupných údajov aj podiel obyvateľov. Každá technológia má vlastný základ. Pri spoločnom pokrytí sa každá navštívená zóna započíta raz. [Príklad pre tri zóny](pokrytie.md#aspoň-jedna-sieť).
- **Mapová príloha** ukazuje jeden zvolený výrez. Zachová priblíženie, vrstvy, farby, tvary aj natočenie značiek. Legenda obsahuje počty bodov v zobrazenom výreze. Pri prekrytí značiek sa jednotlivé body počítajú samostatne. Ak chcete odovzdať viac pohľadov, zmeňte mapu a uložte ďalšie PDF pod iným názvom.
- **Autor a podpis** majú miesto na prvej strane pri výsledkoch. Pri jednej obci sa spolu s miestom merania uvedie aj dostupný kód obce. Krátky zoznam súborov sa po zapnutí zobrazí pod podpisom, dlhší za tabuľkami.
- **Rozsah tabuliek** vyberáte samostatne od [stĺpcov v CSV](spracovanie.md#výber-stĺpcov-pri-ukladaní). PDF uvádza súhrny a pri protokole stanovíšť aj riadky zošita, ak sú zvolené jednotlivé siete. Na ďalšie spracovanie podrobných bodov použite CSV.

## Pred odovzdaním

Skontrolujte kód obce, termín merania a rozsah navštívených zón. Ak ste po výpočte zmenili podklady alebo pravidlá, spustite výpočet znova. Overte aj to, či sa môžu zdieľať zobrazené polohy a prípadné názvy súborov. Dokument obsahuje výsledky merania a miesto na vlastnoručný podpis. Žiadny elektronický podpis sa automaticky nepridáva.
