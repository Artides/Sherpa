# 2. Le tre analisi indipendenti e la revisione incrociata

2026-12-11 · tre senior architect hanno letto lo stesso materiale senza vedere il lavoro degli altri (fase 1), poi ognuno ha letto i report degli altri due (fase 2). Nessuno ha modificato il repository né lanciato modelli: ciò che è marcato **[V]** viene dalla lettura del codice, con file e riga; **[P]** è proposta; **[S]** è stima. Il lead ha ricontrollato nel codice le affermazioni portanti e il fatto conteso tra gli agenti (sezione 5).

- **A, human-in-the-loop.** Tesi: il piano mette il lavoro umano nel posto sbagliato. Sette o più firme per Change, e la più importante davanti a un elenco di chiavi.
- **B, workflow AI con escalation.** Tesi: la disciplina del motore è giusta (programmi che giudicano modelli, evidenza ricontrollabile), ma il piano costruisce sopra un G2 umano sul diff e sopra giudici AI non indipendenti dall'autore né misurati.
- **C, costi.** Tesi: i dollari di modello sono il 5–10% del costo di un Change [S]; il piano ottimizza la colonna sbagliata. Contano decisioni umane, minuti di build e tre amplificatori nel motore.

## 1. Punti di forza da tenere (concordi)

| Punto | Evidenza |
|---|---|
| Regola dell'evidenza: un finding blocca solo se un programma ritrova la citazione | `gates/findings.ts:44-58` `settle`; 0012, 0037, 0038 [V] |
| L'interprete come oracolo: vettori calcolati dall'IR, test da template che il modello non può indebolire | 0013, 0019; `g2.ts:329-331` [V] |
| Mutation score senza modello dentro G2 layer 1 | `g2.ts:491-497`, `interpreter/mutate.ts` [V] |
| Runner unico: modello pinnato, niente fallback, budget prima della chiamata, log per chiamata | `model/runner.ts:142-207` [V] |
| Loop dell'implementer con uscite esplicite e file nel lock solo dopo i controlli | `generate/implement.ts:195-276`, `:321-341` [V] |
| Approvazioni legate a hash e decision log append-only | `gates/approvals.ts:29-32`; `decisions/rewritten` [V] |
| Domande aperte con owner, scadenza e default | `spec/interview.ts:57-71`, `gates/g1.ts:117` [V] |
| Scenari scritti dall'intento in un contesto senza codice; C2 "nothing is forced" | Studio bilaterale 7; design 3.6, 3.7 |
| L'ipotesi più rischiosa per prima; stop report con "Not verified" | Piano §5; report M4, M5 |
| `ir.revise` a patch invece della riscrittura; ri-adozione come default | Design 3.8, D-D |

## 2. Migliorie, lacune ed errori

Gravità: A alta, M media, B bassa. Fonte: chi l'ha trovata in modo indipendente.

