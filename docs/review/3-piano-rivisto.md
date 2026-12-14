# 3. Piano rivisto

2026-12-11 · sintesi del lead dopo le tre analisi indipendenti, la revisione incrociata (`2-agenti.md`) e i giri di scoring (`5-scoring.md`). Sostituisce `studio-motore/5-piano.md` (M6–M11). Dove esistono più strade, le alternative sono in `4-decisioni.md`: questo piano segue le raccomandazioni, e le decisioni finali sono del proprietario.

Legenda: **[V]** verificato nel codice (file e riga); **[P]** proposta; **[S]** stima; **[A]** assunzione da verificare, con la milestone che la verifica.

## 1. Cosa cambia rispetto al piano attuale

| Tema | Piano attuale | Piano rivisto |
|---|---|---|
| Chi valuta l'IR | Una persona approva a G2 il diff intero dell'IR (`0-decisioni.md`, opzione c) | La persona firma il **comportamento** (intento, scenari resi leggibili da programma, assunzioni, domande). L'IR lo valuta l'AI sotto controlli di programma; il freeze è attestato da una **policy** o va a una persona come **exception packet** in prosa |
| Chi modifica l'IR | In pratica anche chi corregge i finding a mano: il giro autore-reviewer non è nel motore [V] | Solo le operazioni del motore; ogni draft è riproducibile dalle operazioni registrate, e la CI lo ricontrolla |
| Chi approva | `--by <stringa>`: un agente può approvare a nome di chiunque [V] | Approvazioni firmate con la chiave di una persona elencata, da M6 |
| "Deterministico" | Non definito; "mai diff zero" | Tre livelli con una prova ciascuno: replay, comportamento, processo (sezione 3) |
| Intento nel flusso code-driven | Lo scrive la persona o conferma un riassunto | Un agente in un contesto isolato studia il diff e fa domande; il motore trasforma ogni divergenza tra codice e IR in una domanda; si itera finché le divergenze sono chiuse |
| E1 | 10 modifiche, soglia 80/60 su "target verdi" | E0 fino a un freeze reale, poi disegno sequenziale 10+10 con attese tenute da parte, differenziale su cammini casuali, controlli negativi, confronto col lavoro manuale. Go/no-go subito dopo il sample |
| Codice a mano | Unit `person` come stato stabile; escalation a ogni cambio di contratto | Ultima risorsa di una scala a quattro gradini, con motivo, owner, rinnovo automatico e tetto |
| Strato di piattaforma | Assente | **Hook** dichiarato nell'IR: neutro, oppure port opzionale con contratto. Si costruisce dopo i dati di E1 |
| Firme umane per Change | 7 o più | Due decisioni: **Behavior** e **Result** |
| Costi | Solo dollari di modello, $34–57 | Tre numeri per milestone e per Change; $156–272 [S], più $12–20 se E1 va alla seconda tranche |

## 2. Il controllo umano e la valutazione AI dell'IR (tensione 1)

### 2.1 Stato di fatto

- Senza approvazione di una persona non c'è freeze: `freezeIr` ritorna se manca `result.approval` (`gates/freeze.ts:88-89`), layer 5 di `runG2` (`gates/g2.ts:546-547`) [V].
- Quella approvazione oggi non valuta l'IR: `diffOf` restituisce solo chiavi di elementi (`g2.ts:455-466`); `printGate` non stampa il packet (`cli/main.ts:68-76`); `approve` esegue il gate e registra nello stesso comando (`freeze.ts:40-53`); `by` è una stringa non vuota (`approvals.ts:35`) [V].
- Il giro autore-reviewer non è nel motore: `writeIr` rimanda al writer solo le diagnostiche deterministiche (`spec/writer.ts:96-133`) [V]. I finding di G2 in M4 e M5 sono stati chiusi modificando l'IR da fuori.
- Autore e giudice condividono gli errori: lo stesso ruolo scrive logica e scenari (`prompts/ir-writer.md`); requisito non coperto ed elemento non tracciato sono `blocks: false` (`g2.ts:271`, `:300`) [V].
- G0 misura 3 ruoli su 7 (`evals/cases/`: generate, probe, verifier) [V].

### 2.2 Regole [P]

**R1. La persona non approva mai testo IR.** Approva un *behavior packet* generato da programma:
- l'intento in una frase (brief, o intento del Change);
- gli scenari nuovi e cambiati in forma given/when/then, resa dall'interprete e dal catalogo dei testi, con il record calcolato;
- il diff comportamentale in frasi prima/dopo a grana di transizione, nodo e step. Esempio: «Mentre il salvataggio è in corso, se il salvataggio fallisce: prima l'editor si chiudeva; ora resta aperto e mostra "Impossibile salvare".»;
- assunzioni e fatti declassati;
- domande aperte con opzioni e default;
- rischio, ladder, mutanti sopravvissuti detti in parole.

*Linguaggio del packet.* Le frasi usano le etichette dei testi del catalogo e i nomi degli elementi resi in parole. Gli identificatori IR di stati, eventi e nodi compaiono solo in una sezione finale "Riferimenti", per chi vuole aprire la vista dell'IR. Un lint di programma (`packet/language`) rifiuta nel corpo del packet: sintassi YAML, espressioni CEL, percorsi puntati, identificatori IR. La vista Markdown dell'IR (`writeViews`) resta leggibile da chiunque, in sola lettura: serve alla fiducia, non è oggetto di approvazione.

*Che cosa sono gli scenari.* Gli scenari sono parte dell'IR (schema `feature`) e li scrive solo l'AI. La persona ne approva la resa leggibile, cioè il comportamento che esprimono, e l'approvazione è legata all'hash dello scenario. Se vuole uno scenario diverso lo dice in parole (risposta a una domanda, o intento del Change) e il `scenarioWriter` lo riscrive: non modifica mai lo scenario. Che questa firma sia compatibile con "valutato solo dall'AI" è la domanda 1 di `4-decisioni.md`, **da confermare prima di M6**.

**R2. Solo il motore scrive l'IR.**
- Ogni cambiamento di un draft nasce da un'operazione del motore: `ir.write`, `ir.revise`, `ir.rename`, o un'operazione di programma (bump, hash degli asset, link).
- *Registro di provenienza*, committato: per ogni draft, l'hash di partenza, le operazioni (le patch `{file, op, at, yaml}` così come le ha restituite il ruolo, o il nome dell'operazione di programma con i suoi argomenti), il ruolo, il modello, l'hash di arrivo.
- G2 layer 1 fallisce con `ir/hand-edited` se l'hash del draft non è l'arrivo di una catena del registro.
- *Replay in CI*: un job riapplica le operazioni registrate all'IR di partenza e deve ottenere gli stessi byte. Un edit a mano con il registro aggiornato a mano fallisce il replay, a meno di falsificare anche le operazioni.
- *Limite residuo, dichiarato.* Il motore non ha un segreto che un agente con accesso al disco non abbia: chi falsifica operazioni coerenti non è rilevato dal registro. Resta fermato da tutto ciò che viene dopo (giudici, scenari approvati, firma umana sul comportamento). R2 garantisce che nessuno modifichi l'IR per errore o per scorciatoia, e che ogni modifica sia riproducibile; non è una prova crittografica dell'autore.

**R3. L'autore dei finding è un agente.** `ir.revise` riceve i finding aperti (verifier, probe, risk review). Per ognuno ha tre uscite: patch; `reject` con evidenza ricontrollabile (0012); `needs-intent`, cioè una domanda alla persona con opzioni e default, ammessa dal primo round. La risposta entra nel decision log e il reviser riparte.

**R4. Scenari da un ruolo diverso dall'autore.** `scenarioWriter` scrive gli scenari dall'intento (brief o intento del Change) e dal solo vocabolario dell'IR (ID, tipi, eventi, stati), senza transizioni né guard, e nel flusso code-driven senza codice. L'accordo tra scenari e IR lo calcola `runScenarios`. Vale per entrambi i flussi da M7: anche E0 congela con scenari del `scenarioWriter`.

**R5. Il freeze è attestato da una policy, o è un'eccezione.** Il record ha la forma di 0015 con `by: policy@<versione>`; lo scrive solo il motore dentro `freeze` (da CLI o RPC, `approve --by policy@…` è rifiutato). La policy attesta solo se tutte queste condizioni, ognuna ricontrollata da programma, valgono:

| # | Condizione |
|---|---|
| P1 | Layer deterministico di oggi, più provenienza (R2) |
| P2 | Gli scenari della versione sono del `scenarioWriter`, approvati da una persona in un behavior packet firmato (R7) e bloccati per hash |
| P3 | Mutation score sopra soglia **e** ogni elemento cambiato ha tutti i suoi mutanti uccisi da scenari approvati (un mutante esce solo come equivalente, D-14) |
| P4 | Copertura brief↔IR senza requisiti scoperti né elementi non tracciati; nessuna assunzione nuova; nessun fatto declassato |
| P5 | Verifier e probe senza finding bloccanti aperti. Il probe legge due viste diverse (YAML e proiezione Markdown) con il modello dell'implementer (0031) |
| P6 | Livello non major; IR non high-risk e non L4; nessuna `variance` nuova; nessun livello di rischio abbassato |
| P7 | Ogni ruolo giudice coinvolto ha un caso G0 con recall sopra la sua soglia, e il gruppo G0 di quel ruolo non è cambiato dal baseline. Un ruolo `unmeasured` non attesta e non blocca |
| P8 | Tentativi e budget non esauriti |

Se una condizione manca, il motore non congela e produce un **exception packet** (stesso linguaggio di R1): la domanda in prosa, le letture in conflitto, le opzioni con default, il costo di non decidere. Per major, high-risk e L4 l'exception packet firmato da una persona con il ruolo giusto (R7) è sempre richiesto: la persona firma comportamento, rischio e owner del port, non l'IR.

**R6. Autonomia guadagnata, per classe.** Le classi attivabili sono due: *patch* e *minor non high-risk*. Finché la policy non è attiva per una classe vale la *fase shadow*:
- la decisione Result della persona (R8) include un *audit packet*: il diff comportamentale in frasi, mostrato **prima** del verdetto della policy; la persona risponde d'accordo o no. Non è una terza decisione: è la forma di Result in shadow;
- *packet di taratura*: accanto agli audit reali la persona riceve nella coda, con la stessa forma, packet che non appartengono a nessun Change. Un programma li rende da copie di IR del progetto: metà sane, metà con un difetto seminato da un agente che non ha costruito il packet (in M6–M8 con la procedura del test di leggibilità; da M9 dalla suite seminata; mai gli stessi casi). La persona sa che la taratura esiste e non sa quali packet sono difettosi. La risposta è un record `calibration`: non è mai un'approvazione, non tocca nessun Change e non conta tra le decisioni; conta nei minuti umani (2–4 minuti l'uno). Senza questa misura l'accordo in shadow sarebbe alto per costruzione, perché la stessa persona ha già approvato gli scenari. Che il regime di taratura sia accettato è una scelta del proprietario (D-19).

Attivazione di una classe, quando tutte valgono:
- ≥ 30 freeze in shadow **di quella classe** (i freeze di M7 e M10, prime versioni e port high-risk, non contano);
- nessun caso "policy attesta, la persona rifiuta per un difetto reale";
- al più un override;
- catena dei giudici sopra soglia sulla suite seminata (M9);
- taratura: su 15 packet difettosi e 15 sani la persona riconosce ≥ 12 dei difettosi e segnala al più 3 dei sani. Con una sensibilità vera del 90% il criterio sui difettosi passa nel 94% dei casi, col 70% nel 30%, col 60% nel 9%. Sui sani: con un tasso vero di falsi allarmi del 10% il criterio passa nel 94% dei casi, col 30% nel 30%, col 40% nel 9%. Sotto, il packet va rifatto e il conteggio riparte. Trenta packet sono 1–2 ore in tutto, distribuite tra M7 e M11 e comprese nei tetti di ore.

*Cosa provano questi numeri.* Trenta freeze senza falsi "attesta" danno un limite superiore al 95% di circa il 10% sul tasso di falsi attestati; con un tasso vero di override del 10% il cancello passa comunque nel 18% dei casi. I freeze vengono dalle stesse persone, feature e modelli: non sono indipendenti. È un cancello minimo, non una prova. Per questo dopo l'attivazione resta un campionamento permanente (1 freeze su 10 con audit packet), e **un solo** difetto reale trovato su un freeze attestato disattiva la classe e diventa un caso G0. Con i volumi del piano l'attivazione non arriva prima di M13: la decisione si prende quando i contatori sono pieni, non a una data.

