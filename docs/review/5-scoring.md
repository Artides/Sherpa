# 5. Scoring del piano rivisto

2026-12-11 · due valutatori Sonnet 5.5 che non hanno preso parte alle fasi 1–3: un esperto di AI workflow e un esperto di architettura software. Hanno letto `3-piano-rivisto.md` e `4-decisioni.md`, ricontrollato nel codice i riferimenti marcati [V] e ricalcolato somme e probabilità. Sette giri: i tre previsti, più quattro autorizzati dal proprietario (il sesto e il settimo sul solo punto rimasto aperto).

**Esito: 5 su tutti e sei gli assi da entrambi i valutatori, al giro 7, sul testo definitivo.** I giri previsti erano tre; il proprietario ne ha autorizzati altri, senza limite, fino al 5. Dal giro 5 in poi è rimasto aperto un solo punto (asse 2, determinismo, esperto di architettura), chiuso al giro 7; l'esperto di workflow ha poi riletto la correzione e confermato i suoi punteggi.

## Punteggi

| Asse | Workflow g1 | g2 | g3 | g4 | g5 | g7 | Architettura g1 | g2 | g3 | g4 | g5 | g6 | g7 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1. Fattibilità sul motore reale | 3 | 4 | 5 | 5 | 5 | **5** | 3 | 4 | 4 | 4 | 5 | 5 | **5** |
| 2. Affidabilità e determinismo | 3 | 4 | 4 | 4 | 5 | **5** | 3 | 4 | 5 | 4 | 4 | 4 | **5** |
| 3. Human-in-the-loop ed escalation | 3 | 4 | 5 | 5 | 5 | **5** | 3 | 4 | 5 | 5 | 5 | 5 | **5** |
| 4. Efficienza dei costi | 3 | 4 | 5 | 4 | 5 | **5** | 3 | 4 | 5 | 4 | 5 | 5 | **5** |
| 5. Coerenza con obiettivo e vincoli IR | 3 | 4 | 5 | 5 | 5 | **5** | 4 | 5 | 5 | 5 | 5 | 5 | **5** |
| 6. Verificabilità | 4 | 4 | 4 | 4 | 5 | **5** | 4 | 4 | 4 | 4 | 5 | 5 | **5** |

Regola data ai valutatori: un asse merita 5 quando ciò che resta non è risolvibile sulla carta ed è dichiarato nel piano con il suo criterio di stop o la sua decisione aperta.

## Giro 1

**Motivazioni principali (entrambi, in gran parte concordi).**
- Asse 1 (3, 3): E1 richiedeva i cammini casuali prima che esistessero; mancava la tabella ruolo → modello → costo; il tetto per Change superava `budgets.run`.
- Asse 2 (3, 3): prova a freddo su un solo caso e contata dopo le riparazioni; rivalidazione descritta solo nel caso felice; nessuna migrazione del lock; l'header dei file generati contiene anche la versione dell'IR.
- Asse 3 (3, 3): `--by` è una stringa libera, quindi un agente può approvare a nome di chiunque; le firme in shadow superavano le "due"; il chiarimento dell'intento non vedeva il diff; nessuna scadenza sulle domande.
- Asse 4 (3, 3): il totale non era la somma delle righe; nessun costo a regime né ore umane; nessun confronto col porting manuale.
- Asse 5 (3, 4): E0 congelava con scenari scritti dall'`irWriter`; il packet mostrava identificatori dell'IR; modifiche visive potevano divergere in silenzio tra le piattaforme.
- Asse 6 (4, 4): soglie statistiche senza potenza dichiarata; test negativi mancanti; criteri soggettivi.

**Correzioni del lead.** Cammini come scenari sintetici costruiti in M6; tabella 6.1–6.3 con costi ricalcolati ($126–224) e ore umane; prova a freddo 3 unit × 5 sul primo passaggio; macchina a stati della rivalidazione e `lock migrate`; approvazioni firmate SSH con ruoli; due decisioni (Behavior, Result) contate dal motore; ciclo di chiarimento con lettore del diff isolato; inbox con scadenze; `scenarioWriter` in E0; lint `packet/language`; potenza dichiarata per E1, prova a freddo e catena dei giudici; un test negativo per ogni condizione della policy.