| # | Tipo | Grav. | Fonte | Evidenza | Proposta |
|---|---|---|---|---|---|
| 1 | Errore | A | A, B, C | `0-decisioni.md`: G2 umano "sul diff intero"; `freeze.ts:88-89`, `g2.ts:546-547` [V]. Requisito: IR valutato solo dall'AI | La persona firma comportamento, non l'IR; freeze attestato da policy o exception packet |
| 2 | Lacuna | A | A | `diffOf` restituisce solo chiavi (`g2.ts:455-466`); approvazione reale del sample: `changed: [screens.NoteList, screens.NoteEdit]` [V] | Diff in frasi prima/dopo a grana di transizione, nodo, step, generato da programma |
| 3 | Lacuna | A | A | `printGate` non stampa il packet (`cli/main.ts:68-76`); `approve` esegue e registra insieme (`freeze.ts:40-53`) [V] | `gate.packet` separato da `gate.approve --packet <hash>` |
| 4 | Lacuna | A | A (poi B) | `by` è una stringa non vuota (`approvals.ts:35`); in M5 approvazioni registrate dall'agente costruttore a nome di una persona [V] | Approvazione non falsificabile da un ruolo modello; firma forte più avanti |
| 5 | Lacuna | A | A, B | `writeIr` rimanda al writer solo diagnostiche deterministiche (`spec/writer.ts:96-133`); nessun codice in `src/core/spec/` legge i finding [V]. In M4/M5 i finding sono stati chiusi modificando l'IR da fuori | Giro autore-reviewer dentro il motore: `ir.revise` riceve i finding; patch, `reject` con evidenza, o domanda |
| 6 | Lacuna | A | B | Un draft è un file YAML qualunque; "a draft is changed in place" (`freeze.ts:126`); nessun controllo di provenienza [V] | Registro di provenienza; `ir/hand-edited` a G2 layer 1 |
| 7 | Lacuna | A | B | Lo stesso ruolo scrive logica e scenari (`prompts/ir-writer.md`) [V] | Scenari da un ruolo separato, dall'intento e dal solo vocabolario; accordo calcolato da `runScenarios` |
| 8 | Lacuna | A | B | Requisito non coperto ed elemento non tracciato sono `blocks: false` (`g2.ts:271`, `:300`) [V] | Senza lettore umano diventano trigger di escalation |
| 9 | Lacuna | A | B, C | `evals/cases/`: 3 casi (generate, probe, verifier G2); nessuno per interviewer, IR writer, risk reviewer, escalation, verifier G3. Il baseline elenca tutti i ruoli (`eval/run.ts:250`) e il gate confronta solo gli ID (`api.ts:79-81`) [V] | Un caso seminato per ruolo giudice prima che possa bloccare o attestare; ruoli `unmeasured` |
| 10 | Errore | A | B | Scenario writer e reviser usati da M6, caso G0 accettato in M11 (`5-piano.md`) | Caso G0 nella stessa milestone del ruolo |
| 11 | Lacuna | A | B | La regola 0012 filtra le citazioni inventate, non le omissioni: un reviewer che non trova nulla passa sempre | Recall misurato su difetti seminati che passano il layer deterministico |
| 12 | Errore | A | A, B, C | E1: "≥ 80% con entrambi i target verdi" su 10 modifiche, G2 approvato in copia. I vettori vengono dall'IR patchato (0013): il verde misura IR→codice | Attese tenute da parte, differenziale su cammini casuali, controlli negativi, disegno sequenziale |
| 13 | Errore | M | A, B, C | Con 8 su 10 l'intervallo al 95% è circa 44–97% | Regola sequenziale dichiarata prima |
| 14 | Lacuna | A | A | Nessun dialogo di chiarimento dell'intento: solo un riassunto one-shot con filtro sugli identificatori (design 3.5), che ferma i nomi e non il contenuto | Domande con opzioni e default; filtro come igiene, non come garanzia |
| 15 | Lacuna | A | A, B | C1 rifiuta come `scenario/not-discriminating` una modifica che non cambia comportamento; layout e forma visiva non sono nell'IR (0003) | Esito *behavior-neutral* del Change |
| 16 | Miglioria | A | A, C | Flusso 2: conferma Verify, intent, scenari, G2, scelta person/ri-adozione, record `U-`, G3 × target | Due decisioni: Behavior e Result |
| 17 | Errore | A | C | Stime M6–M11 $34–57. `promptCaching: false` sul provider in uso (`claude-code.ts:58`) [V]; il writer reale ha speso ~50k token di output per ~12–15k di YAML (0044) | Revise $0.35–0.75 a tentativo [S]; totale $80–140 [S] per il piano attuale |
| 18 | Lacuna | A | C | Unica colonna "costo modelli"; nessuna voce per tempo umano e build | Tre numeri per stop report e per Change |
| 19 | Lacuna | A | C (corretta da B) | `implementerKey` (prompt, guide, regole) e versione del pack sono nella chiave di ogni unit di modello (`plan.ts:189`, `:221-230`); l'header contiene chiave e versione (`plan.ts:192`) [V]. 0044: una frase ha reso stale ogni unit | Rivalidare i byte invece di rigenerare; prima togliere chiave e versione dall'header |
| 20 | Lacuna | A | C | Il writer riscrive tutti i file a ogni tentativo (`writer.ts:96-103`): $1.07 e 6 minuti l'uno, $5.36 senza un freeze (0044) [V] | Scrittura per file; patch dal secondo tentativo |
| 21 | Lacuna | M | C | Lo speso si ricostruisce per `runId`, che è per comando (`runner.ts:90`, `api.ts:85`); il writer non passa `ir` [V] | `--run CH-n` come tetto del Change; `budgets.change` |
| 22 | Lacuna | M | B, C | Il contratto della unit a mano include i vettori degli scenari di copertura (design 3.2): ogni scenario nuovo apre un'escalation | Rinnovo automatico se il codice passa i vettori nuovi |
| 23 | Lacuna | M | A | A freddo anche sul target editato (design 3.10); il minimal-diff esiste (`implement.ts:129-133`) [V] | Il codice dell'esperto resta come seme; il freddo è una prova fuori dal tree |
| 24 | Miglioria | M | B | Il probe è due letture dello stesso modello con lo stesso prompt (`g2.ts:354-368`) e confronta solo screen e state (`:330`) [V] | Seconda lettura su una vista diversa; previsioni estese a nodi e chiamate ai port |
| 25 | Lacuna | M | B | `mutantsOf` non muta `visibleWhen`, `enabledWhen`, altri step (`mutate.ts:34-68`) [V] | Estendere prima di togliere la persona |
| 26 | Lacuna | M | B | Nessun `temperature` o `seed` inviato; `effort`, `maxTokens`, provider fuori dalla chiave; run log fuori da git [V] | Determinismo non fondato sul sampling; provenienza nel lock; fingerprint G0 |
| 27 | Lacuna | M | B | "Fresh clone needs no model" (0020) mai testato in CI; un solo test a freddo, una esecuzione (`eval/run.ts:132`) [V] | Job di replay; K rigenerazioni a freddo |
| 28 | Lacuna | M | B | Le view sono compilate e lette, non eseguite (0029) | Cammini casuali dall'interprete; test di view da template |
| 29 | Lacuna | M | A | L'intervista non propone opzioni né default (`interview.ts:9-17`) [V] | `options`, `default`, read-back ogni N turni |
| 30 | Lacuna | M | A | Nessuna coda di ciò che aspetta una persona (`api.ts:219-277`) [V] | `inbox.list` |
| 31 | Lacuna | M | C | La risk review rilegge tutto a ogni hash (0038): $0.3–0.5 a lettura [S], 3 letture per Change high-risk | Rilettura sul diff per chiudere un finding; caso G0 prima |
| 32 | Lacuna | M | C | Il loop di riparazione non guarda dove sta l'errore: 5 tentativi su 2 modelli per un errore fuori dalle unit scrivibili (M5) | Triage deterministico prima del loop |
| 33 | Errore | M | C, A | `5-piano.md` M10 elenca la modalità observe e un cambio di pack; `0-decisioni.md` la rinvia | Allineare; un cambio di pack rigenera tutto |
| 34 | Lacuna | M | C | Go/no-go solo dopo M8, cioè dopo il pilot | Go/no-go subito dopo E1 sul sample |
| 35 | Miglioria | M | A | Mutanti equivalenti marcati da una persona: è una persona che valuta l'IR | L'AI propone, il programma cerca un controesempio |
| 36 | Lacuna | M | A | Conventions: non è detto chi le scrive e chi le approva | Ogni voce nasce da una risposta della persona |
| 37 | Lacuna | M | A | Nessuna milestone misura il tempo umano | Minuti, domande e firme in ogni stop report |
| 38 | Lacuna | B | C | Timeout 600 s (`claude-code.ts:124-127`) contro ~6 minuti del writer sul sample piccolo [V] | Timeout per ruolo |
| 39 | Lacuna | B | C | Limiti di rate della subscription sui modelli forti non stimati | Contare le letture per milestone |

