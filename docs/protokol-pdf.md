# Protokol o vyhodnotení meraní

[Začiatok](../README.md) · [Pokrytie](pokrytie.md) · [Úprava mapy](mapa.md#ako-upraviť-mapu-pre-protokol)

PDF vytvoríte z hotových výsledkov na desktope aj na webe. Pred prácou bez internetu si v prehliadači [uložte mapu](web.md#práca-bez-internetu). Pri úlohe **Obec alebo územie** stačí meranie SQC alebo CSV a mriežka. Na samotné PDF nepotrebujete šablónu Excelu.

Ak potrebujete vyplniť aj predpísaný zošit, začnite v časti **Protokoly** a pridajte [podklady pre príslušnú šablónu](pokrytie.md#protokoly-v-exceli). Z toho istého výpočtu môžete uložiť XLSX aj PDF.

## Ako uložiť mapy všetkých operátorov

Vo **Výsledkoch** vyberte **Protokol PDF**. Ponechajte **Tabuľky pokrytia → Oboje** a **Mapová príloha → Podľa tabuliek**. Stačí stlačiť **Uložiť PDF** raz. Aj keď ste predtým na mape pozerali len jednu sieť, PDF zahrnie všetky siete z tabuliek.

| Tabuľky pokrytia | Mapy v jednom PDF | Príklad pre LTE so štyrmi operátormi |
|---|---|---|
| **Oboje** | Každý operátor samostatne a na konci spoločné pokrytie | 5 máp |
| **Operátori** | Každý operátor samostatne | 4 mapy |
| **Aspoň jedna sieť** | Spoločné pokrytie | 1 mapa |

Pri viacerých technológiách sa mapy zoradia podľa tabuliek. Napríklad pri 5G NSA, LTE a GSM so štyrmi operátormi v každej technológii vytvorí **Oboje** spolu 15 máp. Vo formulári uvidíte počet máp ešte pred uložením. Na konkrétnu sieť sa v prehliadači PDF dostanete cez záložky.

Ak chcete len jeden konkrétny pohľad, vyberte **Iba aktuálna mapa**. Voľba **Bez máp** ponechá samotné výsledky a miesto na podpis. V pôvodných zónach a pri kontrole frekvencií voľba **Všetky siete** zahrnie všetky dostupné vrstvy výsledkov.

## Ako upraviť spoločný výrez a vzhľad

1. Po výpočte skontrolujte výsledky a upozornenia. Pre spoločné pokrytie obce zvoľte **Aspoň jedna sieť → Na mape**. Pre výsledky jedného operátora vyberte jeho riadok.
2. Vyberte prostredie **Vonku** alebo **Vnútri**. Výber platí pre celú sériu máp. Priblížte zvolenú časť obce. Ak chcete vidieť aj pôvodné merania, prepnite na **Obe vrstvy**. Tieto body ukazujú aj vzorky spred filtrovania a časových výrezov.
3. Cez **Vzhľad** upravte tvar a farbu značiek, hranice a výplň zón. Pri elipsách a trojuholníkoch vyberte natočenie podľa trasy GPS. Voľba **V smere** sleduje jazdu a **Kolmo 90°** otočí značky naprieč cestou. Ak chcete čistý výtlačok, vypnite zvýraznenie vybraného bodu.
4. Vyberte **Protokol PDF** a skontrolujte počet máp, technológie a prostredie. Výrez pre všetky strany zmeníte cez **Upraviť mapu → Použiť mapu v PDF**.
5. Podľa potreby doplňte miesto, dátum alebo obdobie merania, organizáciu, číslo protokolu a autora. Dátum vyhotovenia vyplní aplikácia. Názvy vstupných súborov sú predvolene skryté. Po zapnutí tejto voľby sa uvádzajú bez ciest k priečinkom.
6. Skontrolujte cieľový súbor a stlačte **Uložiť PDF**. Existujúci dokument prepíšete až po potvrdení. Vo výsledkoch môžete PDF otvoriť a skontrolovať. CSV a Excel sa ukladajú samostatne.

Ak ste mapu ešte neotvorili, aplikácia použije výrez celého merania. Bez dostupných bodov sa uloží protokol s výsledkami bez mapovej prílohy.

## Ako čítať protokol

- **Výsledky** sa týkajú celého dokončeného výpočtu. Pri hodnotení pokrytia sa uvádza exteriér aj interiér a podľa dostupných údajov aj podiel obyvateľov. Každá technológia má vlastný základ. Pri spoločnom pokrytí sa každá navštívená zóna započíta raz. [Príklad pre tri zóny](pokrytie.md#aspoň-jedna-sieť).
- **Mapová príloha** zachová výrez, priblíženie, farby, tvary aj natočenie značiek na všetkých stranách. Každá mapa má vlastnú legendu s počtami vo výreze. Pri prekrytí značiek sa jednotlivé body počítajú samostatne. Sieť s chýbajúcimi meraniami má na mape duté značky.
- **Pôvodné merania** pri voľbe **Obe vrstvy** ukazujú na každej mape len body príslušnej siete a technológie. Zachovajú sa aj filtre súboru a siete z mapy meraní. Ak ste mali otvorenú iba vrstvu **Merania**, jej mapa sa pripojí za mapy výsledkov raz. Na uloženie presne otvoreného pohľadu slúži **Iba aktuálna mapa**.
- **Autor a podpis** majú miesto na prvej strane pri výsledkoch. Pri jednej obci sa spolu s miestom merania uvedie aj dostupný kód obce. Krátky zoznam súborov sa po zapnutí zobrazí pod podpisom, dlhší za tabuľkami.
- **Rozsah tabuliek** vyberáte samostatne od [stĺpcov v CSV](spracovanie.md#výber-stĺpcov-pri-ukladaní). PDF uvádza súhrny a pri protokole stanovíšť aj riadky zošita, ak sú zvolené jednotlivé siete. Na ďalšie spracovanie podrobných bodov použite CSV.

## Pred odovzdaním

Skontrolujte kód obce, termín merania a rozsah navštívených zón. Ak ste po výpočte zmenili podklady alebo pravidlá, spustite výpočet znova. Overte aj to, či sa môžu zdieľať zobrazené polohy a prípadné názvy súborov. Dokument obsahuje výsledky merania a miesto na vlastnoručný podpis. Žiadny elektronický podpis sa automaticky nepridáva.