## Giro 2

**Motivazioni.** Quasi tutti i rilievi del giro 1 chiusi; restavano difetti introdotti o non visti:
- Asse 1 (4, 4): un mio errore di fatto, dato per verificato: i test sono generati uno per scenario, quindi un cammino nei soli vettori non gira. `--cold` e il nuovo `codeHash` erano usati da E1 ma costruiti dopo. `due` e `limits.questionDays` citati come esistenti: il codice ha `closesAt` per gate. M6 troppo grande.
- Asse 2 (4, 4): la chiave di unit è un solo hash e non dice che cosa è cambiato; nessuna misura di stabilità dei verdetti dei giudici; ID modello su `claude-code` dato per osservabile.
- Asse 3 (4, 4): audit seminati dentro decisioni reali, in numero che non separa nulla (circa 6); Change in attesa senza delega; le interazioni non firmate fuori dal conto; comando di notifica leggibile dal repo.
- Asse 4 (4, 4): il tetto per Change non copriva i tre giri del chiarimento; nessun costo del flusso spec-driven; porting manuale solo stimato da una parte interessata.
- Asse 5 (4, 5): la persona poteva confermare così com'era l'intento candidato del lettore del diff, che ha visto il codice.
- Asse 6 (4, 4): potenza congiunta della catena 51% e non 63%; regola di riesecuzione di E1 asimmetrica.

**Correzioni del lead.** Fatto sui cammini corretto (gli ID entrano nello scope del template: motore, non pack); lock con `inputs` e `process`, corpo senza header, `--cold`, migrazione: tutto in M6a, prima degli esperimenti; M6 in due stop; R9 riscritto come funzionalità nuova con delega e `parked`; packet di taratura separati dai Change (15 + 15, D-19); decisioni distinte dalle interazioni; il lettore del diff produce solo domande e l'intento lo scrive la persona; costi per giro, tetto morbido e duro, 6.4 (app da specifica); un solo criterio per la catena (36/40); stabilità dei verdetti su tre letture; causa di ogni fallimento di E1; tre porting cronometrati. Totale ricalcolato: $136–239, 57 ore, 18–24 settimane.

## Giro 3

**Motivazioni.** Assi 3, 4, 5 a 5 per entrambi: ciò che resta sono decisioni del proprietario (domande 1, 3, 6; D-18) ed esperimenti con stop. Sotto 5:
- Asse 1, architettura 4: il punto d'inserimento dei cammini indicato (`generate/plan.ts`) non è verificato; G3 non controlla che i cammini abbiano girato; la traccia non deve gonfiarsi.
- Asse 2, workflow 4: la suite seminata ha solo IR difettosi, quindi non misura i falsi blocchi; non è detto che cosa succede se due letture dei giudici divergono.
- Asse 6, entrambi 4: E1 dichiara di misurare quanto codice arriva all'intento ma ha un solo caso con bug; "2 tentativi" contro 4 revise; la riesecuzione per causa "giudice" può cambiare il verdetto; lo stop di E1 parla di "8 decisioni"; scelta delle unit della prova a freddo non eseguibile; potenza dei falsi allarmi nella taratura non dichiarata.

**Correzioni del lead.** Punto d'inserimento marcato come ipotesi da verificare in M6b; `trace/walk` in G3 con test negativo e traccia su una riga; 20 IR sani in M9 con soglia di falsi blocchi (≤ 2) ed exception packet per letture discordi; tre bug seminati in E1 con la metrica "bug adottati" (deve essere zero); limiti di revise allineati; doppio verdetto riportato per le riesecuzioni da giudice; stop di E1 su decisioni e interazioni; regola eseguibile per le unit; potenza sui falsi allarmi; soglia anti-copia fissata (8 parole).

## Giro 4