## 3. Posizioni sulle cinque tensioni

| Tensione | A | B | C |
|---|---|---|---|
| **1. IR valutato solo dall'AI** | La persona firma un behavior packet; l'approvazione degli scenari vale come G2 sui minor a basso rischio se ogni elemento cambiato è raggiunto da uno scenario approvato | Auto-freeze attestato da policy con sei condizioni e trigger verso la persona; shadow mode di 20 freeze | La persona approva scenari e assunzioni; auto-freeze per classe dopo ≥ 30 Change con override < 5% e suite di difetti seminati |
| **2. Determinismo** | Tre livelli: byte da git, osservazioni identiche su N ≥ 5 a freddo, stabilità della revisione | Tre livelli: replay, comportamento (n ≥ 3 e cammini), processo pinnato | Tre significati: riproducibilità, stabilità (oggi assente), comportamento; K=5 |
| **3. E1** | Giusto ma misura la cosa sbagliata; attese tenute da parte, cammini, read-back cieco, due condizioni di intento, sequenziale | Idem; E0 prima; controlli negativi; n ≥ 30 | Idem; passo zero da $2–3; sequenziale 10+10; stop economici |
| **4. Codice a mano** | Debito dichiarato con motivo e owner; prima adozione warm | Eccezione con motivo, scadenza, tetto, rinnovo automatico | Costo ricorrente; "codice umano come seme"; rivalidazione automatica |
| **5. Strato di piattaforma** | Slot dichiarati e provati neutri | Micro-port L4 dichiarato nell'IR con postcondizioni | Hook come port leggero; nessun quinto meccanismo |

