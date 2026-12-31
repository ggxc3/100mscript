# Ako načítať meranie ROMES priamo zo SQC

[Začiatok](../README.md) · [Pokrytie a protokoly](pokrytie.md) · [Mapa](mapa.md) · [Zóny a frekvencie](spracovanie.md)

**Vložte pôvodný súbor `.sqc` do riadka s hlavným meraním.** Aplikácia ho otvorí lokálne. Nepotrebujete ROMES, internet, rozbalenie archívu ani dočasný export do CSV. Pôvodný súbor ostane nezmenený.

## Čo vybrať v aplikácii

| Čo potrebujete | Ako postupovať pri SQC s LTE aj 5G NR |
|---|---|
| Trasa, štvorce, územie alebo stanovištia | Vyberte technológiu **LTE**, **5G SA** alebo **5G NSA**. Pri NSA sa automaticky pridá LTE z rovnakého merania. Pri území pridajte mriežku CSV. |
| Protokol stanovíšť | Vložte jedno SQC za každé stanovište a šablónu XLSX. Pri NSA záznamy zostanú spárované podľa súborov. |
| Protokol obce | Pridajte aj GSM v CSV, mriežku CSV a šablónu XLSX. Pri priamom 5G potrebuje Excel aj tabuľku LTE. Riadok **Zo SQC** už máte vyplnený. |
| Frekvencie LTE + 5G | Pri jednom SQC môžete ponechať obe technológie alebo vybrať len jednu. Aplikácia použije `Frequency` pre LTE a `SSRef` pre 5G v Hz. |
| Pôvodné zóny | Vyberte **LTE** alebo **5G NR**. Pri zapnutej synchronizácii je hlavným meraním 5G NR a doplnkovým LTE. Názov automatického výstupu rozlišuje technológiu. |

Ak chcete vidieť polohu alebo zvoliť časový úsek, otvorte **Ukázať na mape** alebo **Čas → Vybrať na mape**. Keď sú aktívne oba skenery, pri názve súboru na mape nájdete aj technológiu. Poloha a signál sú z pôvodného merania pred aplikovaním filtrov.

**Prečo môže byť pokrytie 5G NSA nulové aj pri silnom signáli 5G?** Pri výpočte trasy alebo štvorcov musí mať meranie 5G v nastavenom časovom okne aj potvrdenie od rovnakej siete v LTE. Skontrolujte v LTE príznak `5G NR`. Hodnota `yes` potvrdzuje NSA. Hodnota `no` ho nepotvrdzuje. Prázdne pole a `---` sa pri párovaní preskočia. Ak sa pre niektorú sieť nepodarí potvrdiť ani jedno vybrané meranie, v kontrole dát uvidíte jej MCC/MNC a použitú toleranciu. Pri hodnotení samotného 5G SA sa toto potvrdenie nevyžaduje.

## Ako zmenšiť výsledné súbory

Po výpočte vyberte **Uložiť výsledky → Vybrať stĺpce**. Každý súbor má vlastný výber. Pri frekvenciách môžete napríklad pre 5G ponechať `SSRef` a pre LTE `Frequency`. V oboch súboroch je dostupná aj odvodená `Frekvencia_Hz`. Pri pokrytí vyberte **Najlepší operátor**, ak chcete za každé miesto a technológiu celý riadok jedinej siete. Ponechajte aj zvolenú dvojicu signálov, napríklad `SS_PBCH-RSRP` a `SS_PBCH-SINR`. Do nej sa pri chýbajúcom meraní dopĺňajú hodnoty −175 a −20. Vynechané stĺpce ostávajú dostupné pre výpočet, mapu a [PDF](protokol-pdf.md).