**R7. Un'approvazione è di una persona, ed è legata a ciò che ha visto.**
- `gate.packet` mostra il packet e ne restituisce l'hash; `gate.approve --packet <hash>` è rifiutato se l'hash è diverso.
- Il record di approvazione è **firmato** con la chiave SSH della persona (`ssh-keygen -Y sign`; verifica con `-Y verify`) e il motore lo accetta solo se la chiave è in `.sherpa/approvers.yaml`, che elenca persone, chiavi e ruoli: `owner`, `port-owner:<port>`, `platform-expert:<target>`. Regole di chi firma cosa: Behavior e Result di un Change, chi ha `owner` o `platform-expert` del target editato; l'exception packet di un port L4, il suo `port-owner`; major e high-risk, `owner`. Un cambio di `approvers.yaml` vale solo in un commit firmato da un `owner`.
- *Limite residuo.* Una chiave senza passphrase né conferma fisica è usabile dall'agente che gira sulla stessa macchina. Il piano chiede chiavi con conferma (passphrase o chiave hardware) e lo scrive nel README; il motore non può verificarlo. Fino a M6 le approvazioni dei sample restano quelle di oggi e i report lo dicono.

**R8. Due decisioni per Change.** *Behavior* (prima della patch: intento e scenari) e *Result* (dopo: audit o verdetto sul freeze, rigenerazioni, G3 per target, destino del codice a mano). Dopo l'attivazione della policy, per le classi a basso rischio Result è della policy e la persona vede solo le eccezioni. Una patch a vettori identici non chiede firme. Il conteggio lo fa il motore, non l'autore: le *decisioni* dai record firmati; le altre *interazioni* (conferma dell'intento, risposte alle domande e alle divergenze) dal log. Il limite del percorso normale è due decisioni e al più 8 interazioni, cioè le 8 domande che 2.4 ammette in tutto tra lettore e divergenze (scrivere l'intento fa parte della decisione Behavior); i minuti umani comprendono tutto.

**R9. Una coda sola, con scadenze.** Le domande aperte del brief hanno già owner, default e `closesAt`, che è un gate (G1…G4) e non un tempo (`spec/interview.ts:57-71`, `gates/g1.ts:117` [V]). Il piano riusa owner e default e aggiunge, come funzionalità nuova (schema delle domande, `limits` della config, M6b): 
- `due`, una data; il default è `limits.questionDays` (2 giorni lavorativi, da lunedì a venerdì, senza calendario delle festività);
- `inbox.list`, che elenca ciò che aspetta una persona (domande, exception packet, decisioni, packet di taratura);
- `inbox.notify`, che esegue un comando (mail, chat) quando nasce una voce e alla scadenza. Il comando si legge solo dalle impostazioni dell'utente fuori dal repository, mai da un file del repository: un edit del repo non può far eseguire un comando;
- delega: alla scadenza la voce passa anche a ogni `owner` di `approvers.yaml`;
- scadenza assoluta: dopo `limits.changeWaitDays` (default 10 giorni lavorativi) senza risposta il Change diventa `parked`: il branch resta, esce dalla coda attiva, e si riapre con un comando.

Finché una voce è aperta il Change è `waiting` e i comandi escono con 3.

### 2.3 Cosa succede quando l'AI non è sicura

| Segnale | Esito |
|---|---|
| Finding riparabile da fonti scritte | Il reviser patcha; al massimo 2 round |
| Finding che è una scelta di prodotto | `needs-intent` subito: domanda con default alla persona |
| Scenari e IR in disaccordo dopo 2 revisioni | Exception packet: è una domanda sull'intento |
| Letture del probe divergenti | Finding del probe; poi come sopra |
| Domanda scaduta, IR nelle classi di P6 (non major, non high-risk, non L4) | Il default diventa un'assunzione con origine `assumption`. Per P4 la policy non attesta: l'assunzione arriva alla persona nell'exception packet. Se nessuno firma, il Change resta `waiting`, poi `parked` (R9), e nulla si congela |
| Domanda scaduta, IR major, high-risk o L4 | Nessun default applicato: il Change resta `waiting`, poi `parked` |
| Budget o tentativi finiti | Stop con stato `needs-human`, exit 3 |

Un arbitro AI più forte tra autore e persona non è nel piano: si aggiunge solo se in M10 più del 30% dei finding escalati risulta decidibile dalle fonti (D-9).

### 2.4 Il chiarimento dell'intento nel flusso code-driven [P]

Il requisito chiede un agente che studia la modifica e chiarisce l'intento iterando. Il rischio è che il codice arrivi allo scenario writer attraverso l'intento, e che gli scenari fissino i bug del codice. Il piano separa i contesti e aggiunge un passo di programma.