Convergenza indipendente su tutte e cinque: nessuno dei tre difende il G2 umano sul diff, il determinismo come byte identici, E1 com'è scritto, la unit a mano come stato stabile o le partial class libere.

## 4. Revisione incrociata: conflitti

| Tema | Posizioni | Cosa serve per decidere | Scelta del lead |
|---|---|---|---|
| Quanto costruire prima di E1 | B: tre sotto-milestone (autore, G0 esteso, 20 freeze in shadow). A: tutta la superficie di revisione. C: solo un passo zero; il resto è sprecato con un no-go | Giorni di lavoro delle due sequenze | M6 intermedia: autore nel motore, provenienza, packet leggibile, E0. G0 esteso e suite di difetti dopo il go/no-go (M8). Shadow durante E1 e pilot, non prima |
| Freeze senza atto umano | B: auto-freeze quando tutto è verde. A: una firma sul comportamento resta per ogni Change che cambia comportamento | Decisione del proprietario (D-1, D-2) | La firma Behavior resta; la policy sostituisce l'audit, non la firma sugli scenari. Zero firme solo a vettori identici |
| "Scenari approvati = G2" | A, C: basta che ogni elemento cambiato sia raggiunto da uno scenario. B: servono i mutanti uccisi e scenari di un ruolo diverso | Suite di difetti seminati | Condizione di B (P2, P3) |
| Shadow mode | B, C: misurare l'accordo policy/persona. A: misura vuota finché il packet mostra chiavi | — | Prima il packet leggibile (M6); nel conteggio entrano i difetti seminati visti dalla persona |
| Numero di giudici | B: oracolo, read-back, probe diversificato, arbitro. C: uno alla volta, con recall marginale misurato | Suite di difetti seminati | Scenari-oracolo e probe su due viste subito (costo basso); read-back e arbitro solo se M8 o M9 li giustificano |
| Arbitro AI prima della persona | B: sì. A: no per le scelte di prodotto; `needs-intent` al primo round | Quota di finding decidibili dalle fonti (M9) | No per ora (D-9) |
| n di E1 | B: ≥ 30, poi ritirato. A, C: sequenziale 10+10 | — | Sequenziale; controlli negativi a parte (B) |
| Chiave e G0 più larghi | B: `effort`, provider nella chiave; G0 bloccante su tutto. C: moltiplica rigenerazioni e approvazioni nulle | — | B ritira: fingerprint e provenienza, non chiave; G0 a blocchi per gruppo |
| Rivalidare, non rigenerare | C: `codeHash` resta invariato. B: falso oggi, l'header contiene chiave e versione | Codice | Ha ragione B (sezione 5); prima si cambia l'header |
| Warm, seme, unit con scadenza | A: adozione warm. C: seme. B: riciclaggio di provenienza senza `origin: person`, cammini e report bloccante; scadenza a tempo. A: no a scadenze a calendario | Divergenze sui cammini in E1 | Seme con le tre condizioni di B; nessuna scadenza a calendario |
| Strato di piattaforma | A: slot neutri (poi ammette: prova vacua nelle view senza test di view). B, C: hook con contratto. C: senza risk review di default | Classificazione di E1 | Un hook, due classi; neutri nelle view solo dopo i test di view |
| Intento | B: solo scritto dalla persona. C: riassunto economico. A: l'agente fa domande | E1 in due condizioni | Scritto dalla persona più domande dell'agente; niente riassunto del diff |
| Rilettura della risk review sul diff | C: sì. B: solo per chiudere un finding, contraddice 0038 come lettura finale | Caso G0 a due file | Come B (D-16) |