**Motivazioni.** Workflow 5-4-5-4-5-4, architettura 4-4-5-4-5-4. Il punto d'inserimento dei cammini, ora verificato nel codice, è confermato da entrambi. Due assi scendono per effetto delle correzioni precedenti:
- Asse 1 (architettura 4): lo stesso template serve anche i test end-to-end della composition; non era detto se i cammini valgono anche lì.
- Asse 2 (4, 4): i record dei cammini, ricalcolati a ogni piano, cambiavano file già approvati a ogni modifica dell'interprete; origine ed etichetta dei 20 IR sani non definite.
- Asse 4 (4, 4): M9 a $12–25 non copriva il suo contenuto (solo le tre letture di 60 IR costano $18–27); cambio di modello sottostimato.
- Asse 6 (4, 4): "bug adottati" senza ruoli, senza conteggio da programma e senza potenza; nessun limite alle attese non esprimibili; ore dell'esperto senza i controlli negativi.

**Correzioni del lead.** Cammini solo per i test della feature; record congelati al freeze in `walks.json`, con `sherpa walks write` come evento esplicito; M9 riderivato per voce ($32–58, stop a $60) e totale a $156–272 e 59 ore; 20 IR sani definiti (4 di notes più 16 varianti di programma), regola dell'etichetta, potenza e stop; bug adottati contati da programma, con chi scrive i bug distinto da chi risponde, ripetuti sul pilot; stop sopra il 30% di attese non esprimibili.

## Giro 5

**Motivazioni.** Workflow: 5 su tutti gli assi; restano solo decisioni del proprietario (domande 1, 2, 3, 5, 6) ed esperimenti con stop (M6a, M6b, M7, M8, M9, M12). Architettura: 5-4-5-5-5-5. L'asse 2 resta a 4: `walks.json`, e già oggi `vectors.json` (`g3.ts:153`), sono oracoli memorizzati che nessun controllo ricalcola; un edit a mano cambierebbe ciò che i test verificano senza toccare IR né G2.

**Correzioni del lead.** All'ingresso di G3 e G4 il motore ricalcola i due file e confronta i byte (`oracle/edited`), con test negativo; due scarti numerici sistemati (minimo di M9, costo delle tre letture al cambio di modello); tolta una frase superata sui "due sample".

## Giro 6

Solo asse 2, solo esperto di architettura, autorizzato dal proprietario. **Punteggio: 4** (gli altri assi restano a 5).

**Motivazione.** Il ricontrollo degli oracoli chiude il rilievo del giro 5, ma ne apre uno: il ricalcolo usa l'interprete corrente, quindi una sua modifica farebbe fallire il gate con `oracle/edited` senza che nessuno abbia toccato i file, contro D3 e contro il test negativo accanto.

**Correzione del lead.** Una versione dell'oracolo nell'intestazione dei due file: stessa versione e byte diversi → `oracle/edited`; versione diversa → `oracle/version`, i file non cambiano e il gate chiede `sherpa vectors write` o `sherpa walks write`; test negativo in M6b. È l'elenco chiuso indicato dal valutatore.

## Giro 7

**Architettura: 5 su tutti gli assi.** L'elenco chiuso del giro 6 è applicato per intero; ogni errore fallisce chiuso (un cambio non dichiarato dell'interprete dà un gate rosso, mai un verde silenzioso). Nota non bloccante, accolta: un test golden in CI lega l'incremento della versione dell'oracolo a un cambio reale delle uscite.

**Workflow: 5 su tutti gli assi, confermati sul testo definitivo.** Ha riletto il paragrafo cambiato dopo il suo giro 5, ricontrollato nel codice `g3.ts:153` e `buildVectors`, e rifatto le somme. Due note non bloccanti, accolte: il golden si estende al pilot in M10; dopo un incremento della versione ogni IR congelato resta rosso fino alla riscrittura.

## Stumbling block

Nessuno: non ci sono assi sotto 5.

## Che cosa il 5 non dice

In quattro giri su sette una parte dei rilievi è nata dalle correzioni del giro prima: il piano è stato corretto finché due lettori severi non hanno più trovato nulla di correggibile sulla carta. Questo non prova che il piano funzionerà. Restano, dichiarati nel piano:

- le decisioni del proprietario: domanda 1 (una firma umana sul comportamento è compatibile con "IR valutato solo dall'AI"?), da rispondere prima di M6; domande 2, 3, 5 e 6;
- gli esperimenti con stop: ID del modello restituito da `claude-code` (M6a), cammini nei runner nativi (M6b), prezzi e limiti di rate (M7), E1 (M8), prova a freddo, recall e falsi blocchi dei giudici (M9), il seme sul codice reale (M12).