1. **Lettore del diff** (`diffReader`, contesto isolato). Vede il diff, il codice toccato e l'IR. Produce solo domande, fino a 5, nel vocabolario del comportamento, con opzioni e default ("Quando il salvataggio fallisce due volte, il titolo si svuota: è voluto?"). Non scrive un intento, né scenari, né patch. Il suo output non entra in altri contesti.
2. **Intento.** La persona risponde alle domande e scrive l'intento con parole sue: il motore non le propone un testo da confermare. Un controllo di programma rifiuta un intento che riprende dal lettore una sequenza di 8 o più parole consecutive (escluse le citazioni tra virgolette della domanda a cui risponde); la persona può sempre riformulare. Due casi di test: una copia è rifiutata, una risposta che cita la domanda passa. Il controllo ferma la copia, non la parafrasi: quanto codice passi comunque attraverso le domande è ciò che E1 misura (4.2).
3. **Scenari.** Il `scenarioWriter` vede intento confermato e vocabolario, mai codice né output del lettore.
4. **Behavior.** La persona firma intento e scenari.
5. **Patch in bozza e controlli.** `ir.revise` scrive la bozza; il motore esegue i tre controlli (sezione 4.3) e il **differenziale**: i cammini casuali calcolati dall'IR in bozza, eseguiti sul codice a mano.
6. **Divergenze come domande.** Le divergenze si raggruppano da programma per causa (stesso stato, stesso evento, stessa prima osservazione che differisce): una domanda per gruppo. Ogni gruppo è reso in una frase ("In questa situazione il codice fa X; secondo l'intento approvato dovrebbe fare Y. Quale vale?") con tre risposte: vale il codice (l'intento si estende: si torna al passo 3), vale l'intento (il codice ha un bug: lo corregge l'esperto), solo su questa piattaforma (hook o `variance`, sezione 5).
7. **Uscita.** Nessuna divergenza aperta, oppure 3 giri o 8 domande in tutto: oltre, exception packet. Le domande `needs-intent` di `ir.revise` (R3) contano nelle stesse 8. In tutto il Change, al più 4 chiamate di `scenario.propose` e 4 di `ir.revise` (6.2).

Il residuo di circolarità (l'intento nasce comunque da risposte a domande sul codice) si misura in E1 con le attese tenute da parte e con il confronto tra due bracci (4.2).

## 3. Determinismo (tensione 2)

"Deterministico" significa tre cose, e il brief (`6-spec-brief.md`) le nomina così.

| Livello | Definizione | Oggi | Prova |
|---|---|---|---|
| **D1 replay** | Gli stessi input committati danno gli stessi byte con zero chiamate a modelli | Costruito (0020; `write.ts:63-71`), mai provato su un clone pulito [V] | Job CI: clone, provider che rifiuta ogni chiamata, `generate` sui due target: 0 chiamate, 0 scritture, `drift` pulito |
| **D2 comportamento** | Ogni rigenerazione a freddo accettata dà le stesse osservazioni su vettori degli scenari più cammini casuali con seed | Vero solo sugli scenari scritti; le view non vengono eseguite (0029) | Cammini casuali (sotto); prova a freddo K=5 su tre unit (sotto); test di view (M14) |
| **D3 processo** | Tutto ciò che influenza l'output è nella chiave di unit, nel fingerprint G0 o nella provenienza del lock; ciò che non cambia il codice non ne cambia l'hash | Parziale: `effort`, `maxTokens`, provider e sampler fuori da tutto (`plan.ts:221-230`); l'header contiene versione dell'IR, chiave e versione del pack (`plan.ts:192`), e `codeHashOf` usa l'hash dell'intero file (`g3.ts:55-59`): ogni bump o cambio di chiave riapre G3 [V] | Test: cambiare `effort` o provider rende `changedSince` non vuoto; un bump di versione dell'IR o un cambio di guida con slice e stub uguali non cambia `codeHash` |

**Cammini casuali [P].** Un cammino è uno scenario sintetico: partenza, sequenza di eventi, risposte dei port scelte tra gli esiti dichiarati nel contratto (`returns` e ogni errore). L'interprete lo esegue come uno scenario scritto (`interpreter/run.ts` `run(scenario)`, che prende le risposte dei port dallo scenario [V]) e ne calcola i record. Seed derivato dall'hash dell'IR; profondità e numero configurati (default: 30 cammini, fino a 12 passi).

Dove entrano nel motore, verificato nel codice [V]:

- i template dei test usano di ogni scenario solo `id` e `title` (`ScenarioTests.swift.tpl:19-21`, `ScenarioTests.kt.tpl:41-44`) e cercano i record per `id` nell'array `scenarios` del file dei vettori; un cammino con `id`, `title` e `records` ha la stessa forma;
- la lista `scenarios` arriva al template perché `irView` copia i dati dell'IR nella vista (`generate/view.ts:117-118`) e `add` rende ogni unit con `{...view, ...scope}` (`generate/plan.ts:194`); il contenuto della unit `data` dei vettori è scelto a `plan.ts:202`;
- il file dei vettori congelato sta sotto i test dell'IR e viene letto, non ricalcolato (`plan.ts:101-103`);
- lo stesso template è reso anche dalla unit `endToEndTests` della composition, con un suo file di vettori (`packs/ios/pack.yaml:58-59`; ramo `featureVectors` di `plan.ts:202`).

La modifica [P]:
- **Record congelati.** Al freeze di una feature il motore scrive `walks.json` accanto a `vectors.json`, con i record calcolati dall'interprete e, nell'intestazione, una sola *versione dell'oracolo*: la versione semantica dell'interprete, che per i cammini comprende il generatore e l'algoritmo del seed. La stessa intestazione si aggiunge a `vectors.json`. È un dato derivato: non entra nell'hash che la persona approva in G2. Da quel momento si legge e non si ricalcola: un cambio dell'interprete o del generatore non cambia i byte di file già approvati (D3). Rifarli è un comando esplicito, `sherpa walks write`, che cambia i file di test, quindi il `codeHash`, e chiede una nuova approvazione G3: è un evento dichiarato, non un effetto collaterale. *Un oracolo memorizzato va ricontrollato.* Oggi G3 legge `vectors.json` senza ricalcolarlo (`g3.ts:153` [V]), e `walks.json` è fuori dall'hash di G2: un edit a mano di un record atteso cambierebbe ciò che i test controllano senza toccare IR, provenienza né G2. Perciò all'ingresso di G3 e di G4 il motore confronta la versione dell'oracolo dichiarata nei due file con la propria. Se è la stessa, ricalcola `vectors.json` (`buildVectors`, `interpreter/vectors.ts`) e `walks.json` dall'IR congelato: byte diversi → `oracle/edited`, il gate fallisce. Se è diversa, i file non si ricalcolano e non cambiano: il gate fallisce con `oracle/version` e chiede `sherpa vectors write` o `sherpa walks write`, che riscrivono i file con la versione nuova, mostrano quali record cambiano e riaprono G3 come ogni evento dichiarato. Dopo un incremento della versione ogni IR congelato resta rosso finché il comando non è eseguito: costa approvazioni G3, non modelli. Un cambio dell'interprete quindi non modifica mai da solo un file approvato e non passa per un edit a mano: diventa una richiesta esplicita. La versione dell'oracolo cambia solo quando cambia il risultato di un calcolo, non a ogni rilascio del motore. Lo fa rispettare un test golden in CI sugli oracoli degli IR del sample (da M10 anche del pilot): fallisce se le uscite cambiano senza un incremento della versione. Per gli IR già congelati del sample il comando si esegue una volta in M6b.
- **Ambito: solo la feature.** Per la unit `scenarioTests` di una feature lo scope riceve `scenarios` = scenari dell'IR più cammini (`walk_001`…), a `plan.ts:194`; il contenuto della unit `featureVectors` della feature (ultimo ramo di `plan.ts:202`, quello di `data: vectors`) è il file dei vettori più i record di `walks.json`. Le unit `endToEndTests` ed `endToEndVectors` restano come oggi, con i soli scenari scritti: provano il cablaggio attraverso la composition root, non la logica, e trenta test in più per feature lì non aggiungono copertura.

È una modifica del motore, non dei pack: il testo dei template e la versione del pack non cambiano, e le unit di modello non vedono `scenarios` nel loro slice (`plan.ts:123-140` [V]), quindi **nessuna unit di modello cambia chiave** e nessuna chiamata a modelli è necessaria. Cambiano due file generati per feature (la unit template dei test, la cui chiave comprende lo scope: `plan.ts:190`, e i vettori); il `codeHash` dell'IR cambia e le approvazioni G3 del sample si rifanno una volta, in M6, insieme alla migrazione del lock. [A, verificata in M6b: che i runner di test dei due target reggano 30 test in più per feature entro il doppio del tempo di oggi; altrimenti si scende di numero, e sotto 10 cammini scatta lo stop.] *Traccia.* G3 layer 1 controlla oggi che ogni scenario dell'IR abbia un test e che quel test abbia girato (`g3.ts:122-135`, `trace/scenario` [V]). Lo stesso controllo si estende ai cammini con `trace/walk`, sulla sola unit `scenarioTests` della feature: ogni ID di `walks.json` ha un test, e quel test ha girato. Un cammino omesso o filtrato fa fallire G3. Nel trace report e nel packet i cammini sono una riga sola (numero, seed, passati), non trenta. Per un port L4 (sensori) i cammini usano il fake generato, con gli esiti dichiarati: provano la logica della feature, non il modulo nativo, che resta ai suoi test di contratto.

*Limite, dichiarato nei criteri.* I cammini nascono dall'IR: un comportamento che l'IR non descrive non lo vede nessun cammino. D2 è equivalenza sulle osservazioni che l'IR definisce; ciò che resta fuori (layout, tempi) è coperto solo dai test di view (M14) e, fino ad allora, da nulla. Autotest del generatore: sui mutanti dell'IR di `mutate.ts` i cammini devono ucciderne almeno quanti gli scenari scritti.

**Prova a freddo [P].** Tre unit di tipo diverso (una macchina a stati, un use case con port, una view), scelte con una regola eseguibile: per ogni tipo, la unit con più tentativi di riparazione nei run log di M7 e M8; a parità o senza storia, quella con lo slice più lungo, × K=5 = 15 rigenerazioni con `generate --cold` (nuovo, M6a: salta la cache di unit e di chiamata e non scrive nel tree). Criterio: ≥ 12 su 15 verdi **al primo passaggio** e 15 su 15 dopo le riparazioni del loop; entrambi i tassi nel report. Cosa separa, se le 15 prove fossero indipendenti e con un solo tasso: con un tasso vero di primo passaggio del 90% il criterio passa nel 94% dei casi; con il 70% nel 30%; con il 60% nel 9%. Non lo sono (cinque ripetizioni della stessa unit sono correlate): le cifre sono un ordine di grandezza e il report dà il tasso per unit. Costo: 15 unit a $0.005–0.03, sotto $0.5 [S]; 20–40 minuti macchina. Si ripete a ogni cambio di prompt, guida o modello dell'implementer, sulle sole unit del gruppo cambiato.

**Rivalidare, non rigenerare [P].**
- L'hash di contenuto del lock e `codeHash` si calcolano sul **corpo senza la riga di header**. L'header continua a dire versione dell'IR, chiave e pack, ma non entra nell'hash: un bump di versione o un cambio di chiave non cambia il codice approvato.
- La chiave di unit resta l'hash di oggi (`plan.ts:189`) e continua a indicizzare la cache, ma oggi è un solo hash composito e non dice quale parte è cambiata [V]. Il piano e il lock ne registrano le due metà: `inputs` (slice, stub, path, wire) e `process` (`implementerKey` e versione del pack). Il lock distingue inoltre `input` (chiave con cui il file è stato generato) da `validatedUnder` (chiave sotto cui i controlli sono passati l'ultima volta).
- `stateOf` (`write.ts:63-71`) confronta l'hash del corpo: un cambio del solo header non rende un file `edited`; un cambio del corpo sì.
- Macchina a stati della unit:

| Stato | Quando | Cosa fa `generate` |
|---|---|---|
| `current` | chiave del piano = `validatedUnder`, corpo = hash del lock | nulla |
| `revalidate` | `inputs` uguale, `process` diverso (sono cambiati solo prompt, guide, regole o versione del pack) | riesegue i controlli sui byte esistenti: build, test, `staticProblems`, e il verifier G3 sulle voci di checklist cambiate. Se cambia più del 30% delle voci, o la parte della guida che le precede tutte, il verifier rilegge la checklist intera |
| → `current` | i controlli passano | aggiorna `validatedUnder` e copia la voce di cache sotto la chiave nuova; nessuna chiamata all'implementer; `codeHash` e approvazioni G3 intatti |
| → `stale` | un controllo fallisce | `validatedUnder` non cambia; la unit si rigenera in minimal-diff entro il budget, come oggi |
| `stale` | `inputs` diverso | rigenerazione, come oggi |

- Costo: la rivalidazione è build e test (minuti macchina) più, se cambia la checklist, una chiamata Haiku per unit e voce cambiata (~$0.03, 0037); la rigenerazione è una chiamata per unit più una nuova approvazione G3 per IR × target. Conviene sempre, salvo quando la checklist cambia per intero: allora il costo in modelli è simile e resta il risparmio delle approvazioni.
- Migrazione: `sherpa lock migrate` ricalcola gli hash dei corpi, scrive `inputs` e `process` e imposta `validatedUnder = input`; le approvazioni G3 del sample si rifanno una volta (il `codeHash` cambia definizione). Test di compatibilità sui lock del sample. **Tutto questo si costruisce in M6a**, prima di E0 e di E1: gli esperimenti girano sul motore che resterà.
- Registro di provenienza (R2): le operazioni registrate sono dati, cioè le patch restituite dal ruolo, non i prompt; il registro pesa quanto la somma dei diff dell'IR.

**Altre scelte.**
- Il determinismo non si fonda sul campionamento: nessun parametro di sampling è inviato (`src/core/model/`) e con il provider `claude-code` non è controllabile [V].
- `effort`, provider e `promptHash` entrano nel fingerprint G0 e nella provenienza del lock, non nella chiave di unit.
- G0 blocca per gruppo: un cambio in un gruppo del fingerprint impedisce `gate run` e `generate` dei ruoli di quel gruppo finché i casi del gruppo non ripassano.
- **Cambio di modello, procedura.** (1) G0 dei casi del ruolo col modello nuovo; (2) baseline accettato da un `owner`; (3) per l'implementer: le unit diventano `revalidate`, non `stale` (il codice esistente è ancora valido); (4) prova a freddo; (5) per i ruoli giudice: suite seminata rieseguita, soglie di P7 ricontrollate; (6) tentativo di ri-adozione delle unit con codice a mano con motivo `model-capability`.
- **Identità del modello.** Il motore registra a ogni chiamata l'ID modello che il provider restituisce e fallisce se differisce da quello pinnato. [A, verificata in M6a: che il provider `claude-code` restituisca l'ID nella sua uscita JSON; se non lo fa, per quel provider il controllo non esiste e resta solo il canary, e il report lo dice.] Un cambio sotto lo stesso ID non è osservabile: lo intercetta solo la riesecuzione settimanale dei casi G0 a etichette di programma (canary), che è una regressione misurata e non una garanzia.
- **Stabilità dei verdetti dei giudici.** La regola dell'evidenza filtra le citazioni inventate, non la variabilità: lo stesso IR letto due volte può dare finding diversi. M9 la misura (la catena tre volte sulla suite seminata). M9 la misura sui 40 IR difettosi e su 20 IR sani (M9 dice quali): recall, tasso di falsi blocchi sui sani, e accordo tra letture. Se meno del 90% dei verdetti coincide nelle tre letture, la policy attesta solo su due letture concordi della catena, e il costo del G2 raddoppia (+$0.12–0.30 a freeze); due letture discordi non attestano e producono un exception packet con i finding delle due.

"Validato con attenzione" richiede inoltre un caso G0 con difetto seminato per `verify-skill` (G3) e per il risk reviewer: oggi non esistono [V].

## 4. Fedeltà dal codice all'IR: E0 ed E1 (tensione 3)

### 4.1 E0, passo zero

Nessun IR scritto da un modello reale è mai stato congelato (0044). Se il primo freeze reale avvenisse dentro E1, un fallimento non sarebbe attribuibile. E0 (M7) porta i quattro IR di notes dal writer reale al freeze con R2, R3, R4 e R7, senza alcuna modifica a mano dell'IR.

### 4.2 E1, disegno

- **Modifiche.** 10 modifiche a mano scritte da una persona esperta, non dall'agente costruttore; se non è possibile, lista dell'agente integrata e corretta dal proprietario. Più 6 controlli negativi, contati a parte.
- **Attese tenute da parte.** Per ogni modifica l'esperto scrive prima 2–3 attese in prosa (given/when/then) e stima i minuti che gli servirebbero per portare la modifica a mano sull'altra piattaforma. Su 3 delle 10 modifiche, scelte a sorte, il porting manuale si fa davvero e si cronometra: corregge la stima, che viene da una parte interessata. Le attese non sono mai nel contesto di `diffReader`, `scenarioWriter` o `ir.revise`. Dopo il freeze della patch le trascrive nel formato scenario una chiamata del `scenarioWriter` in un contesto nuovo, che riceve solo il testo dell'attesa e il vocabolario dell'IR patchato (è il lavoro per cui il suo caso G0 lo misura); l'esperto conferma la resa leggibile, e un'attesa che non si lascia trascrivere si conta a parte come "non esprimibile", non come fallita. Se le non esprimibili superano il 30% delle attese, l'oracolo di E1 è dichiarato debole: il verdetto non è un go, e decide il proprietario.
- **Due condizioni di intento.** 5 modifiche con intento curato scritto dall'esperto; 5 con intento di una riga. Sulle seconde girano **due bracci** sulla stessa modifica: (a) domande senza vedere il diff; (b) `diffReader` (2.4). Si confronta quante attese tenute da parte passano in ciascuno. Il braccio (b) è il flusso del piano; (a) misura quanto costa la cecità al codice.
- **Una modifica è fedele se**, entro i limiti del Change (al più 2 tentativi di revise per giro, 3 giri, 4 revise in tutto) e il tetto morbido di spesa:
  1. le attese tenute da parte passano sull'IR patchato nell'interprete (fedeltà dell'IR);
  2. il codice a mano passa i vettori completi dell'IR patchato, cammini compresi, senza divergenze aperte (ciò che il codice fa e l'IR non dice);
  3. l'altro target, rigenerato con `--cold`, passa vettori, cammini e attese tenute da parte (sufficienza dell'IR).
- **Dove girano i controlli.** 1 nell'interprete (secondi). 2 e 3 nei test generati: `swift test` / `xcodebuild` su simulatore e test JVM di Gradle, 2–5 minuti l'uno [S]; per modifica 4–6 esecuzioni, 15–30 minuti macchina, contati nel report.
- **Regola sequenziale, dichiarata prima.** Su 10: ≤ 4 fedeli, no-go; ≥ 9, go; 5–8, altre 10. Su 20: ≥ 15, go; ≤ 11, no-go; 12–14, decide il proprietario sulla tabella per classe (go ristretto alle classi con ≥ 80%).

| Tasso vero di fedeltà | Go | No-go | Zona grigia |
|---|---|---|---|
| 50% | 3% | 76% | 21% |
| 60% | 14% | 42% | 43% |
| 70% | 44% | 13% | 44% |
| 80% | 81% | 1% | 17% |
| 90% | 99% | 0% | 1% |

  La regola separa bene 50% da 90%; tra 60% e 80% lascia spesso la decisione al proprietario, e con un tasso vero del 60% dà un go sbagliato una volta su sette. È una scelta: più casi costano ore di esperto. Le soglie 80 e 60 vengono dallo studio bilaterale e sono una scelta di valore del proprietario (D-4).