**Ritirato o corretto dagli agenti.** A: la prova di neutralità degli slot nelle view; la tempesta di escalation (risolta dal rinnovo automatico); "approvazione scenari = G2" senza cancello di misura. B: `effort` e provider nella chiave; n ≥ 30 fisso; G0 bloccante su tutto il fingerprint; stima dell'arbitro ($0.15 contro $0.3–0.5). C: passo zero troppo sottile (servono i finding in `ir.revise`); mancava il percorso behavior-neutral; "seme" non è `generate --reuse`, che scarta i file a mano (`api.ts:306-321`) [V].

**Costo di accettare tutto** (stima di C): +$60–110 in modelli e 6–9 settimane prima del go/no-go; con i tagli +$10–20 e circa una settimana. Il piano rivisto sta in mezzo: 1–2 settimane prima di E1.

## 5. Verifiche del lead

| Affermazione | Esito |
|---|---|
| Nessun freeze senza approvazione (`freeze.ts:88-89`, `g2.ts:546-547`) | Confermato |
| `by` stringa non vuota; approvazione registrata nello stesso comando che esegue il gate (`approvals.ts:35`, `freeze.ts:40-53`) | Confermato |
| `printGate` non stampa il packet (`cli/main.ts:68-76`) | Confermato |
| Feedback al writer solo dalle diagnostiche (`writer.ts:96-133`) | Confermato |
| `implementerKey` senza effort, maxTokens, provider (`plan.ts:221-230`) | Confermato |
| L'header contiene chiave e versione del pack (`plan.ts:192`); `codeHashOf` usa l'hash del contenuto nel lock (`g3.ts:55-59`) | Confermato: un cambio di chiave cambia i byte e quindi `codeHash`. C5 funziona solo dopo aver tolto chiave e versione dall'header |
| `promptCaching: false` (`claude-code.ts:58`) | Confermato |
| Tre casi G0 (`evals/cases/`) | Confermato |
| Nessun `temperature` o `seed` in `src/core/model/` | Confermato |

Non verificato da nessuno: che l'interprete possa scriptare le risposte dei port per sequenze arbitrarie (cammini casuali); la regola che rende high-risk ogni port (viene da 0038); il rischio "cache vuota annulla l'approvazione" (inferenza di A; per B vale solo per chi riesegue G2). I costi dei passi nuovi sono stime: non c'erano run log sulla macchina.