Výber funguje aj pri pôvodných meraniach CSV. [Podrobný postup a nastavenie pre CLI](spracovanie.md#výber-stĺpcov-pri-ukladaní).

## Kedy ešte potrebujete CSV

- Tento import je overený na záznamoch ROMES so skenermi R&S LTE a 5G NR (TSME) a GPS. Rozpoznáva jeden záznam `.rscmd` v archíve, jeden prijímač GPS a po jednom skeneri príslušnej technológie. Iné verzie, viacero rovnakých skenerov alebo iné meracie profily môžu vyžadovať pôvodný export CSV.
- GSM, mriežku obce a šablónu Excelu dodajte osobitne, ak ich zvolená úloha potrebuje. Ak v SQC nie je požadovaná technológia, vyberte inú alebo použite príslušné meranie z iného súboru.
- Automatické párovanie LTE funguje pri sade hlavných SQC s oboma skenermi a bez ručne vybratých doplnkových LTE. Keď kombinujete SQC a CSV, vyberte zodpovedajúce LTE osobitne, pri stanovištiach v rovnakom poradí ako hlavné merania. Nepridávajte SQC aj jeho vlastný CSV export ako dve merania tej istej technológie.
- Ak ďalší nástroj potrebuje všetky diagnostické stĺpce výrobcu, použite jeho export. Aplikácia načíta polia potrebné na výpočty a mapu. Názov zdroja a číslo riadka zodpovedajú zvolenému skeneru v SQC, preto sa môžu líšiť od CSV s úvodnou hlavičkou.

## Ako funguje import

Náhľad číta hlavičku a zoznam skenerov. Pri spracovaní sa číta priamo binárny záznam RSCMD v archíve. Obsahuje presnejšie údaje o signáli než súhrnná databáza v SQZ. Aplikácia priradí k meraniam čas s milisekundami, polohu GPS vrátane interpolovaných polôh uložených prístrojom, rýchlosť, výšku, frekvenciu, kanál, PCI a dostupné údaje o sieti. Pri LTE sleduje aj priebežný príznak NR. Pri 5G sprístupní jednotlivé lúče, doplnkovú PLMN a dostupné hodnoty pre SSS, DM_RS, PBCH, PSS, SSS_PBCH a SS_PBCH. Chýbajúca identita siete zostane prázdna pre bežné pravidlá aplikácie.

Čas UTC sa odvodí zo začiatku merania v hlavičke a času vzorky. Vďaka tomu mapa, časové výrezy aj párovanie 5G s LTE rozlíšia aj dve rovnaké miestne hodiny pri jesennej zmene času. V porovnávanom exporte bol samostatný stĺpec UTC posunutý o mesiac oproti miestnemu dátumu a hlavičke SQC. Posun sa do importu neprenáša.

Kanály LTE sa vypočítajú z frekvencie pre pásma B1, B3, B7, B8, B20, B28 pod 791 MHz, B42 a B43 podľa [ETSI TS 136 101, časť 5.7.3](https://www.etsi.org/deliver/etsi_ts/136100_136199/136101/17.14.00_60/ts_136101v171400p.pdf#page=189). Kanály 5G NR používajú raster FR1 podľa [ETSI TS 138 104, časť 5.4.2.1](https://www.etsi.org/deliver/etsi_ts/138100_138199/138104/17.13.00_60/ts_138104v171300p.pdf#page=49). Pri nerozpoznanom formáte alebo nepodporovanej frekvencii sa výpočet zastaví. Na súbory SQC sa po načítaní vzťahujú tie isté filtre, výrezy, prahy aj výpočty ako na CSV.

## Dávkové spracovanie cez measure

`measure --preview jazda.sqc` vypíše jednu schému JSON za každý rozpoznaný skener. Na výpočet uložte napríklad tento súbor ako `uloha.json` a spustite `measure uloha.json`. Príklad vyhodnotí 5G NSA na 100 m úsekoch. LTE sa načíta z toho istého SQC.

```json
{
  "mode": "coverage",
  "input_file_paths": ["jazda.sqc"],
  "zone_mode": "segments",
  "zone_size_m": 100,
  "coverage": {"technology": "5g_nsa"}
}
```

Pre pôvodné zóny je predvolená hodnota `sqc_technology` rovná `lte`. Pre 5G použite nasledujúci zápis.

```json
{
  "mode": "zones",
  "file_path": "jazda.sqc",
  "sqc_technology": "5g"
}
```

V režime frekvencií stačí uviesť cestu k SQC raz. Ak chcete spracovať len jeden skener alebo kombinovať SQC s CSV, uveďte požadované technológie cez [`frequency_inputs`](../examples/frekvencie.json). Dvojité pridanie rovnakej technológie z toho istého súboru je chyba.

```json
{
  "mode": "frequencies",
  "file_path": "jazda.sqc",
  "frequency_lte_bv_mhz": 2.5,
  "frequency_5g_bv_mhz": 5
}
```

### Overenie ďalšieho meracieho profilu

Testy v repozitári vytvárajú syntetické merania. Na lokálne porovnanie s vlastnými exportmi nastavte premenné `SQC_SOURCE`, `SQC_LTE_CSV` a `SQC_NR_CSV` na cesty k rovnakému meraniu. Po [príprave kompilátora](blood.md#zostavenie) spustite `blood test --offline --frozen --release --show-output -k "ROMES ordered export comparison"`. Skontrolujte, či výpis uvádza počet riadkov pre obe technológie. Bez všetkých troch nastavených ciest sa súkromné merania nekontrolujú. Test porovná poradie a hodnoty načítaných polí okrem samostatného UTC. Miestny dátum a čas kontroluje vrátane milisekúnd. Merania ani ich exporty nepridávajte do Gitu.