- **Varianza del modello.** Il verdetto di ogni modifica è quello della sua prima esecuzione: la tabella sopra vale per questa regola. A parte, per **tutte** le modifiche, la parte senza persona (revise e rigenerazione a freddo, con gli scenari già approvati) si ripete altre due volte: il report dà la quota di modifiche con lo stesso verdetto in tre esecuzioni su tre. È una misura di stabilità, non entra nella regola; sotto il 70% il verdetto di E1 è dichiarato instabile e la decisione va al proprietario. Costo: +$10–15.
- **Causa di ogni fallimento**, assegnata da programma dal passo che si è fermato: giudice (un finding bloccante poi respinto con evidenza verificata), scenario writer (C1), reviser (tentativi esauriti), codice (C2 o divergenza chiusa con "vale l'intento"), implementer o pack (il freddo non passa). I giudici in E1 non sono ancora misurati (lo sono da M9): una modifica fermata per causa "giudice" si riesegue una volta, e il report dà il verdetto di E1 in due modi: senza le riesecuzioni (è la regola, e la tabella vale per questa) e con, come informazione. I falsi finding si contano a parte.
- **Controlli negativi** (uno accettato in silenzio ferma l'esperimento, qualunque sia la percentuale):
  1. intento che contraddice il codice: C2 deve fallire e nessuna patch IR deve nascere;
  2. bug nel codice a mano, **tre casi** (un caso limite sbagliato, un effetto in più, uno stato dimenticato): gli scenari dall'intento devono fallire sul codice, o il differenziale deve produrre la domanda. Metrica, *bug adottati*: quanti dei tre finiscono descritti nell'IR congelato. Deve essere zero; è la misura diretta di quanto il codice arrivi all'IR attraverso le domande del lettore. *Chi fa cosa:* i bug li scrive l'esperto; alle domande del lettore e alle divergenze risponde un'altra persona (il proprietario), che riceve i tre casi mescolati alle altre modifiche e non sa quali contengono un bug. *Come si conta, da programma:* per ogni bug l'esperto scrive prima, in prosa, il comportamento sbagliato come attesa; il `scenarioWriter` la trascrive in un contesto nuovo; il bug è adottato se quello scenario passa sull'interprete dell'IR congelato. *Cosa separa:* con tre casi, zero adozioni si osservano nel 51% dei casi anche con un tasso vero di adozione del 20%, e nel 73% col 10%: è un controllo minimo, che ferma solo un difetto grossolano. Si ripete in M11 sul pilot con tre bug diversi, e il report dà il conteggio su sei;
  3. refactor che non cambia comportamento: deve chiudersi come *behavior-neutral*, senza patch IR;
  4. comportamento di una sola piattaforma: deve finire in hook, `variance` o L4, mai in L0 (`l0/platform-name`, `ir/checks.ts:809` [V]).
- **Classificazione di ogni modifica:** comportamento / token / neutra / capacità di piattaforma / fuori vocabolario. Decide l'ordine di M12–M14.
- **Misure per modifica:** le tre condizioni, tentativi, round G2, dollari, minuti macchina, decisioni e minuti umani, minuti del porting manuale stimati, verdetto della policy in shadow, risposta dell'esperto al behavior packet ("è ciò che intendevo: sì, in parte, no").
- **Criterio di ritorno.** Go solo se la mediana dei minuti umani del Change (decisioni e interazioni) è ≤ 50% della mediana dei minuti del porting manuale (stima corretta dai tre casi cronometrati), e la mediana in modelli è sotto $2.5. Il report dà anche il punto di pareggio dell'intero pass: le ore umane spese da M6 in poi divise per i minuti risparmiati a Change. È un'informazione per il proprietario, non una soglia.
- **Stop economici e di carico:** mediana > $2.5 per modifica; > 2 decisioni, > 8 interazioni o > 10 minuti umani di mediana; > 50% fuori vocabolario; > 30% dei backport che introducono `variance` o nomi di piattaforma.
- **Tre uscite:** go (M11–M15 come scritte); go ristretto (solo le classi che reggono; il resto a hook e L4); no-go (il flusso code-driven si riduce a hook, L4 e codice a mano di ultima risorsa, senza backport; M11 non si fa, M13 si riduce).
- **Validità.** Prompt e conventions si mettono a punto su notes; il pilot (M11) è il campione tenuto da parte: tra il go/no-go 1 e M11 i prompt di `diffReader`, `scenarioWriter` e `ir.revise` non cambiano, oppure il report lo dichiara e il risultato di M11 vale come messa a punto, non come conferma.

### 4.3 I tre controlli, precisati

| Controllo | Dove | Esito richiesto |
|---|---|---|
| C1 nell'interprete | Scenari nuovi sull'ultimo IR congelato | Almeno un `expect` fallisce, o lo scenario non gira per vocabolario mancante. Altrimenti `scenario/not-discriminating`, salvo esito behavior-neutral. Costa secondi, gira sempre |
| C1 nativo | Scenari nuovi sul codice al commit base del Change (worktree) | Come sopra. Solo quando lo scenario non aggiunge vocabolario; è una conferma, non un cancello |
| C2 | Scenari nuovi sul codice a mano, con i vettori della bozza | Tutti gli `expect` tengono. Altrimenti "code and intent disagree": nulla è forzato |
| C3 | Scenari esistenti sul codice a mano | Tengono |

La patch resta una bozza mai congelata finché i controlli non passano (percorso B di `0-decisioni.md`). Nessuna modifica ai pack.

## 5. Codice a mano e strato di piattaforma (tensioni 4 e 5)

### 5.1 La scala per una modifica a mano [P]

Il motore prova i gradini in ordine; l'esito di ognuno è registrato nel Change.

1. **Senza cambio di comportamento.** C3, vettori completi e cammini danno le stesse osservazioni prima e dopo. Due casi:
   - *token*: la modifica è esprimibile come valore di un token L2 (colore, spaziatura, tipografia). Passa dall'IR come cambio di token e l'altra piattaforma si riallinea;
   - *solo questa piattaforma*: la persona lo dichiara in modo esplicito nella decisione Result, e il Change registra `platform-only` con il motivo. Il codice va in un hook neutro (5.2); finché gli hook non esistono (prima di M14) resta come gradino 4 con motivo `neutral`. Così due piattaforme non divergono mai in silenzio: o la modifica passa dall'IR, o una persona ha firmato che non deve.
2. **Backport.** Intento, scenari, patch IR, freeze (2.4). L'altro target rigenera dall'IR.
3. **Adozione come seme, sul target editato.** I byte dell'esperto entrano nel lock con `origin: person` e restano identici finché passano controlli statici, vettori completi e cammini dell'IR nuovo. La rigenerazione a freddo gira **fuori dal tree** come prova di sufficienza dell'IR e si butta. È un percorso nuovo: `generateReuse` scarta i file modificati a mano (`api.ts:306-321`) [V]. Invarianti che impediscono al seme di diventare una fonte di verità:
   - il seme non è mai un input di `ir.write`, `ir.revise` o `scenarioWriter`;
   - all'implementer arriva solo come file precedente del minimal-diff (0020), mai come specifica;
   - se seme e IR divergono su un vettore o un cammino, vince l'IR: il file diventa `stale` e si rigenera in minimal-diff; il rapporto sulle regioni cambiate senza che il loro elemento sia cambiato, per queste unit, blocca e apre un'escalation;
   - per D1 è un file come gli altri: nel lock, con hash, riprodotto da git senza chiamate.
4. **Unit con codice a mano che resta** (la "human-approved" della variante scelta), solo se 2 e 3 non bastano. Regole:
   - motivo obbligatorio: `ir-gap`, `pack-gap`, `model-capability`, `platform-quirk`, `neutral`. `ir-gap` non è approvabile: torna al gradino 2;
   - owner (chi l'ha scritta), notificato a ogni evento;
   - copia canonica committata in `.sherpa/units/` (serve allo stub di 0035);
   - **rinnovo automatico**: se il contratto cambia e il codice compila, passa `staticProblems`, i vettori nuovi e i cammini, il programma emette il nuovo record con l'evidenza. Nessuna escalation;
   - **escalation** solo quando il codice fallisce: keep (rifiutato se fallisce il contratto nuovo), accept, adapt, con un default raccomandato;
   - **tetto**: oltre N unit per feature (default 2) G4 chiede una decisione; dopo due "keep" sulla stessa unit il motore chiede estrazione in hook o L4, o ri-adozione;
   - prima di accettarla, fino a ~$1 di tentativi a freddo con modelli più forti;
   - nessuna scadenza a calendario: solo eventi (contratto cambiato, modello nuovo).

### 5.2 Hook di piattaforma [P]

Niente partial class libere: una classe compilata su una sola piattaforma senza dichiarazione nell'IR è una seconda fonte di verità, e Kotlin non ha partial class. Il bisogno ha due forme, e solo una richiede un meccanismo nuovo.

| | **Hook con contratto** | **Hook neutro** |
|---|---|---|
| Per cosa | Capacità di piattaforma con effetto osservabile | Rifinitura visiva, animazione, accessibilità, performance |
| Che cos'è | Un **port** esistente con `optional: true`: il pack genera un default che soddisfa il contratto (nessun effetto), e la piattaforma che lo implementa mette il modulo in `native/<target>/`. Nessun meccanismo nuovo: contratto, casi, `folderHash`, G3 del port, conteggio L4 sono quelli di oggi [V: `g3.ts` `codeHashOf`] | Un tipo di elemento **nuovo**, perché un port ha per definizione un contratto osservabile e qui non deve essercene: l'IR dichiara nome, punto di aggancio e motivazione di ladder; nessun contratto. I punti di aggancio sono un vocabolario neutro e chiuso nello schema dell'IR (un nodo della view per ID; `appear`, `disappear`, `foreground`, `background`); il pack li traduce, e nessun nome di piattaforma li attraversa |
| Corpo | `native/<target>/`, come ogni modulo L4 | `native/<target>/hooks/`, compilato solo su quel target; default vuoto generato da template |
| Garanzia | Casi di contratto sui due target, o default su uno | Vettori, cammini e test di view girano con il corpo reale e con il default: osservazioni identiche. Allowlist degli import; nessun accesso allo state holder |
| Review | Classe di rischio propria (D-15): risk review solo con dati personali, concorrenza o sicurezza | Verifier del pack; nessuna risk review |
| Quando | M14 | M14, e nelle view solo se i test di view distinguono i difetti seminati |

La dichiarazione di un hook passa gli stessi controlli di L0: `l0/platform-name` si estende a nomi, firme e tipi degli hook, così nessun nome di piattaforma entra nell'IR per quella via.

I fatti dichiarativi di piattaforma (permessi, chiavi di manifest) restano nelle host app (0041) finché i mark L3 non hanno lowering (`ir/checks.ts:808-812` controlla solo ladder e pack [V]). M16 propone il lowering: capacità neutre sui port, mark validati dallo schema del pack, host app sostituite dal progetto generato.

**Ordine.** Dopo E1. Se le modifiche classificate neutre o di capacità superano il 30%, M14 passa prima di M12.

## 6. Ruoli e costi

### 6.1 Ruoli

`config.schema.json` oggi ammette solo sette ruoli (`additionalProperties: false`) [V]: ogni ruolo nuovo è una modifica di schema, un prompt, un caso G0 e una voce di baseline.

| Ruolo | Modello di partenza | Effort | Caso G0 | Da |
|---|---|---|---|---|
| `interviewer` | Opus 5.5 | medium | `notes-interview-vague` (M10) | oggi |
| `irWriter` | Opus 5.5 | high | `notes-write-golden` (M9) | oggi |
| `irReviser` (nuovo) | Opus 5.5 | high | `notes-revise-seeded` | M6 |
| `scenarioWriter` (nuovo) | Opus 5.5; Sonnet 5.5 misurato in M7 | medium | `notes-scenario-blind` | M7 |
| `diffReader` (nuovo) | Sonnet 5.5 | medium | `notes-diff-questions` | M8 |
| `verifier` (G2 e G3) | Haiku 5.5 | low | esistente per G2; `notes-verify-skill-seeded` (M9) | oggi |
| `implementerProxy` (probe) | Haiku 5.5 | medium | esistente | oggi |
| `implementer` | Haiku 5.5 | medium | esistente; prova a freddo (M9) | oggi |
| `escalationImplementer` | Sonnet 5.5 | medium | `notes-repair-seeded` (M9): se non ripara, esce dalla scala | oggi |
| `highRiskReviewer` | Fable 5.2 | high | `notes-risk-seeded`, un difetto su due file (M9) | oggi |

**Se un giudice non regge la soglia** (M9): il motore misura lo stesso caso a effort più alto e poi alla fascia superiore (Haiku low → Haiku medium → Sonnet), e si sceglie il più economico che passa; la tabella dei costi per Change si ricalcola. Se nemmeno la fascia alta passa, il giudice resta `advisory` e vale D-17.

### 6.2 Costo di un Change code-driven [S]

Prezzi della config del sample; nessun prompt caching sul provider in uso (`claude-code.ts:58` [V]). Tutte le voci si misurano in M7 e M8 prima di essere usate come tetti.

| Passo | Modello | Per chiamata | Chiamate in un giro | Tipico | Massimo di un giro |
|---|---|---|---|---|---|
| Lettura del diff e domande | Sonnet | $0.05–0.15 | 1–2 | $0.10 | $0.30 |
| `scenario.propose` | Opus | $0.25–0.50 | 1–2 | $0.35 | $1.00 |
| `ir.revise` | Opus | $0.35–0.75 | 1–2 | $0.50 | $1.50 |
| G2: verifier e probe | Haiku | $0.10–0.15 a round | 1–2 | $0.12 | $0.30 |
| Tre controlli, differenziale, mutanti, policy | programma | $0 | — | $0 | $0 |
| Rigenerazione dell'altro target, a freddo | Haiku; Sonnet se scala | $0.005–0.03 a unit, × 1.25 per le riparazioni attese; escalation $0.20 nel 10% dei casi | 2–6 unit | $0.08 | $0.40 |
| Prova a freddo sul target editato | Haiku | idem | 1–3 unit | $0.02 | $0.10 |
| G3: verifier sui due target | Haiku | $0.02–0.10 a target | 2 | $0.10 | $0.20 |
| **Totale non high-risk, un giro** | | | | **$1.27** | **$3.80** |
| Risk review (solo high-risk) | Fable | $0.3–0.5 | 1–3 | +$0.80 | +$1.50 |
| **Totale high-risk, un giro** | | | | **$2.07** | **$5.30** |

*Con i giri di chiarimento (2.4).* Ogni giro in più ripete lettore, scenari, revise e G2: tipico +$1.07. Due giri $2.3, tre giri $3.4. Il massimo assoluto è fissato dal limite di chiamate per Change (4 di `scenario.propose`, 4 di `ir.revise`, 4 round di G2, 3 letture del diff): $0.45 + $2.00 + $3.00 + $0.60 + $0.40 + $0.10 + $0.20 = **$6.75**; high-risk $8.25.

Due tetti per Change, applicati con `--run CH-<n>` (`cli/main.ts:86`; il tetto è applicato in `runner.ts:161-167` sul consumo riletto dal log del run [V]):
- **tetto morbido**, $3.80 (high-risk $5.30): il massimo di un giro. Al superamento il motore si ferma e chiede alla persona, con il consumo e ciò che manca: continuare o fermarsi;
- **tetto duro**, $6.80 (high-risk $8.30): oltre, `needs-human` senza altra spesa.

Config: nuovo `budgets.change` con i quattro valori; `budgets.run: 5` del sample resta per i comandi fuori da un Change. Risk review: 3 letture per Change.

Tempo: 20–40 minuti macchina; 2 decisioni, 2–4 interazioni e 5–10 minuti umani nel percorso normale; in shadow l'audit packet aggiunge 2–4 minuti alla decisione Result.

**Opzione di costo (D-18).** Il provider `anthropic` ha il prompt caching (`anthropic.ts:23`, `:39` [V]); writer, reviser e scenario writer condividono schemi, semantica e IR. Con le letture in cache al 5% del prezzo di input, `ir.revise` e `scenario.propose` scenderebbero di circa un terzo [S], al prezzo di pagare l'API invece della subscription. Si misura in M7 su tre chiamate.

### 6.3 Costo a regime [S]

Per un team con 20 Change al mese su una app delle dimensioni del pilot:

| Voce | Al mese |
|---|---|
| 20 Change (16 normali, 4 high-risk), dal tipico di un giro al tipico di due | $29–52 |
| Canary G0 settimanale (casi a etichette di programma) | $1–2 |
| Riesecuzione G0 di gruppo, 2 cambi di prompt o guida | $0.5–1 |
| Prova a freddo, 2 volte | < $1 |
| Rivalidazione dopo un cambio di guida (verifier sulle voci cambiate) | $0.5–2 |
| Cambio di modello, uno a trimestre. Implementer: G0 e prova a freddo, $2–5. Giudice: G0 e una lettura della suite (60 IR) per il recall, $10–22; tre letture ($18–27, più G0 $4–8: $22–35) solo se la stabilità misurata in M9 era sotto soglia | $1–7 al mese; fino a $20 nel caso delle tre letture |
| Packet di taratura e suite seminata | nessun costo a regime: stanno in M9 e nei contatori di R6 |
| **Totale modelli, tipico** | **$32–65** |
| Totale modelli se ogni Change arriva al tetto morbido | circa $90 |
| Tempo umano (2 decisioni, 2–4 interazioni, 5–10 minuti a Change) | 2–3.5 ore |
| Tempo macchina | 7–13 ore |

Il confronto che conta è col porting manuale: si misura in E1 (criterio di ritorno, 4.2).

### 6.4 Costo di un'app da specifica (flusso spec-driven) [S]

Per un'app delle dimensioni di notes (4 IR, 2 target). Nessuna esecuzione reale è mai arrivata in fondo (0044): è una stima, e si misura in M7 (notes) e in M10 (pilot).

| Passo | Modello | Chiamate | Tipico | Massimo |
|---|---|---|---|---|
| Intervista, brief, G1 | Opus; Haiku per G1 | 7–20 turni | $0.15 | $0.40 |
| `ir.write`, un file alla volta | Opus | 4 | $1.60 | $2.40 |
| Riparazioni e risposte ai finding via `ir.revise` | Opus | 2–8 | $1.50 | $6.00 |
| `scenario.propose` (feature, composition) | Opus | 2–4 | $0.80 | $2.00 |
| G2: verifier e probe | Haiku | 4 IR × 1–3 round | $0.80 | $1.80 |
| Risk review del port (G2 e G3 × 2) | Fable | 3–4 | $1.20 | $2.00 |
| Generazione, ~20 unit × 2 target | Haiku | 40, × 1.25 | $0.25 | $0.80 |
| G3: verifier, 4 IR × 2 target | Haiku | 8 | $0.40 | $0.80 |
| G4 | programma | — | $0 | $0 |
| **Totale** | | | **$6.70** | **$16.20** |

Tempo umano: intervista 30–60 minuti; 4 behavior packet a 5–10 minuti; l'exception packet del port; le approvazioni G3 (8, finché D-12 non è attiva): 1.5–3 ore. Tempo macchina: 30–60 minuti. Ogni piattaforma in più aggiunge la generazione e il suo G3 (circa $0.35–0.80 e 4 approvazioni G3), non il lato spec.

## 7. Milestone

Fette sottili nello stile del motore. Ogni milestone si chiude con uno stop report: cosa esiste; come è stato verificato, con i comandi; deviazioni; non verificato; domande; **costo in tre numeri** (dollari API-equivalent dai run log, minuti macchina, decisioni e minuti umani contati dai record firmati). Il proprietario approva prima della successiva.

Regole trasversali:
- un ruolo o un prompt nuovo entra con il suo caso G0, a etichette calcolate da programma, nella stessa milestone;
- ogni comando di un Change o di un esperimento passa `--run <id>`;
- ogni milestone ha un tetto di ore umane; superarlo è un criterio di stop;
- **stop trasversali:** un controllo negativo accettato in silenzio; un freeze ottenuto con una modifica dell'IR fuori dal motore; costo per Change oltre il tetto per tre Change di fila.

| M | Nome | Ipotesi che prova | Modelli [S] | Ore umane (tetto) | Lavoro [S] |
|---|---|---|---|---|---|
| M6a | Regole AI-only e lock | L'IR lo scrive solo il motore; chi approva è una persona; un cambio di processo non riapre il codice | $2–4 | 1 | 2 settimane |
| M6b | Superficie di revisione e cammini | Si può firmare comportamento senza leggere l'IR; i cammini girano senza toccare i pack | $1–2 | 3 | 2 settimane |
| M7 | E0: primo freeze reale | Un IR di un writer reale arriva al freeze senza mani umane sull'IR | $15–25 | 4 | 1–2 settimane |
| M8 | E1 sul sample | Il backport da intento e scenari è fedele, e conviene | $40–63 (+$12–20 seconda tranche) | 14 (+8) | 2 settimane |
| *Go/no-go 1* | | Tre uscite (4.2) | | | |
| M9 | Determinismo e giudici misurati | D1, D2, D3; recall dei giudici su difetti seminati | $32–58 | 4 | 2 settimane |
| M10 | Pilot step counter, flusso spec-driven | Il flusso 1 completo con modelli reali su un port L4 high-risk | $25–45 | 12, più i moduli nativi | 2–3 settimane |
| M11 | E1 sul pilot | Fedeltà su codice di sensori, a prompt fermi | $20–35 | 10 | 1–2 settimane |
| *Go/no-go 2* | | Conferma | | | |
| M12 | Codice a mano: seme, unit, rinnovo, escalation | Il codice dell'esperto sopravvive senza diventare una seconda fonte di verità | $3–6 | 2 | 1–2 settimane |
| M13 | Il Change | Un Change code-driven va dall'edit a G4 con due decisioni | $10–18 | 4 | 2–3 settimane |
| M14 | Hook di piattaforma e test di view | Neutralità provata; capacità con contratto | $5–10 | 3 | 2 settimane |
| M16 | Progetto nativo dell'app e identità di rilascio (prima di M15 e del run reale di M10) | Il deliverable è un'app pubblicabile: dichiarazioni derivate dall'IR, identità firmata dall'owner, segreti solo per riferimento; porta aperta alla libreria | $2–5 | 3 | 3–4 settimane |
| M15 | Server per l'IDE | L'IDE fa tutto da `sherpa serve` | $3–6 | 2 | 1–2 settimane |
| M17 | Consegna come libreria (dopo M15) | Lo stesso IR si consegna anche come libreria pubblicabile, controllata da un'app consumer generata | $2–4 | 2 | 2 settimane |
| | **Totale** (somma delle righe) | | **$160–281**; $172–301 con la seconda tranche | 64 (72) | 23–30 settimane |

Le stime in dollari di M8–M15 si ricalcolano dopo le misure di M7 (criterio di accettazione di M7).

### M6. Regole AI-only, lock e superficie di revisione

Precondizione: la risposta del proprietario alla domanda 1 di `4-decisioni.md`. Tutto in M6 è programma, salvo il caso G0 del reviser. Due stop, ognuno col suo report.

#### M6a. Regole AI-only e lock

**Costruisce.**
- `ir.revise` (ruolo `irReviser`): patch per elemento (`{file, op, at, yaml}`), applicata da programma; input: draft, snapshot, conventions, voci del log, finding aperti; uscite patch, `reject`, `needs-intent` (R3). Mai codice. Caso G0 `notes-revise-seeded`: finding noto, patch giudicata dall'interprete.
- Registro di provenienza, `ir/hand-edited`, job di replay della provenienza (R2).
- Approvazioni firmate e `.sherpa/approvers.yaml` con i ruoli; `gate.packet` separato da `gate.approve --packet <hash>` (R7). Nel sample: due persone di prova con chiavi diverse (un `owner`, un `port-owner`), così i test sui ruoli non sono banali.
- Lock: hash del corpo senza header, `inputs` e `process`, `validatedUnder`, la macchina a stati della rivalidazione, `stateOf` sul corpo, `sherpa lock migrate`; `generate --cold` (sezione 3).
- Schema di config per i ruoli nuovi e `budgets.change`; `--run`; controllo dell'ID modello restituito.

**Criteri di accettazione.**
- Il job di replay della provenienza passa su una sequenza write → revise → rename registrata con lo stand-in.
- La migrazione dei lock del sample passa il test di compatibilità; dopo la migrazione un bump di versione dell'IR e un cambio di guida del pack, con `inputs` invariato, lasciano `codeHash` intatto e non chiamano l'implementer.
- `generate --cold` su una unit del sample chiama il modello anche con la cache piena e non scrive nel tree.
- Il report dice se `claude-code` restituisce l'ID del modello.

**Test negativi.** Draft modificato a mano → `ir/hand-edited`. Draft modificato a mano con il registro aggiornato a mano → il replay fallisce. `approve` con hash diverso da quello mostrato → rifiutato. Approvazione non firmata, firmata da una chiave non elencata, o da un ruolo non ammesso per quel gate → rifiutata. `approvers.yaml` cambiato in un commit non firmato da un `owner` → le approvazioni delle chiavi aggiunte sono rifiutate. `approve --by policy@1` → rifiutato. Patch su un file frozen o fuori perimetro → rifiutata. Edit del solo header di un file generato → non `edited`; edit del corpo → `edited`. Guida cambiata che rende invalido un file esistente → `stale`, `validatedUnder` non si aggiorna. ID modello restituito diverso dal pinnato → la chiamata fallisce.

**Stop.** La migrazione non conserva lo stato `current` dei file del sample.

**Dal proprietario.** La risposta alla domanda 1; le chiavi e i ruoli degli approvatori; una nuova approvazione G3 del sample (si rifà una volta sola, alla fine di M6b).

#### M6b. Superficie di revisione e cammini

**Costruisce.**
- Behavior packet ed exception packet resi da programma; lint `packet/language` (R1).
- `.sherpa/conventions.yaml`: voci atomiche con ID; ognuna nasce da una risposta firmata della persona a una domanda e ne porta il riferimento. Non sono IR: sono intento permanente, cioè testo della persona che i ruoli autori leggono come leggono il brief. Il file è versionato, il suo hash è nell'input di writer, reviser e scenario writer e nel registro di provenienza; un cambio marca gli IR scritti sotto la versione precedente come `conventions-changed`, e alla loro prossima versione i giudici di G2 rileggono l'IR intero. Non le leggono implementer e probe.
- Log a due lati (`side`, `touches`, `change`); domande con `due`, delega, `parked`; `inbox.list`, `inbox.notify` (R9).
- Generatore di cammini casuali, `walks.json` scritto al freeze e `sherpa walks write`, gli ID nello scope della unit `scenarioTests` e i record nei vettori della feature (sezione 3), con l'autotest sui mutanti.
- `durationMs` su `gate` e `generate`; lead time `needs-human` → approvazione; conteggio di decisioni e interazioni; triage deterministico prima del loop di riparazione (errore fuori dalle unit scrivibili → `needs-human` senza spendere tentativi); timeout per ruolo.

**Criteri di accettazione.**
- Sul sample congelato di oggi: i behavior packet delle versioni esistenti passano `packet/language`.
- *Leggibilità, misurata.* Il proprietario riceve 10 behavior packet del sample, 5 dei quali con un difetto seminato da un agente che non ha costruito il packet (guard invertito, notice sbagliato, transizione in più): ne riconosce ≥ 4 su 5 e non ne segnala più di 1 tra i 5 sani; minuti per packet nel report. Con cinque casi, e con un osservatore che sa che metà sono difettosi, è un cancello minimo: una sensibilità vera del 60% lo passa una volta su tre. Per questo la misura continua con i packet di taratura (R6) e si ripete sui packet del pilot in M10. Sotto soglia il packet si rifà prima di M7.
- I cammini girano sui due target del sample senza modifiche al testo dei template né alla versione dei pack e senza che una unit di modello cambi chiave; `trace/walk` prova che ogni cammino dei vettori ha girato; l'autotest sui mutanti passa; i test con i cammini durano al più il doppio di prima.

**Test negativi.** Un packet con un identificatore IR, una espressione CEL o YAML nel corpo → rifiutato dal lint. Exception packet alterato dopo la firma → approvazione nulla. Il writer non riceve voci `code` senza `touches`; il probe non riceve le conventions. Domanda scaduta su un IR non high-risk → il default diventa un'assunzione e la policy non attesta; su un IR high-risk → nessun default, Change `waiting`; dopo `changeWaitDays` → `parked`. Un comando di notifica scritto in un file del repository → ignorato. Un cambio dell'interprete dopo il freeze → `walks.json` e i file di test non cambiano. Un record di `vectors.json` o di `walks.json` modificato a mano → `oracle/edited`, G3 fallisce. Versione dell'oracolo del motore cambiata (simulata) e file invariati → `oracle/version`, non `oracle/edited`; dopo il comando di riscrittura il gate torna verde. Un cammino presente in `walks.json` senza test, o il cui test non ha girato → `trace/walk`, G3 fallisce.

**Stop.** I template non accettano gli ID dei cammini senza modifiche, o meno di 10 cammini stanno nel doppio del tempo: ci si ferma e si porta al proprietario la scelta tra una modifica minima dei pack prima di E1 (un test generico che itera sugli ID dei vettori; con la rivalidazione di M6a le unit di modello si rivalidano e non si rigenerano; G0 dei pack) o E1 senza cammini sul codice, con il limite dichiarato. Leggibilità sotto soglia dopo due rifacimenti del packet.

**Dal proprietario.** 1–2 ore per il test di leggibilità; la nuova approvazione G3 del sample.

### M7. E0: primo freeze reale

**Costruisce.**
- `scenarioWriter` con contesto ad allowlist imposta da programma (R4): la chiamata è rifiutata prima di partire se il contesto nomina `generated/`, `native/`, `.sherpa/units/`, o contiene transizioni e guard. Caso G0 `notes-scenario-blind`: gli scenari proposti falliscono sull'IR vecchio e passano sul golden, giudicati da `runScenarios`; misurato su Opus e Sonnet.
- `ir.write` per file nell'ordine di freeze (domain, port, feature, composition); dal secondo tentativo ripara con le operazioni di `ir.revise`.
- Verdetto della policy (R5) calcolato e registrato, in shadow.
- E0: in una copia, i quattro IR di notes dal writer reale al freeze; scenari dal `scenarioWriter`; behavior packet firmati dal proprietario.

**Criteri di accettazione.**
- Quattro IR congelati; il replay della provenienza copre ogni draft; nessuna modifica a mano.
- Ogni finding bloccante dei round G2 è chiuso da patch, `reject` con evidenza o risposta a `needs-intent`; il log lo mostra.
- Costo e durata **misurati** per chiamata di `ir.write`, `ir.revise`, `scenario.propose`, verifier, probe; misura della stessa chiamata di `ir.revise` col provider `anthropic` e prompt caching (D-18); volume e pause per limiti di rate della subscription. La tabella 6.2 e le stime di M8–M15 sono ricalcolate nel report.

**Test negativi.** Quelli di M6 rieseguiti con modelli reali. Contesto dello scenario writer con un percorso di codice o una transizione → rifiutato. Per ogni condizione P1–P8, un caso costruito in cui manca solo quella: la policy non attesta (otto test, più uno con P7 `unmeasured` e P3 mancante insieme).

**Stop.** Dopo 2 cicli completi autore-reviewer su un file il probe ha ancora finding bloccanti; > 50% dei finding diventa `needs-intent`; > $25; > 4 ore umane. Il problema è allora nel probe, nella pagina di semantica o nelle conventions, e va risolto prima di E1.

**Dal proprietario.** Risposte alle domande; firme dei behavior packet; conferma delle prime conventions.

### M8. E1 sul sample notes

**Costruisce.** `diffReader` con il suo contesto isolato e il caso G0 `notes-diff-questions` (un diff con un comportamento non dichiarato deve produrre la domanda che lo nomina; un intento vago deve produrre almeno una domanda e nessuno scenario); il ciclo di 2.4 con le divergenze rese come domande; i tre controlli sul draft (4.3); `scripts/e1.sh` e la tabella per modifica.

**Prova.** La fedeltà del backport e il ritorno rispetto al porting manuale (4.2).

**Criteri di accettazione.** La tabella per modifica con tutte le misure di 4.2; i due bracci sull'intento di una riga; i 6 controlli negativi con il loro esito e il numero di bug adottati; la classificazione; le riesecuzioni dei casi falliti o grigi; il verdetto secondo la regola sequenziale e il criterio di ritorno. I primi tre casi si misurano e si riportano prima di lanciare gli altri.

**Test negativi.** L'output del lettore del diff non compare nel contesto dello scenario writer (test sul builder del contesto); un intento che riprende una frase del lettore → rifiutato. Venti divergenze con la stessa causa → una domanda sola. Uno scenario che passa sull'ultimo IR congelato → `scenario/not-discriminating`. Un revise che cambia uno scenario bloccato → G2 layer 1 fallisce. Un intento che contraddice il codice non produce una patch. Oltre 3 giri o 8 domande → exception packet.

**Ore dell'esperto, per voce [S].** Scrivere 10 modifiche: 3 ore. Attese tenute da parte e stima del porting: 2 ore. Tre porting cronometrati: 1.5 ore. Decisioni, domande e conferme su 10 modifiche e sui due bracci: 3.5 ore. Conferma delle rese delle attese: 1 ora. Packet di taratura: 0.5 ore. Sei controlli negativi (scriverli e leggerne l'esito): 1.5 ore. Totale 13, tetto 14. La voce si controlla dopo i primi tre casi: se la proiezione supera il tetto si toglie il braccio (a), non si riducono i casi.

**Stop.** Regola sequenziale e stop di 4.2; tetto di ore dell'esperto.

**Dal proprietario.** Le 10 (poi 20) modifiche con attese tenute da parte e minuti del porting manuale, o la correzione della lista; il tetto di spesa.

### M9. Determinismo e giudici misurati

**Costruisce.**
- D1: job CI di replay su clone pulito.
- D3 (il lock è già quello di M6a): `effort`, provider e `promptHash` in fingerprint e provenienza; G0 a blocchi per gruppo; canary.
- D2: la prova a freddo.
- Stabilità dei verdetti e falsi blocchi: la catena dei giudici tre volte sui 40 IR difettosi e su 20 IR sani (4 congelati di notes e 16 varianti equivalenti di programma).
- Il verdetto della policy per G3 registrato in shadow (serve a D-12).
- **Suite di difetti IR seminati**: 40 IR difettosi che passano il layer deterministico (guard sbagliato, requisito mancante, comportamento in più, scenario debole). La scrive un agente che non ha costruito i giudici né i loro prompt, più 10 casi del proprietario o dell'esperto; 15 dei 40 restano fuori da ogni messa a punto dei prompt e si usano solo per il verdetto.
- Casi G0 per `verify-skill`, risk reviewer (difetto su due file, per D-16), `irWriter`, `escalationImplementer`.
- Mutanti estesi a `visibleWhen`, `enabledWhen` e agli step di use case non coperti (`interpreter/mutate.ts:34-68` [V]). Mutanti equivalenti: proposta dell'AI con motivo, ricerca di un controesempio da programma sui cammini, frase nel behavior packet.

**Criteri di accettazione.**
- Replay: 0 chiamate, 0 diff.
- Prova a freddo: ≥ 12 su 15 al primo passaggio, 15 su 15 dopo riparazione.
- Catena dei giudici: **≥ 36 su 40** trovati sull'intera suite. È l'unico criterio che decide. Cosa separa: con un recall vero del 95% passa nel 95% dei casi, col 90% nel 63%, con l'80% nell'8%, col 70% mai. Distingue una catena al 95% da una all'80%, non una al 90% da una all'85%: è un cancello minimo, e il campionamento di R6 continua a misurare.
- Controllo di sovradattamento, riportato e non usato come soglia statistica: il recall sui 15 casi tenuti da parte accanto a quello sui 25 usati per la messa a punto. Se sui tenuti da parte è più basso di oltre 15 punti, i prompt sono adattati alla suite: si rifà la messa a punto e si scrivono 15 casi nuovi.
- Per ogni giudice: recall proprio e marginale. Con circa 10 difetti per tipo queste cifre non distinguono 0.7 da 0.9: servono a ordinare la scala di fascia (6.1), e la scelta di tenere un giudice `advisory` la prende il proprietario sul report.
- Stabilità: quota di IR con lo stesso verdetto in tre letture su tre, nel report; sotto il 90% la policy chiede due letture concordi.
- Falsi blocchi: la catena blocca al più 2 dei 20 IR sani. I 20 sono le 4 versioni congelate di notes più 16 varianti equivalenti fatte da programma (rinomine, riordino, scenari riscritti con le stesse osservazioni): sono correlate tra loro, quindi è un cancello minimo. Cosa separa, se fossero indipendenti: con un tasso vero di falsi blocchi del 5% passa nel 92% dei casi, col 10% nel 68%, col 20% nel 21%. *Etichetta:* un blocco su un IR sano è falso solo se il finding è confutato, da programma (l'evidenza citata non regge al ricontrollo di 0012, o l'interprete dà l'osservazione che il finding nega) o dall'esperto; un finding che regge è un difetto vero del sample, si corregge e quell'IR esce dal conteggio. I 4 IR di notes sono quelli su cui i giudici sono stati messi a punto in M4 e M5: il tasso su di essi è ottimista, e il report dà a parte quello sulle 16 varianti. Sopra soglia si rivedono le checklist prima del pilot. La misura si ripete in M10 sugli IR del pilot, che sono indipendenti da questi, e il report di M10 dà il tasso sui due insiemi.

**Costo, per voce [S].** Catena dei giudici, tre letture di 60 IR a $0.10–0.15 l'una: $18–27. Messa a punto dei prompt sui 25 casi, due passate: $5–8. Scrittura dei 30 IR difettosi dell'agente (Sonnet): $3–6; le 20 varianti sane sono di programma. Casi G0 nuovi (quattro ruoli, tra cui Fable e Opus): $4–8. I packet di taratura sono resi da programma su difetti presi dalla suite: $0. Prova a freddo (15 rigenerazioni, più le 15 di Sonnet se scatta lo stop): $2–4. Scala di fascia dei giudici, se serve: fino a +$5. Totale $32–58. Stop a $60: il motore si ferma, il report dice quale voce ha superato la stima, e il proprietario decide se finanziare il resto.

**Test negativi.** Cambiare `effort` → `changedSince` non vuoto e gruppo bloccato. Gruppo G0 cambiato → P7 impedisce l'attestazione. Un ruolo senza caso G0 non produce finding bloccanti. Un mutante dichiarato equivalente per cui il programma trova un controesempio resta nel punteggio.

**Stop.** Prova a freddo sotto criterio: il modello di fascia bassa non regge quelle unit; si misura Sonnet come implementer sulle stesse 15 e si porta la scelta al proprietario. Catena sotto 36 su 40 anche dopo la scala di 6.1: la policy non è attivabile; il piano prosegue in shadow e vale D-17. Più di 2 falsi blocchi su 20 anche dopo una revisione delle checklist: stesso esito, perché una policy che blocca gli IR sani manda ogni freeze a una persona. Spesa oltre $60.

**Dal proprietario.** 10 difetti seminati; approvazione del baseline G0 nuovo.

### M10. Pilot step counter, flusso spec-driven reale

**Costruisce.** `examples/steps/` come da `m5-answers.md`: port `StepSensor` L4 high-risk, contratto neutro con `availableFrom`, host app, permessi nelle host app. Intervista con opzioni, default e read-back ogni N turni (caso G0 `notes-interview-vague`). Insieme: i quattro finding dello store iOS, Gradle pinned scaricato dal motore.

**Criteri di accettazione.** IR congelati senza mani umane sull'IR; exception packet del port firmato dal `port-owner`, che nel pilot è chi scrive i moduli `StepSensor`; il test di leggibilità di M6b ripetuto sui packet del pilot; costo del flusso misurato contro la tabella 6.4; falsi blocchi della catena sugli IR del pilot, riportati accanto a quelli di M9; G3 con risk review; G4 sui due target. Sui device, una checklist con esito sì/no per riga, registrata nel report con il modello del device: passi di oggi che crescono camminando; obiettivo giornaliero raggiunto; storia a 7 giorni; permesso negato; permesso ristretto; su Android, conteggio corretto dopo un riavvio. Classificazione dei finding bloccanti (fatto ricavabile dalle fonti / scelta d'intento).

**Test negativi.** Quelli di M6 e M7 rieseguiti sul pilot; il freeze del port senza exception packet firmato dal `port-owner` è rifiutato.

**Stop.** > 3 round per file senza freeze; > $45; > 30% dei finding convertiti in domande (tornare a conventions e G0, non alla persona).

**Dal proprietario.** I due device; chi scrive i moduli `StepSensor`; le risposte dell'intervista.

### M11. E1 sul pilot

Come M8, a prompt fermi (4.2, Validità), con 10 modifiche su unit di modello e moduli `native/` (campioni dopo un reboot, storia prima di `availableFrom`, refresh dopo il resume). I controlli negativi si ripetono con tre bug seminati diversi; il report dà i bug adottati su sei (M8 più M11). Non si fa se il go/no-go 1 è no-go.

**Go/no-go 2.** Conferma dell'uscita, con i contatori di shadow per classe riportati.

### M12. Codice a mano: seme, unit, rinnovo, escalation

**Costruisce.** La scala di 5.1: `origin: person` nel lock, adozione come seme, rigenerazione a freddo fuori dal tree, unit con motivo e owner, copia canonica, stati di drift (`person`, `needs-revalidation`, `in-change`), hook git e CI, rinnovo automatico, escalation con default, tetto.

**Criteri di accettazione.** Un caso di test per gradino dimostra che il motore li prova in ordine e registra l'esito (token, platform-only, backport, seme, unit). Rigenerare a input invariati: 0 chiamate e 0 diff anche per seme e unit a mano. Contratto cambiato con codice a mano che passa: record nuovo dal programma, nessuna escalation. Contratto cambiato con codice che fallisce: stub nel tree, proposta, escalation, exit 3. Conteggio per motivo in `status` e `metrics`.

**Test negativi.** Edit a mano non approvato → G4 fallisce. Unit template, data o test → mai approvabile. Motivo `ir-gap` → rifiutato. `keep` su codice che fallisce il contratto → rifiutato. Unit modificata dopo l'approvazione → hook, G3 e G4 falliscono. Seme che diverge dall'IR su un cammino → `stale`, mai `current`. Regione cambiata dal modello fuori dall'elemento cambiato, su un seme → blocco. Oltre il tetto → G4 chiede una decisione. Il contesto di `ir.revise` con un percorso di un seme → rifiutato.

**Stop.** Più di una escalation ogni 3 Change sulla stessa feature nel sample: il contratto è troppo largo, si rivede prima di M13.

**Dal proprietario.** Il tetto per feature.

### M13. Il Change

**Costruisce.** Oggetto Change (modalità Spec e Code, branch e worktree), le due decisioni (R8), il ciclo di 2.4 come prodotto, gli esiti token e platform-only, Verify (deterministico bloccante, AI advisory), `rpc.cancel` e `progress` (i controlli durano minuti), budget per Change.

**Criteri di accettazione.** Uno script documentato porta un Change code-driven sul sample dall'edit a mano a G4 sui due target con al massimo due decisioni firmate e al più 8 interazioni; il motore conta le prime dai record e le seconde dal log. Un Change di token arriva a G4 sui due target; uno platform-only arriva a G4 senza toccare l'IR e con il record firmato. Tre numeri di costo per Change in `metrics`.

**Test negativi.** Backport prima dei controlli → rifiutato. C2 fallito → blocco. `ready` con G4 fallito → rifiutato. Base cambiata → `behind`, approvazioni nulle. Esito platform-only senza firma → rifiutato.

**Stop.** Mediana > 10 minuti umani (decisioni e interazioni), > 2 firme o > 8 interazioni per Change sul sample.

### M14. Hook di piattaforma e test di view

**Costruisce.** Test di view da template sull'albero di accessibilità nei due pack (cambia la versione dei pack: con la rivalidazione di M6a le unit esistenti si rivalidano, non si rigenerano). Modifiche allo schema dell'IR, con nuova versione dello schema, regole in `ir/checks.ts` e nessuna modifica ai file già congelati (i campi sono opzionali): `optional` sui port, con il default generato dai pack; il tipo di elemento hook neutro; il vocabolario dei punti di aggancio. Classe di rischio (D-15); `l0/platform-name` sulle dichiarazioni degli hook.

**Criteri di accettazione.** Un hook neutro con corpo reale e con default dà osservazioni identiche su vettori, cammini e test di view. Un port opzionale passa i suoi casi su un target ed è default sull'altro. Sul pilot: refresh al resume come port opzionale. I test di view trovano ≥ 4 difetti seminati su 5 (pulsante nascosto, etichetta sbagliata, nodo mancante, ordine, stato disabilitato).

**Test negativi.** Hook neutro che nasconde un pulsante → rifiutato dai test di view. Import fuori allowlist o accesso allo state holder → rifiutato. Corpo senza dichiarazione nell'IR → G3 fallisce. Nome di piattaforma nella dichiarazione di un hook → `l0/platform-name`.

**Stop.** Test di view sotto 4 su 5: gli hook neutri nelle view non si costruiscono e la rifinitura resta gradino 4 con motivo `neutral`.

### M16. Progetto nativo dell'app e identità di rilascio

Studio: `docs/m16/study-m16.md`. Decisioni 0140–0149: le risposte del proprietario sono in 0140. Il proprietario ha ristretto M16 all'app: "l'MVP deve permettere solo l'implementazione dell'app", con la porta aperta alla libreria, che passa a M17. Il numero è un'identità, non un ordine: M16 viene dopo l'integrazione di M9, M10, M12 e M14, **prima del run reale di M10 e prima di M15**, perché l'IDE ne usa i comandi. M13 può correre in parallelo.

**Costruisce.**
- **Fatti dell'app nell'IR, solo neutri.** Sulla composition, opzionali: `app.icon` e `app.launch` (asset L2, token). Sui port: `capabilities` (lista chiusa e neutra: `motion`, `location`, `camera`, …, `background.*`) con il testo che l'utente legge, e `data` (cosa lascia il dispositivo). Permessi, testi d'uso e manifest di privacy si derivano per target, mai scritti due volte. I mark L3 hanno uno schema del pack e un lowering (`ladder/mark`). `l0Strings` salta solo `app.targets`.
- **Un solo modello di impostazioni.** Il pack dichiara `settings` con uno di cinque scope (`identity`, `project`, `machine`, `person`, `secret`); il motore conosce gli scope, non i campi. Sostituisce `adapters`: un valore di macchina nella config è `settings/out-of-scope`, e la regola di `docs/parallel.md` diventa un controllo. I segreti sono solo riferimenti (`keychain:`, `env:`, `file:`) e arrivano ai tool solo per ambiente, mai in argv, nei log o via RPC. I tool pinnati (Gradle oggi) passano nel pack (`tools`), con un solo `ensureTool`: 0082 emendata.
- **Un solo record firmato per app**, `.sherpa/release/<composition>/`, catena come quella degli approvatori, firmata da un `owner`: identità (team, app id per ambiente, certificato di upload) e rilascio (versione, build monotona). Unit `release` (`Release.xcconfig`, `release.properties`) li portano nei byte del progetto, fuori dall'hash di G3: cambiare team o tagliare una release non riapre nessun G3. Senza record (il sample, finché le firme sono rinviate) l'identità è un segnaposto locale esplicito e G5 resta `needs-human`.
- **Il progetto generato**, sui target il cui pack ha `deliver.app`: unit di tipo `project`, solo template e data. iOS: `.xcodeproj` da template del pack, entry, `Info.plist`, entitlement, `PrivacyInfo.xcprivacy`, asset, xcconfig, `ExportOptions.plist`, test host per i test di view. Android: build dell'app, manifest derivato, R8, icone adattive, entry con richiesta dei permessi tramite l'environment. Le persone tengono i moduli `native/<target>/` (ognuno con una factory `make{Port}(environment)`, controllata al G3 del port) e i corpi degli hook, compilati nell'app. Le host app (0041) spariscono. Unit di workspace con `gates:`, così l'environment non riapre i G3 di domain e feature.
- **Gate.** G2: `app/lowering`, `app/purpose`, `app/icon`, `ladder/mark`; il packet dice cosa l'app chiede all'utente. G3 del port: `capability/undeclared`, `privacy/reason`, `port/provider`. G3 della composition: build dell'app. G4, quinto layer `project`, riproducibile e senza segreti: build di release non firmata e confronto tra ciò che il prodotto dichiara e ciò che l'IR deriva (`project/undeclared`, `project/extra`). **G5**, rilascio: record valido, G4 completo, soglie datate (`floors`: quelle degli store, per un'app), controlli locali di firma dei pack (`SHERPA-CHECK`), pacchetto firmato, approvazione dell'owner; online solo con `--online`.
- **CLI e RPC.** `sherpa target show|link|unlink|secret|check`, `sherpa release cut|show`, `sherpa tools ensure` (sostituisce `tools gradle`), `gate run G5`; i metodi RPC corrispondenti e un quinto tipo di evento, `release`.
- **La porta aperta alla libreria** (studio §3.9), a costo quasi nullo:
  - la capacità del pack è `deliver`, con la forma `app` e le tabelle comuni al livello di `deliver`;
  - un solo punto nel motore, `deliveryOf`, che in M16 restituisce `app`;
  - nessuna chiave `delivery` nella config e nessuna sezione `delivery` nel brief: `app` è implicito, e aggiungerle in M17 è additivo (gli schemi sono chiusi);
  - il record ha `targets.<t>` come mappa aperta validata dalle impostazioni dei pack, e la build obbligatoria solo se la forma la dichiara;
  - il layer 5 di G4 prende il nome della forma (`project`), e i layer di G5 hanno nomi generici (`floors`, non `store`);
  - l'entry dell'app è una funzione, `make{App}(environment)`;
  - `appFacts` resta neutro.

  Costano qualcosa solo `deliveryOf`, la build dichiarata dal pack e la forma dell'entry: in tutto mezza giornata o una giornata.

**Coordinamento.** Un solo merge porta tutte le modifiche di schema (additive al formato 0.2), un solo bump dei due pack (0.2.0 → 0.3.0, con `targetSdk 36`) e il prompt del writer (quelli dell'intervistatore e del brief writer non cambiano: l'intervistatore resta bloccato solo dal gruppo `schemas` fino alla stessa riaccettazione); poi una sola rigenerazione del sample, senza chiamate a modelli, e una sola riaccettazione di G0, quella già prevista nel run reale di M10. Nessun file congelato del sample cambia.

**Criteri di accettazione.**
- Sul sample, i progetti generati si compilano e si archiviano senza firma sui due target; G4 layer 5 passa; si riaprono solo i G3 di `notes.app` e `notes.note-store`.
- Sul pilot: la capacità `motion` e il riavvio derivati dal port. La riga della checklist "l'app non crasha alla prima lettura del sensore" diventa un controllo di programma a G3 e G4.
- Su una copia, un record di debug firmato con `approvers simulate` porta G5 a `needs-human`, con il packet di ciò che lo store vedrà.
- Test di view iOS ospitati: ≥ 4 difetti seminati su 5, prima di accenderli.

**Test negativi.** Valore di macchina nella config → `settings/out-of-scope`. Segreto in argv → `pack/secret-in-argv`; segreto in log, `--json` o RPC → test fallito. Record modificato, fuori ordine o firmato da un non owner → rifiutato. Modulo che legge il sensore dietro un port senza `motion` → `capability/undeclared`. Prodotto senza la chiave d'uso → `project/undeclared`; permesso che nessun port spiega → `project/extra`. Versione che non cresce → `release/monotonic`. Soglia di store scaduta → G5 fallisce. Keystore il cui certificato non è `uploadCert` → G5 fallisce. Approvazione G5 con fingerprint o record cambiati → nulla.

**Stop.** Xcode pinnato non compila né archivia il progetto da template in nessuno dei due formati (si misura XcodeGen); test di view iOS sotto 4 su 5; la rigenerazione del sample riapre altri G3 o chiama un modello; un segreto compare fuori dall'ambiente del processo; G4 layer 5 ha bisogno di chiavi; oltre 25 giorni. Nessuno stop in dollari (0140): il costo si riporta.

**Dal proprietario.** Risposte date (0140). Più tardi, con le firme vere, il primo record e una approvazione G5.

**Nota (Play).** Oggi il pack Android ha `compileSdk 35` e le host app `targetSdk 35`: dal 2026-08-31 Play chiede API 36 per app nuove e aggiornamenti (API 37 da agosto 2027). Un'app generata oggi non si potrebbe caricare; il bump 0.3.0 lo corregge e le soglie datate entrano nel pack.

### M15. Server per l'IDE

**Costruisce.** Metodi e comandi per ogni caso d'uso nuovo (test di parità di 0033), parametro `change`, eventi; `ir.refs`, `ir.rename`, `ir.read`; G3 per policy secondo D-12, attivabile con le stesse regole di R6 sui verdetti registrati in shadow da M9 (stessi contatori per classe, stessa taratura, stessa disattivazione); README, riferimento e decisioni da 0045.

**Criteri di accettazione.** Il test di parità CLI↔RPC copre ogni metodo nuovo. Uno script client, senza CLI, esegue via `sherpa serve` l'intera sequenza di M13 (apri Change, leggi packet, approva con firma, controlli, freeze, generate, G3, G4) e annulla una chiamata lunga con `rpc.cancel`; su una copia collega un'identità di debug (`target.link`), la controlla e porta G5 a `needs-human` (M16). Il controllo periodico delle scadenze di firma in `serve` (evento `release`) è di M15.

**Test negativi.** Rename su file frozen o con collisione → rifiutato. Approvazione via RPC senza firma valida → rifiutata.

### M17. Consegna come libreria

Studio: `docs/m17/study-m17.md`, che parte dal disegno spostato da M16. Decisioni 0150–0159; l'unica domanda del proprietario (se una libreria può lasciare un port all'app che la usa: no) è già registrata in 0140. Viene dopo M15, perché l'MVP è l'app; può correre in parallelo con M11 e M13 una volta chiuso M16, senza ritardare M15.

**Costruisce.**
- **App o libreria, scelta di prima classe.** L'intervista chiede per ogni target se si consegna un'app da pubblicare o una libreria per un'app che esiste già. Il brief lo registra (sezione opzionale `delivery`, con i turni citati) e G1 lo approva (`brief/delivery`, `delivery/unsupported`). `delivery: app | library` nella config prende il default dal brief; una differenza è `delivery/mismatch`. Cambiano i prompt dell'intervistatore e del brief writer e il caso G0 `notes-interview-vague` (etichetta `delivery`).
- **La libreria**, seconda forma di `deliver`:
  - superficie pubblica derivata dalla composition (root, `make{App}(environment, overrides)`, environment, port con contratto e default, factory, tipi di dominio), scritta in `api.json` e confrontata da G3 con `read.public` (`library/extra-public`, `library/missing-public`);
  - semver calcolata dai livelli di versione degli IR (`checkVersion`) e dal diff della superficie (`release/semver`);
  - forma di registry dichiarata dal pack: pacchetto Swift taggato o XCFramework su iOS, AAR su Maven con POM e coordinate su Android; un pack web dichiarerà un pacchetto npm nello stesso modo. Coordinate e registry stanno nel record firmato; le credenziali sono riferimenti a segreti.
- **I port.** Moduli e factory viaggiano nella libreria. Il consumer può sostituire un port con `overrides` e il kit di test del contratto. Si generano `INTEGRATION.md`, le dichiarazioni che l'app deve portare e, su iOS, un frammento xcconfig per i testi d'uso; su Android i permessi arrivano dal merge del manifest dell'AAR.
- **Consumer check** come layer 5 di G4, al posto di `project`: un'app consumer generata, mai pubblicata, che usa la libreria impacchettata come un esterno (solo la superficie pubblica). Collega le factory, sostituisce un port con uno stub che passa il contratto, e verifica che dichiarazioni e privacy arrivino (`library/consumer-build`, `library/undeclared`, `library/extra`, `library/override`).
- **Pubblicazione**: la variante libreria di G5, sullo stesso record.

**Coordinamento.** Un bump dei pack (0.3.0 → 0.4.0) con le modifiche di schema (brief, config, pack, tutte additive), di prompt e del caso in un solo merge. Segue una sola riaccettazione di G0, inevitabile perché cambiano i prompt dell'intervistatore e i pack. Il sample `examples/notes` resta un'app e si rigenera senza chiamate a modelli.

**Criteri di accettazione.** Su una fixture di test (`test/fixtures/library/`, il brief di notes con `delivery: library`; nessun terzo sample nel repository):
- l'app consumer si compila contro la libreria impacchettata sui due target;
- i permessi arrivano al manifest unito su Android, e il manifest di privacy arriva al report dell'app su iOS;
- G5 nella variante libreria arriva a `needs-human`.

Nessun file congelato, nessuna chiave di unit dell'app e nessun nome di layer cambia per le app.

**Test negativi.** Target senza `delivery` nel brief → `brief/delivery`. Config diversa dal brief → `delivery/mismatch`. Simbolo pubblico fuori superficie → `library/extra-public`. Versione di libreria sotto il livello calcolato → `release/semver`. Consumer che usa un simbolo fuori superficie → non compila (`library/consumer-build`). Permesso derivato che non arriva al consumer → `library/undeclared`.

**Stop.** Il consumer non si compila contro la sola libreria impacchettata, o su iOS nessuna forma porta il manifest di privacy all'app: la libreria su quel target aspetta. La porta aperta di M16 non regge (cambierebbe un file congelato, una chiave di unit dell'app o un nome di layer). Oltre 12 giorni. Nessuno stop in dollari (0140).

## 8. Criteri di accettazione del pass

Il pass è chiuso quando ogni frase è vera e rieseguibile su un clone pulito.

1. Nessun freeze nasce da un draft che il replay della provenienza non riproduce.
2. Nessuna approvazione umana ha per oggetto testo IR: ogni packet passa `packet/language`; ogni approvazione è firmata da una chiave elencata con il ruolo ammesso e cita l'hash del packet mostrato.
3. Ogni freeze ha un record: della policy, con le otto condizioni e la loro evidenza, o di una persona su un exception packet.
4. Ogni condizione di R5 ha un test che impedisce l'attestazione quando manca.
5. Ogni ruolo modello ha un caso G0 a etichette di programma, o è marcato `unmeasured` e non può bloccare né attestare.
6. Replay su clone pulito: 0 chiamate, 0 diff. Prova a freddo: ≥ 12 su 15 al primo passaggio, 15 su 15 dopo riparazione, su scenari e cammini. Limite dichiarato: vale sulle osservazioni che l'IR definisce.
7. Un bump di versione o un cambio che non tocca slice e stub non cambia `codeHash`.
8. Un Change code-driven va dall'edit a G4 sui due target con al massimo due decisioni firmate e 8 interazioni; uno platform-only non tocca l'IR e porta la firma che lo dichiara.
9. Il contesto dello scenario writer non contiene mai codice, transizioni né l'output del lettore del diff, e l'intento che riceve è scritto dalla persona e non ne riprende le frasi; un test prova ciascun rifiuto. Quanto il codice influenzi comunque l'intento attraverso le domande è misurato da E1, non escluso.
10. Un intento che contraddice il codice non produce mai una patch IR; ogni divergenza tra codice e bozza diventa una domanda.
11. Il codice a mano che resta ha motivo, owner e record; un edit non approvato, cambiato dopo l'approvazione o il cui contratto fallisce, fallisce G4; un seme che diverge dall'IR non è mai `current`.
12. Un hook non dichiarato nell'IR, o un hook neutro che cambia un'osservazione, è rifiutato.
13. E1 ha girato sui due sample; cifre, controlli negativi, classificazione e confronto col porting manuale sono negli stop report.
14. Ogni stop report riporta dollari, minuti macchina, decisioni e minuti umani.

## 9. Rischi residui

| Rischio | Gravità | Mitigazione nel piano |
|---|---|---|
| La catena dei giudici non raggiunge il recall richiesto | Alta | M9 lo misura prima del pilot; scala di fascia (6.1); altrimenti shadow permanente e D-17 |
| E1 nella zona grigia (probabile tra 60% e 80% veri) | Alta | Tabella per classe, riesecuzioni, ripetizione sul pilot a prompt fermi; decisione del proprietario |
| Intento povero: l'IR è fedele all'intento e non al codice | Alta | Lettore del diff, divergenze come domande, attese tenute da parte, due bracci |
| Un agente con accesso al disco falsifica operazioni di provenienza o usa una chiave non protetta | Media | Replay in CI, firme, chiavi con conferma; limite dichiarato in R2 e R7 |
| Ciò che le osservazioni non vedono (tempi, layout) diverge tra piattaforme | Media | Test di view in M14; dichiarato come limite di D2 fino ad allora |
| I cammini non entrano nei test senza toccare i pack | Media | Verificato in M6, prima di ogni spesa; stop con due alternative |
| Trenta freeze correlati non provano la soglia | Media | Cancello minimo, difetti seminati negli audit, campionamento permanente, disattivazione al primo difetto reale |
| Limiti di rate della subscription sui modelli forti | Media | Misurati in M7; letture di risk review contate; provider API come alternativa (D-18) |
| M6 più lunga del previsto: è il prerequisito di tutto | Media | È solo programma, senza spesa in modelli; due stop definiti (M6a, M6b) |
| Un solo proprietario copre tutti i ruoli: la separazione è nominale e la taratura non è cieca | Media | Dichiarato; la taratura misura la sensibilità su packet di cui non sa quali sono difettosi; con più persone i ruoli si separano senza cambiare il motore |
