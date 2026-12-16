# Sherpa: il motore, com'è oggi

> **Prima della riscrittura.** Questo documento descrive il motore TypeScript com'era al tag `legacy-final`. È un input di `docs/rewrite/spec/` e viene riscritto alla milestone M11 di `docs/rewrite/plan.md`.

Documento di riferimento autonomo su **Sherpa** e solo su Sherpa: che cosa è, come funziona, che cosa un programma client può fare con lui. È scritto per chi deve costruire un client (per esempio un IDE) senza aver mai visto il codice. Non propone schermate, stack o roadmap di un client: quando dice che cosa il motore si aspetta da un client, lo dice come fatto del contratto.

- **Stato descritto.** Repository `Artides/Sherpa`, branch `develop`, commit `b0d2318` (2026-12-14; `integration` è stato unito in `main` con `dd8a349` e `main` in `develop`). Il documento è stato scritto al commit `459cb29` e riallineato al codice di `develop`: dopo `459cb29` il codice è cambiato solo con `1718842` (i comportamenti sospetti 2 e 3 dell'Appendice A, corretti) e nei testi di documentazione. Suite: verde; `sherpa drift` sul sample pulito ("the generated code is what the engine wrote").
- **Fonti.** Il codice (`src/core/`, `src/server/`, `src/cli/`, `schemas/`, `prompts/`, `packs/`), il sample `examples/notes/`, i documenti `README.md`, `docs/protocol.md` (protocollo 1.1.0), `docs/ide-guide.md`, `docs/ir-reference.md`, `docs/packs.md`, `docs/profiles.md`, `docs/followups.md`, il piano `docs/review/3-piano-rivisto.md`, le decisioni `docs/decisions/0001–0172`, i report `docs/m7/report-m7.md` e `docs/m9/report-m9.md`. Dove documento e codice divergono vale il codice; le divergenze trovate sono nell'**Appendice A**.
- **Lingua.** Prosa in italiano; identificatori, comandi, metodi, percorsi e nomi di regola esattamente come nel codice.
- **Citazioni.** `file:riga` solo dove serve a ritrovare una regola; i numeri di riga si riferiscono a `459cb29`. Nei file cambiati da `1718842` (`src/core/flow/flow.ts`, `src/core/change/result.ts`, `src/core/backport/change.ts`, `src/server/rpc.ts`, `src/core/api.ts`, `src/core/targets.ts`) possono essere spostati di qualche riga: cercate il nome della funzione.

## Indice

1. [Che cos'è Sherpa, e i principi che valgono ovunque](#1-che-cosè-sherpa-e-i-principi-che-valgono-ovunque)
2. [Gli artefatti e dove vivono su disco](#2-gli-artefatti-e-dove-vivono-su-disco)
3. [L'IR in profondità](#3-lir-in-profondità)
4. [I ruoli AI, i modelli, G0](#4-i-ruoli-ai-i-modelli-g0)
5. [I gate G0–G5](#5-i-gate-g0g5)
6. [I due flussi](#6-i-due-flussi)
7. [La generazione](#7-la-generazione)
8. [Target, impostazioni, segreti, rilascio](#8-target-impostazioni-segreti-rilascio)
9. [Il server e il protocollo](#9-il-server-e-il-protocollo)
10. [Valutazione e misura](#10-valutazione-e-misura)
11. [Lo stato attuale, onestamente](#11-lo-stato-attuale-onestamente)
12. [Glossario](#12-glossario)
- [Appendice A: dove codice e documenti divergono](#appendice-a-dove-codice-e-documenti-divergono)

---

## 1. Che cos'è Sherpa, e i principi che valgono ovunque

Sherpa è un **motore headless** (nessuna interfaccia propria) per lo sviluppo *spec-driven* di app mobili native. Trasforma un'intervista con lo sviluppatore in una **rappresentazione intermedia versionata (IR)** in YAML, neutra rispetto alla piattaforma, e l'IR in codice **SwiftUI** (iOS) e **Jetpack Compose** (Android), passando per **gate** che sono programmi. È scritto in TypeScript (Node.js ≥ 22), con licenza MIT.

Ha **una sola libreria e due fronti**: `src/core/api.ts` è la superficie dei casi d'uso; il comando `sherpa` (`src/cli/main.ts`) e il server JSON-RPC `sherpa serve` (`src/server/rpc.ts`) chiamano le stesse funzioni. Tutto ciò che si può fare da riga di comando si può fare via RPC, e viceversa (a parte poche eccezioni dichiarate, come l'inserimento interattivo di un segreto).

```
intervista ──► brief ──G1──► file IR (YAML) ──G2──► IR congelato ──► codice generato ──G3──► per IR, per target
                              domain · port · feature · composition       │
                                                                         └──G4──► la composition, tutti i target
                                                                                     │
                                                                                     └──G5──► un rilascio (app o libreria)
G0: la suite di valutazione, prima che un cambio di regole, pack, prompt, schemi o modelli sia usato
```

Un'altra vista, per livelli di responsabilità:

```mermaid
flowchart TB
  subgraph Persone
    dev[Sviluppatore: risponde, scrive l'intento, modifica codice o IR]
    owner[Owner / port-owner / platform-expert: firmano]
  end
  subgraph Modelli["Ruoli AI (scrivono o giudicano, mai decidono)"]
    iv[interviewer] --> bw[brief writer]
    irw[irWriter] --> rev[irReviser]
    sw[scenarioWriter]
    ver[verifier]; probe[implementerProxy]; risk[highRiskReviewer]
    impl[implementer] --> esc[escalationImplementer]
    dr[diffReader]
  end
  subgraph Programmi["Programmi deterministici (decidono)"]
    checks[checks IR, linker, interprete CEL]
    gates[G1–G5]
    gen[generatore: template, lock, drift]
    tools[build e test nativi: Xcode, Gradle]
  end
  dev --> iv
  Modelli --> Programmi
  Programmi --> owner
```

### 1.1 L'IR è la fonte di verità; il codice nativo ne deriva

- L'IR è la specifica. Ha quattro tipi di file YAML (domain, port, feature, composition), controllati da JSON Schema e da un linker, con espressioni in **CEL**. Un **interprete di riferimento** esegue macchine a stati e use case: ogni scenario ha **vettori di test calcolati**, che diventano i test su ogni piattaforma.
- Il codice in `generated/<target>/` **non si modifica a mano**. Ogni file è in un **lock** con l'hash dei suoi input. Una modifica a mano è *drift*: un hook git di pre-commit (`sherpa hook install`) e G4 la rifiutano.
- **Un pack contiene tutto ciò che riguarda una piattaforma** (template, stub, regole, guide per i modelli, come si leggono i tool). Il motore non contiene nulla di Swift o di Kotlin.
- **Solo il motore scrive l'IR.** Ogni cambiamento di un draft è un'operazione registrata in `.sherpa/ir/operations/<file>.jsonl`. Un draft è valido solo se è la fine della sua catena di operazioni (decisione 0047); altrimenti G2 fallisce con `ir/hand-edited`. Come contratto: **un client non scrive mai file del progetto** (né IR, né brief, né record, né codice generato); passa sempre da un'operazione del motore (`ir.edit`, `ir.rename`, `ir.bump`, i metodi `flow.*`).
- Il limite è dichiarato nel codice (`src/core/ir/operations.ts:1-8`): un agente con accesso al disco può falsificare una catena coerente. Il registro rende ogni modifica riproducibile e ferma le scorciatoie; non è una prova crittografica di chi ha scritto cosa.

### 1.2 Determinismo e replay senza chiamate a modelli

"Deterministico" ha tre livelli (piano, §3):

| Livello | Significato | Come si prova oggi |
|---|---|---|
| **D1 replay** | Gli stessi input committati danno gli stessi byte con zero chiamate a modelli | `sherpa replay` (RPC `replay.run`): cosa `generate` scriverebbe, rimuoverebbe e chiamerebbe su ogni target, il drift, il replay di ogni draft. Exit 1 se qualcosa cambierebbe. La CI lo esegue su un secondo clone (`scripts/replay.ts`) |
| **D2 comportamento** | Una rigenerazione a freddo accettata dà le stesse osservazioni sui vettori degli scenari e su 30 cammini casuali | Cammini casuali (`walks.json`), prova a freddo (`generate --cold --proof`), test di view |
| **D3 processo** | Tutto ciò che influenza l'output è nella chiave di unit, nel fingerprint G0 o nella provenienza del lock; ciò che non cambia il codice non ne cambia l'hash | Hash del corpo senza la riga di header; chiave di unit divisa in `inputs` e `process`; stato `revalidate` |

Conseguenze per un client:

- **Input invariati, zero chiamate e zero diff.** Un use case cambiato rigenera solo le unit che lo leggono.
- **Gli oracoli memorizzati** (`vectors.json`, `walks.json`) si scrivono al freeze e poi si leggono, non si ricalcolano. Un cambio dell'interprete non cambia file approvati. All'ingresso di G3 e G4 il motore li ricontrolla: byte diversi da quelli che calcola danno `oracle/edited`; un'altra versione dell'oracolo (`ORACLE_VERSION = "1.0.0"`, `src/core/interpreter/walks.ts:15`) dà `oracle/version` e chiede `sherpa vectors write` / `sherpa walks write`, eventi espliciti che riaprono G3.
- Nessun parametro di sampling viene inviato ai modelli: il determinismo non si fonda sul campionamento.
- **`SHERPA_RECORDING=<file>`** sostituisce il provider con risposte registrate (`ScriptedProvider`): ogni comando gira senza modelli. È così che girano i test (`test/support/stand-in.ts`) e `scripts/demo.sh`.
- **`--now <ISO>`** (o `SHERPA_NOW`, decisione 0174) fa partire l'orologio del motore da quell'istante, e da lì l'orologio corre: serve ai test e alle dimostrazioni su una copia. È accettato solo con `SHERPA_RECORDING` e mai sul `examples/notes` del motore stesso, così nessuno può retrodatare un atto sul sample. `npx tsx scripts/prepare-copy.ts <cartella>` prepara una copia del sample (repository git, firmatario simulato, `Q-1` del brief risposta con la risposta del proprietario del 14 dicembre), che quindi non si parcheggia dal 2026-12-24.

### 1.3 Firme e gate

- **I gate sono codice.** Un gate esegue i suoi layer in ordine e si ferma al primo che non passa; il suo stato è `pass`, `fail` o `needs-human` (`src/core/gates/gate.ts:7,42-45`).
- **I modelli hanno ruoli e i programmi li giudicano.** Un finding di un revisore blocca solo con un'evidenza che un programma può ritrovare (una citazione esatta, un elemento esistente). Un finding senza evidenza è scartato (`findings.ts:62-71`).
- **Ogni atto di una persona è legato a ciò che ha visto.** Un flusso mostra un *packet* e il suo hash; la conferma (`flow.confirm`) e la luce verde (`flow.greenLight`) prendono quell'hash e rifiutano se il packet, rieseguito, è cambiato. In un progetto che firma (`signing: ssh`) l'atto è **firmato** con la chiave SSH della persona (`ssh-keygen -Y sign`) e conta solo se il firmatario è nel file degli approvatori fidato; non ci sono ruoli (0178).
- **Una sola approvazione per flusso: la luce verde** (0183). G1, G2 e G3 non hanno un'approvazione propria: il brief è *confermato* (una risposta, tenuta con il flusso), G2 passa con la luce verde che nomina l'IR, G3 è un verdetto dei programmi registrato dal motore. Solo G5, il rilascio, ha ancora la sua approvazione (`gate.approve` rifiuta ogni altro gate: `gate/flow-only`).
- Le firme avvengono **sulla macchina del server**; il client indica una chiave per percorso, mai il materiale della chiave (§9.8).

### 1.4 Ogni dubbio va a una persona (decisione 0160)

Decisione del proprietario del 2026-12-13: *"Whatever an implementer would have to guess goes up to a person."* In concreto (0161):

- ogni `g2.guess` del probe è una **domanda** per una persona: il motore non la trasforma mai in consiglio e non la scarta perché pochi dei suoi call l'hanno sollevata;
- la domanda è `escalated` subito, senza giri autore–revisore; G2 resta `needs-human` finché è aperta;
- la persona la chiude **firmando**: `uphold` (la ragione è la risposta, e l'IR va rivisto di conseguenza) oppure `dismiss` con una ragione che comincia con "answered by" (una regola della semantica, una riga del pack, una riga di un file);
- entrambe le decisioni si conservano in `.sherpa/calibration/guesses.yaml`, che serve a tarare il probe.

Lo stesso vale per ciò che i giudici di G2 trovano e **non blocca** (S2-02, 0184): un consiglio per costruzione (fact, coverage, trace), un'evidenza che un programma non ha trovato, un elemento di un file richiesto. Ognuno diventa una **domanda** per una persona durante l'iterazione, `escalated` subito, con il campo `ask {about, proposed}`: `about` è il file a cui appartiene l'elemento (un file richiesto, se l'elemento non è del file in revisione), `proposed` è la risposta che il motore propone (`change` se un programma ha trovato l'evidenza, altrimenti `keep`). Una revisione di G2 pone tutte le sue domande insieme: un livello che *chiede soltanto* non ferma i livelli dopo; nessun packet si mostra finché le domande sono aperte. Il flusso le presenta prima della luce verde (`waiting.act: finding.decide`, una domanda per finding, con giudice, check, elemento, evidenza e `advisoryWhy`). La persona risponde con `finding.decide`:

- **tenere l'IR com'è**: `dismiss` con una ragione che comincia con "answered by";
- **cambiarlo**: `uphold` con ciò che va cambiato. Il flusso torna al reviser e poi a Verify, che **blocca** (`g2/asked-change`) finché il giudice trova ancora la stessa cosa; oltre i tentativi del reviser il flusso aspetta una persona.

Le risposte si conservano in `.sherpa/calibration/findings.yaml`, per la taratura dei giudici.

La **copertura** brief → IR (S2-03, 0185) è chiesta a ogni file feature, domain e port, per ogni requisito del brief che non sia fuori scope. Il giudice nomina anche il **posto**: l'elemento dei file dove il requisito è specificato, o dove dovrebbe esserlo. Una lacuna è la domanda `g2.uncovered:<req>:<elemento>` su quell'elemento (un elemento di un file richiesto la indirizza a quel file); senza posto, su una feature la domanda riguarda la feature, su un domain o un port non c'è domanda (il requisito non chiede nulla a quel file). Due finding con lo stesso ID sono uno solo: **vince quello bloccante**, altrimenti il primo, con il conteggio `merged`. G1 e G3 restano come prima: i loro consigli non diventano domande.

Più in generale, il motore **non prende mai un default al posto di una persona**: una domanda aspetta finché qualcuno risponde o scade (§2.10, inbox). Solo su un file che una policy potrebbe attestare, una domanda scaduta prende il default come *assunzione*, mostrata nel packet.

### 1.5 Nulla si congela o si rilascia senza una persona

- Il freeze di un IR richiede G2 `pass`, e G2 passa solo con la **luce verde** di un flusso che nomina quell'IR e il suo hash (`src/core/gates/g2.ts`, `freeze.ts`). Non c'è freeze fuori da un flusso: `ir.freeze` non esiste più (S2-01).
- Dopo la luce verde girano solo programmi: freeze, generazione, G3 su ogni target, G4. G3 non chiede una persona: i suoi programmi registrano un **verdetto** sul code hash (`.sherpa/verdicts/`), legato alla luce verde. G4 è completo solo con un verdetto G3 per il codice attuale di ogni IR. Un fallimento dopo la luce verde rimanda il flusso all'iterazione; non si riapprova mai sul posto.
- G5 (rilascio) richiede l'approvazione di una persona sul packet del rilascio.
- La **policy** P1–P8 calcola un verdetto a ogni freeze, ma **in shadow**: non decide nulla (§5.8).

### 1.6 I valori della macchina non vanno mai nel repository

- Simulatore, SDK Android, Gradle, profili di firma sono impostazioni con scope `machine` o `person`, salvate in `~/.config/sherpa/` (o `$SHERPA_HOME`), mai in `.sherpa/config.yaml`. Un valore di macchina nella config è rifiutato con `settings/out-of-scope`.
- I **segreti** sono solo **riferimenti** (`keychain:`, `env:`, `file:`), mai valori; arrivano ai tool solo nell'ambiente del processo, mai in argv (`pack/secret-in-argv`), nei log o via RPC.
- L'identità del rilascio (team, app ID, certificato di upload) sta nel **release record** firmato da un owner (`.sherpa/release/<app>/`), non nella config.
- Le chiavi di firma, le radici di fiducia degli approvatori e il comando di notifica stanno nelle impostazioni della persona, fuori dal repository: un edit del repo non può far eseguire un comando né cambiare chi è fidato.

---

## 2. Gli artefatti e dove vivono su disco

### 2.1 Il sample `examples/notes`, albero reale

Il sample è un'app di note (lista, creazione, modifica, archiviazione) con una feature, un port nativo per lo storage e due target. È committato **congelato**, con il codice generato.

```
examples/notes/
├── .sherpa/
│   ├── config.yaml                      # target, provider, modelli e prezzi, ruoli, budget, limiti, rischio
│   ├── briefs/
│   │   ├── notes.brief.yaml             # il brief (G1)
│   │   └── notes.interview.yaml         # la trascrizione dell'intervista (append-only)
│   ├── decisions/notes.yaml             # decision log D-001… (append-only)
│   ├── rules/spec.yaml                  # regole del team TR-1…TR-3
│   ├── strings/notes.csv                # catalogo testi: key,en,it (asset L2)
│   ├── tokens/motion.tokens.json        # token DTCG del profilo motion (asset L2)
│   ├── ir/
│   │   ├── notes.domain.yaml            # domain  0.1.0 frozen
│   │   ├── note-store.port.yaml         # port    0.1.0 frozen (notes.note-store)
│   │   ├── notes.feature.yaml           # feature 0.2.0 frozen
│   │   ├── app.composition.yaml         # composition 0.2.0 frozen (notes.app)
│   │   └── frozen/<id>/<version>.yaml   # copie immutabili: notes.app/0.1.0, 0.2.0; notes.feature/0.1.0, 0.2.0; …
│   ├── tests/<id>/<version>/
│   │   ├── vectors.json                 # oracolo: record calcolati dall'interprete
│   │   ├── walks.json                   # solo feature: 30 cammini casuali (notes.feature/0.2.0)
│   │   └── scenarios.yaml               # solo feature
│   ├── views/*.md                       # viste Markdown degli IR, dependencies.md
│   ├── approvals/                       # G1-notes-…, G2-<ir>-…, G3-<ir>@<target>-… (pre-M6a, non firmate)
│   ├── findings/                        # G1-notes.yaml, G2-<ir>.yaml, G3-<ir>@<target>.yaml
│   ├── reports/                         # eval.yaml, generate-<t>.yaml, trace-<ir>-<t>.yaml,
│   │                                    # parity-notes.app.yaml, impact-<ir>-<v>.yaml
│   ├── evals/baseline.yaml              # baseline G0 (pre-M6a, non firmato)
│   └── packs/ios/, packs/android/       # copie dei pack (sherpa pack install), di proprietà del progetto
├── generated/                           # scritto solo dal motore
│   ├── ios/
│   │   ├── sherpa.lock.json             # lock formato 2, pack ios@0.3.0, 48 file
│   │   ├── Package.swift                # Swift package delle librerie
│   │   ├── Sources/NotesDomain/ NotesNoteStore/ NotesFeature/ NotesApp/
│   │   ├── Tests/NotesDomainTests/ NotesFeatureTests/ NotesAppTests/
│   │   └── App/
│   │       ├── Notes.xcodeproj/         # progetto app generato da template
│   │       ├── Notes/ (Assets.xcassets, en.lproj, it.lproj, …), Info.plist, ExportOptions.plist, Config/*.xcconfig
│   │       └── TestHost/NotesFeatureViewTests/   # ViewTests.swift, views.json, vectors.json (test di view ospitati)
│   └── android/
│       ├── sherpa.lock.json             # 53 file, pack android@0.3.0
│       ├── settings.gradle.kts, build.gradle.kts, gradle.properties, .editorconfig
│       ├── notes-domain/ notes-note-store/ notes-feature/ notes-app/   # moduli Gradle
│       └── app/                         # build dell'app (manifest, MainActivity, risorse, release.properties)
├── native/                              # scritto da persone (moduli del port)
│   ├── ios/NoteStore/ (Package.swift, Sources/NoteStore/JSONFileNoteStore.swift, Factory.swift, Tests/ContractTests.swift)
│   └── android/notestore/ (build.gradle.kts, src/main/kotlin/notestore/JsonFileNoteStore.kt, Factory.kt, src/test/…/ContractTest.kt)
└── fixtures/
    ├── interview.yaml                   # le risposte dello sviluppatore, in ordine
    └── recording.yaml                   # risposte registrate dei modelli (SHERPA_RECORDING)
```

Il sample **non ha** ancora: `approvers/`, `ratified.yaml`, `ir/operations/`, `changes/`, `calibration/`, `policy/`, `units/`, `release/`, `conventions.yaml`, `questions/`, `runs/`, `cache/`. Esistono tutti nelle copie in cui si lavora (§11).

### 2.2 La cartella `.sherpa/` e la sua config

Mappa completa di ciò che il motore legge e scrive (da `src/core/store.ts` e moduli collegati):

| Percorso | Contenuto | Chi lo scrive |
|---|---|---|
| `config.yaml` | configurazione del progetto | persone (e `target link --per-project` per i campi `project`) |
| `briefs/<id>.brief.yaml` | il brief | motore (brief writer + merge) |
| `briefs/<id>.interview.yaml`, `briefs/<id>.<n>.interview.yaml` | trascrizioni, catena | motore |
| `decisions/<log>.yaml` | decision log, append-only, voci firmate | motore |
| `rules/*.yaml` | regole del team (`spec`/`code`) | persone |
| `conventions.yaml` | convenzioni `C-nnn` nate da risposte firmate | motore |
| `ir/*.yaml` | file IR (draft o frozen) | solo motore |
| `ir/frozen/<id>/<version>.yaml` | copie congelate | motore |
| `ir/operations/<file>.jsonl` | registro delle operazioni | motore |
| `tests/<id>/<version>/{vectors,walks}.json`, `scenarios.yaml` | oracoli | motore |
| `views/<file>.md` | viste Markdown | motore (`ir view`) |
| `sources/` | snapshot delle citazioni | motore |
| `questions/<ir>.yaml` | domande del reviser su un IR | motore |
| `findings/<gate>-<artifact>.yaml` | finding di G1/G2/G3/G5 | motore |
| `approvals/<id>.yaml` | record di approvazione firmati | motore |
| `approvers/NNNN.yaml` | file degli approvatori, catena firmata | `approvers sign` |
| `ratified.yaml` | ratifica di approvazioni e baseline non firmati | `approvers simulate` (solo copie) |
| `policy/<ir>-<v>.yaml`, `policy/g3/<ir>@<t>-<code12>.yaml` | verdetti della policy, in shadow | motore |
| `calibration/guesses.yaml` | decisioni sui guess del probe | motore |
| `calibration/findings.yaml` | risposte di una persona sui finding dei giudici di G2 che non bloccano (S2-02) | motore |
| `mutants/<id>.yaml` | mutanti dichiarati equivalenti | motore |
| `changes/CH-n.yaml`, `changes/CH-n/` | record di sessione dei flussi | motore |
| `units/<target>.yaml`, `units/<target>/files/…`, `units/<target>/proposals/`, `units/ladder.jsonl` | codice scritto da persone, record firmati | motore (`hand.*`) |
| `release/<app>/NNNN.yaml` | release record, catena firmata | `target link`, `release cut` |
| `evals/baseline.yaml`, `evals/cases/`, `evals/canary/<stamp>.yaml` | G0 | motore |
| `reports/…` | report (eval, generate, trace, parity, impact, cold-proof, e1) | motore |
| `packs/<target>/` | pack installati | `pack install` |
| `profiles/<id>/` | profili del progetto | persone |
| `runs/<run>.jsonl` | run log (ogni chiamata, costo, gate, generazione) | motore |
| `cache/calls/`, `cache/units/`, `cache/slices/`, `cache/previous/`, `cache/build/<target>` | cache | motore |

`strings/` e `tokens/` non sono cartelle del motore: sono percorsi di asset nominati dall'IR.

**La config del sample** (`examples/notes/.sherpa/config.yaml`, estratto):

```yaml
sherpa: "0.1"
targets: [ios, android]
viewTests: true
provider: claude-code
models:
  claude-opus-5-5: {inputPerMTok: 4, outputPerMTok: 20, cacheReadPerMTok: 0.2, cacheWritePerMTok: 5}
  claude-haiku-5-5: {inputPerMTok: 0.1, outputPerMTok: 0.5, …}
roles:
  interviewer: {model: claude-opus-5-5, maxTokens: 8000, effort: medium}
  irWriter: {model: claude-opus-5-5, maxTokens: 48000, effort: high}
  verifier: {model: claude-haiku-5-5, maxTokens: 2000, effort: low}
  implementerProxy: {model: claude-haiku-5-5, maxTokens: 8000, effort: medium}
  implementer: {model: claude-haiku-5-5, maxTokens: 16000, effort: medium}
  escalationImplementer: {model: claude-sonnet-5-5, maxTokens: 16000, effort: medium}
  highRiskReviewer: {model: claude-fable-5-2, maxTokens: 8000, effort: high}
  irReviser: {model: claude-opus-5-5, maxTokens: 16000, effort: high}
  scenarioWriter: {model: claude-opus-5-5, maxTokens: 16000, effort: high}
  diffReader: {model: claude-sonnet-5-5, maxTokens: 8000, effort: medium}
budgets: {run: 5, ir: 2, gate: 1.5}
limits: {implementerContextTokens: 40000, writerAttempts: 3, findingRounds: 2, providerRetries: 3,
         interviewQuestions: 20, implementerAttempts: 3, escalationAttempts: 2, implementerTurns: 30}
risk:
  high: [authentication, payments, personal-data, offline-sync, concurrency, native-port]
```

Chiavi della config (`schemas/config.schema.json`):

| Chiave | Significato |
|---|---|
| `targets` | i target del progetto, come li nominano i pack |
| `provider`, `providers.<name>` | adapter di default e impostazioni per adapter (§4.3) |
| `models.<id>` | gli unici ID modello ammessi, con i prezzi per milione di token |
| `roles.<role>` | `model`, `effort` (`low`, `medium`, `high`, `xhigh`, `max`), opzionali `maxTokens` (senza, lo dà l'effort: 4000, 8000, 32000, 64000, 64000), `provider`, `timeoutMs`; per un ruolo giudice `samples` (N chiamate indipendenti per controllo, etichette `#s1…#sN`, ognuna nella cache) e `aggregate` (`any`, `majority`, `k-of-n` con `k`) che le riduce a un esame solo per ID del finding (S0-05, decisione 0177). Con `samples` assente la chiamata è quella di prima, byte per byte |
| `budgets` | `run`, `ir`, `gate` (pausa, exit 4); `change` con `soft`, `hard`, `softHighRisk`, `hardHighRisk` (exit 3) |
| `limits` | `implementerContextTokens`, `writerAttempts`, `findingRounds` (2), `providerRetries` (3), `interviewQuestions` (20), `interviewReadBack` (≥2, assente = nessun read-back), `implementerAttempts` (3), `escalationAttempts` (2), `implementerTurns` (30), `mutationScore` (0.8), `g2Reviews` (3), `reviserQuestions` (8), `questionDays` (3), `changeWaitDays` (10), `changeRounds` (3), `changeQuestions` (8), `personUnits` (2) |
| `risk.high` | le classi che rendono un IR ad alto rischio |
| `viewTests` | `true` o lista di target; genera i test di view |
| `settings.<target>.<field>` | solo valori di scope `project` |
| `delivery.<target>` | `app` (default) o `library` (M17) |
| `release.online` | `advisory` (default) o `required` per i controlli online di G5 |
| `adapters` | deprecato (M16), letto per una versione con warning `config/adapters-deprecated` |

### 2.3 Il brief e le trascrizioni dell'intervista

Il **brief** è il documento d'intento, scritto dal motore a partire dalla trascrizione e confermato da una persona a G1. Ogni affermazione cita i turni dello sviluppatore su cui si basa (`turns`). Sezioni (`schemas/brief.schema.json`): `domain` (summary, terms), `expectedResult` (`R-n`), `guardrails` (`G-n`, con criterio misurabile), `outOfScope` (`X-n`), `nonFunctional` (`N-n`), `openQuestions` (`Q-n`, con owner, `closesAt` G1–G4, default), opzionale `delivery` (`{target, form: app|library, turns}`, M17).

Estratto reale (`examples/notes/.sherpa/briefs/notes.brief.yaml`):

```yaml
interview:
  path: .sherpa/briefs/notes.interview.yaml
  hash: sha256:68e2761a…
expectedResult:
  - id: R-1
    statement: The user sees the list of their notes. The list shows only saved notes.
    turns: [3]
guardrails:
  - id: G-1
    statement: The title has at most 120 characters.
    criterion: {metric: title length, operator: <=, value: 120, unit: characters}
    turns: [5]
openQuestions:
  - id: Q-1
    question: Can archived notes be looked at somewhere later?
    owner: the product owner
    closesAt: G4
    default: No, archived notes are not shown anywhere.
    turns: [17]
```

La **trascrizione** è append-only:

```yaml
kind: interview
id: notes
turns:
  - {n: 1, by: developer, text: I want a small notes feature for our app. People keep short text notes on the device.}
  - {n: 2, by: interviewer, text: What can a user do with a note, from start to finish, and where does the app start?}
  - …
```

**La catena incrementale (0172).** Un brief per app; le trascrizioni formano una catena. Una nuova feature di un'app esistente apre una trascrizione propria, `<brief>.<n>.interview.yaml` (la prima incrementale è `.2`), i cui turni continuano la numerazione dell'ultima (`from`). Il brief elenca le trascrizioni successive in `interviews: [{path, hash}]`, accanto a `interview` (la prima). `loadBrief` controlla l'hash di ogni anello (`brief/interview-hash`). Ogni voce aggiunta o cambiata nomina la trascrizione da cui viene (`interview: <brief>.<n>`). Le regole di fusione sono in §6.3.

Controlli del brief (`src/core/spec/brief.ts`): schema, `brief/id`, `brief/interview`, `brief/interview-hash`, `brief/ids`, `brief/turn`, `brief/about`; a G1 anche `brief/delivery`, `delivery/unsupported`, `question/overdue`.

### 2.4 I file IR

Quattro tipi (`kind`), ognuno con un'intestazione comune (§3.1):

| Kind | Che cosa | Nel sample |
|---|---|---|
| `domain` | concetti di business condivisi: entità, value, enum, invarianti, macchine a stati di dominio, errori, eventi. Nessuno schermo, nessun port, nessuna piattaforma | `notes.domain` |
| `port` | una capacità che una feature chiede alla piattaforma (L4): operazioni con contratto, errori, macchina degli stati del port, capacità e dati usati. Il motore genera interfaccia, fake e test di contratto; un modulo scritto da persone in `native/<target>/` la implementa | `notes.note-store` |
| `feature` | una feature verticale: use case, errori con gestione, schermi (view-state, macchina totale, vista semantica), navigazione, catalogo testi, scenari, requisiti non funzionali, zone di discrezione, hook neutri | `notes.feature` |
| `composition` | il guscio dell'app: quali feature, dove parte, quale modulo nativo implementa ogni port, come le feature si raggiungono. Niente è cablato implicitamente | `notes.app` |

**ID e versioni.** Ogni file ha un `id` (segmenti minuscoli separati da punti: `notes.note-store`) e una `version` semver. Il nome del file su disco è libero (`note-store.port.yaml`). Il livello di una nuova versione è verificato da programma (`src/core/ir/version.ts`):

- **patch**: non cambia alcun comportamento; i vettori devono essere identici a quelli della versione precedente (`version/patch`);
- **minor**: conserva tutto ciò che la versione precedente forniva (`provides`); può aggiungere;
- **major**: cambia o toglie qualcosa di fornito.

`sherpa ir bump <ir> patch|minor|major` apre la versione successiva di un file congelato come draft, con un **impact report** (`.sherpa/reports/impact-<ir>-<v>.yaml`) che dice cosa fare dei file dipendenti.

**Stati draft e frozen.** `status: draft | frozen`. Al freeze il motore scrive `frozen: {hash, approval, at}`, la copia immutabile in `ir/frozen/<id>/<version>.yaml`, gli oracoli, `scenarios.yaml`, il verdetto della policy e le viste. Un file congelato non cambia mai; una modifica passa da `ir bump`.

**Snapshot di `requires`.** Una dipendenza è `{ir, version (range), as (alias), uses, snapshot}`. Lo `snapshot` è **copiato dal motore** dalla versione congelata del provider (versione, hash, firma degli elementi usati) e controllato dal linker; un modello non lo scrive mai. Esempio dal sample:

```yaml
requires:
  - ir: notes.note-store
    version: ^0.1.0
    as: store
    uses: [list, save, Unavailable]
    snapshot:
      version: 0.1.0
      hash: sha256:d5aba358…
      elements:
        - id: list
          kind: operation
          signature: {id: list, input: [], output: list<domain.Note>, errors: [Unavailable], …}
```

**Scenari e vettori.** Gli scenari stanno nella feature (§3.4); li scrive solo lo `scenarioWriter`. Al freeze diventano **vettori**: dopo ogni passo l'interprete registra schermo, stato, view-state, valori derivati, nodi visibili, chiamate ai port e stack di navigazione. Estratto di `tests/notes.feature/0.2.0/vectors.json`:

```json
{
  "oracle": "1.0.0", "ir": "notes.feature", "version": "0.2.0", "irHash": "sha256:6644de44…",
  "scenarios": [{
    "id": "listShowsSavedNotes",
    "records": [{
      "step": 0, "action": {"kind": "start", "screen": "NoteList", "params": {}},
      "stack": ["NoteList"], "screen": "NoteList", "state": "loaded",
      "viewState": {"notes": [{"id": "n1", "title": "Milk", "body": "", "status": "saved"}], "failure": ""},
      "derived": {"isEmpty": false, "isBusy": false},
      "visible": ["noteRows", "openNote", "archiveRow", "addNote"],
      "calls": [{"operation": "store.list", "args": {}, "returns": [ … ]}]
    }]
  }]
}
```

`walks.json` (solo feature) contiene 30 cammini casuali (`walk01`…), al più 12 eventi ciascuno, con un seed derivato dall'hash del contenuto dell'IR; le risposte dei port sono scelte tra gli esiti dichiarati nel contratto. Ogni cammino diventa un test in più nella suite degli scenari, senza cambiare i template dei pack.

### 2.5 I token

I token di design sono asset **L2** in formato DTCG (`tokens/motion.tokens.json`), letti dal profilo `motion` (§3.6). Estratto:

```json
{"motion": {"transition": {"$type": "transition",
  "listToEdit": {"$description": "The move from the list of notes to the editor.",
    "$value": {"duration": {"value": 300, "unit": "ms"}, "delay": {"value": 0, "unit": "ms"},
               "timingFunction": [0.2, 0, 0, 1]}}}}}
```

Ogni pack li abbassa in costanti native (unit `lowering-motion-tokens`: `MotionTokens.swift`, `MotionTokens.kt`). Una modifica a mano del solo valore di un token nel codice generato è riconosciuta dal **token rung** del flusso B (§6.4) e riportata nel file dei token; oggi solo i token di motion hanno un'unit di lowering, quindi solo loro.

Gli altri asset dichiarabili: `rive`, `lottie`, `dtcg`, `strings` (il catalogo testi CSV, una colonna per lingua), `vector`, `png` (icone, M16). Ogni asset ha `path`, `format`, `formatVersion` e `hash`, controllato (`asset/hash`, `asset/missing`).

### 2.6 `generated/` per target: progetti nativi completi

Il motore scrive progetti che si aprono e compilano così come sono:

- **iOS**: un Swift package per le librerie (`Package.swift`, `Sources/<Module>/`, `Tests/<Module>Tests/`) e, da M16, il **progetto dell'app** `App/<Product>.xcodeproj` con entry, `Info.plist`, entitlement, `PrivacyInfo.xcprivacy`, asset, xcconfig, `ExportOptions.plist` e il **test host** dei test di view (`App/TestHost/<Module>ViewTests/`).
- **Android**: un modulo Gradle per IR (`notes-domain/`, `notes-note-store/`, `notes-feature/`, `notes-app/`), e la build dell'app `app/` (manifest derivato, `MainActivity`, risorse per lingua, icone adattive, R8, `release.properties`).
- I moduli scritti da persone (`native/<target>/…`) e i corpi degli hook (`native/<target>/hooks/`) sono inclusi nella build dell'app.

```sh
xcodebuild build -project examples/notes/generated/ios/App/Notes.xcodeproj -scheme Notes -configuration Debug \
  -destination "generic/platform=iOS Simulator" CODE_SIGNING_ALLOWED=NO
(cd examples/notes/generated/android/app && ANDROID_HOME=~/Library/Android/sdk gradle assembleDebug)
```

Ogni file sorgente inizia con un header che il motore riconosce (ed esclude dagli hash):

```swift
// Generated by sherpa. Do not edit: change the IR. ir notes.domain@0.1.0 unit machine/NoteLifecycle input 073fea7ec2fe pack ios@0.3.0
```

### 2.7 Lock e unit

Ogni albero generato ha `sherpa.lock.json` (formato 2): `{format: 2, target, pack: "<target>@<version>", files: {<path>: entry}}`. Una **unit** è un file, prodotto da un template, da dati o da un modello (§7.1). Voce reale di una unit scritta da un modello:

```json
"Sources/NotesDomain/NoteInvariants.swift": {
  "unit": "notes.domain/invariants/Note", "ir": "notes.domain", "version": "0.1.0", "writer": "model",
  "input": "sha256:121744f7…", "validatedUnder": "sha256:10bd309a…",
  "inputs": "sha256:e22e7f8a…", "process": "sha256:469b676f…",
  "content": "sha256:1206a526…", "model": "claude-haiku-5-5"
}
```

Campi: `unit`, `ir`, `version`, `writer` (`template|data|model`), `input` (la chiave con cui i byte sono stati generati; `"stub"` per uno stub), `validatedUnder` (la chiave sotto cui i controlli sono passati l'ultima volta), `inputs`/`process` (le due metà della chiave, solo unit di modello), `content` (hash del corpo senza header), `model`, e per il codice di persone `origin: "person"` e `rung` (`seed|unit`); più la provenienza `effort`, `provider`, `promptHash`, che non entra in nessuna chiave. Nel sample le unit di modello hanno `input ≠ validatedUnder`: sono state rivalidate dopo un cambio del solo processo.

Il codice scritto da persone e conservato (scala di §6.5) ha record firmati in `.sherpa/units/<target>.yaml`, con una copia canonica in `.sherpa/units/<target>/files/<path>`, le proposte di escalation in `.sherpa/units/<target>/proposals/` e il registro dei gradini in `ladder.jsonl`.

### 2.8 Approvazioni, firme, approvatori

Non ci sono ruoli (0178, P-C): ogni persona del progetto può dare ogni atto, e la review di git giudica chi ha fatto cosa. Un progetto dice in `.sherpa/config.yaml` se firma gli atti delle persone (0179): `signing: none` (il default) o `signing: ssh`.

- **Record di approvazione** (`.sherpa/approvals/`): due soli tipi (0183). La **luce verde** di un flusso, `GL-<CH-n>-<n>.yaml`: `{id, gate: GL, artifact: CH-n, artifactHash, packetHash, by, at, packet, irs: [{ir, version, hash}], targets, brief?: {id, hash}, decisions?}`. L'**approvazione del rilascio**, `G5-<artifact>-<12 hex del packet>.yaml`. In più `author` con `signing: none` o `signer`, `signature` e `keySource` con `signing: ssh`. Il packet è legato dal suo hash: qualsiasi cambio di ciò che nomina (hash di un IR, hash del rilascio) o del packet annulla l'approvazione.
- **Verdetti G3** (`.sherpa/verdicts/G3-<IR>@<target>-<12 hex del codice>.yaml`): `{id, gate: G3, artifact, codeHash, packetHash, greenLight, change, at}`, scritti dal motore quando i programmi di G3 passano su quel codice dopo una luce verde. Non sono atti di una persona.
- **Conferme**: la conferma del brief a G1 sta nel record del flusso (`confirmed.brief`: `{id, hash, packet, by, at}`, firmata come una risposta); la conferma degli scenari di un giro è la sua `behavior`.
- **`signing: none`.** Un atto (luce verde, approvazione del rilascio, risposta, conferma del brief o degli scenari, decisione, decisione su un exception packet, atti sul codice a mano, baseline G0) è un record: chi l'ha dato secondo git (`git var GIT_AUTHOR_IDENT`: `by` è il nome, `author` è `nome <email>`), quando, e l'hash del packet mostrato. Non servono chiavi né file degli approvatori; una chiave data non è usata. Senza identità git l'atto è rifiutato (`act/no-author`).
- **`signing: ssh`.** Ogni atto è firmato con la chiave SSH della persona, verificata sul file degli approvatori fidato. La chiave è `--key <file>` (chiave privata, o pubblica di una chiave tenuta da `ssh-agent`) o `key` delle impostazioni, **mai** `~/.ssh/id_ed25519` preso da sé: senza chiave l'atto è rifiutato con exit 5 (`signing/no-key`), e il messaggio nomina l'impostazione. `keySource` dice da dove veniva la chiave (`given` o `settings`). È firmato il JSON canonico di `{gate, artifact, artifactHash, packetHash, by, at}`.
- **File degli approvatori** (`.sherpa/approvers/0001.yaml`, `0002.yaml`, …; serve solo con `ssh`): `{version, previous (sha256 del file precedente | null), people: [{id, name, key}], signedBy, signature}`. La versione 1 è firmata da una persona che elenca lei stessa; la versione N da una persona della N-1. I `roles` di un file scritto prima di 0178 sono letti e ignorati.
- **Radice di fiducia.** Lo sha256 della versione 1 deve stare in `trustedRoots` nelle impostazioni della persona (`~/.config/sherpa/settings.yaml`, o `SHERPA_TRUSTED_ROOTS`), mai nel repository (`sherpa approvers trust`). Con `ssh`, qualsiasi problema nella catena significa che nessuno può approvare.
- **Namespace di firma**: approval, approvers, ratification, baseline, answer, release (`src/core/signing.ts:16`). La catena degli approvatori, la ratifica e il release record restano catene firmate in entrambi i modi.
- **Ratifica**: le approvazioni e il baseline G0 non firmati (quelli del sample) contano in un progetto `ssh` solo se ratificati, per hash del loro testo, in `.sherpa/ratified.yaml`; con `none` ogni record conta. La ratifica si dà solo con `approvers simulate` su una copia: il comando `approvals ratify` non esiste più (S2-01).
- **Simulazione** (`sherpa approvers simulate`): su una copia senza file degli approvatori, mette `signing: ssh` e crea un firmatario usa-e-getta `simulated-owner`, firma, si fida e ratifica. Solo per lavoro su copie; mai su un progetto reale.
- **Una connessione non locale** al server non può dare atti (`-32004`): con `none` registrerebbe l'autore git della macchina del server. `rpc.hello` dice il modo del progetto in `capabilities.signing` e se la connessione può agire in `capabilities.acts`.

### 2.9 Release record, run log, report, eval, calibrazione, change

- **Release record** (`.sherpa/release/<composition>/NNNN.yaml`): catena firmata da una persona del file degli approvatori; ogni versione contiene lo stato intero (§8.3).
- **Run log** (`.sherpa/runs/<run>.jsonl`): una riga per evento (chiamata a modello con token, costo, `cached`, `answeredBy`; retry; stop; gate con `durationMs`; generazione; passi di un flusso). `--run <id>` raggruppa i comandi di una stessa esecuzione (i flussi usano `CH-n`) e ne somma la spesa.
- **Report** (`.sherpa/reports/`): `eval.yaml`; `generate-<target>.yaml` (stato di ogni unit, riparazioni); `trace-<ir>-<target>.yaml` (tracciabilità elementi → test, scritto a G3); `parity-<composition>.yaml` (G4); `impact-<ir>-<v>.yaml` (`ir bump`); `cold-proof-<target>.yaml`; `e1.yaml` ed `e1.md`.
- **Eval** (`.sherpa/evals/`): `baseline.yaml` firmato, `cases/` del progetto, `canary/<stamp>.yaml`.
- **Calibrazione** (`.sherpa/calibration/guesses.yaml`): ogni guess deciso, con `{finding, gate, ir, element, question, calls, decision: answered|dismissed, reason, log, entry, by, artifactHash, at}`.
- **Change** (`.sherpa/changes/CH-n.yaml` e `CH-n/`): il record di sessione di ogni flusso (§6.8). La cartella contiene `diff.patch`, `start.patch` (solo con worktree), `voided/` (approvazioni annullate quando il flusso resta indietro), `measures.yaml` (misure di E1 aggiunte a mano).

### 2.10 Domande, decisioni, convenzioni, inbox

- **Decision log** (`decisions/<log>.yaml`): append-only; una voce non si modifica, si supera (`supersedes`). Ha un lato (`side: spec|code`) e, per il lato code, gli elementi che tocca (`touches`): gli autori dell'IR leggono una voce `code` solo se nomina gli elementi che tocca. `sherpa decision add` aggiunge una voce di una persona (firmata con `signing: ssh`).
- **Domande aperte**: quelle del brief (`Q-n`, nascono all'approvazione G1) e quelle del reviser su un IR (`.sherpa/questions/<ir>.yaml`). Scadenza: `limits.questionDays` giorni lavorativi (default 3), poi la domanda è delegata a ogni persona del file degli approvatori; dopo `limits.changeWaitDays` (default 10) senza risposta il soggetto è **parked** fino a `inbox reopen` (firmato). Una domanda del reviser scaduta, su un file che una policy potrebbe attestare, prende il default come **assunzione**; su un file major, high-risk o L4 continua ad aspettare. Una domanda del brief non prende mai il default per il tempo.
- Finché un IR ha una domanda aperta del reviser, `ir revise`, `scenario propose` e la luce verde di un flusso su di esso escono con 3.
- `sherpa question close <brief|IR> <id> [--answer <text>] [--convention <text>] [--key]` (RPC `question.close {brief, question, answer?, convention?, key?}`: `brief` è il brief o l'IR, `question` l'ID della domanda) chiude una domanda con una risposta della persona (firmata con `signing: ssh`), o il suo default. Con `--convention <text>` (solo domande del brief) il testo dato diventa una voce `C-nnn` di `.sherpa/conventions.yaml`, che writer, reviser e scenario writer leggono (non l'implementer né il probe). L'hash delle convenzioni è registrato nel log delle operazioni.
- `sherpa inbox list` mostra ciò che aspetta ogni persona; `sherpa inbox notify` esegue `notify.command` delle impostazioni della persona (mai da un file del repo) una volta per domanda nata, scaduta o parcheggiata, con le variabili `SHERPA_EVENT`, `SHERPA_SUBJECT`, `SHERPA_QUESTION`, `SHERPA_TEXT`.

---

## 3. L'IR in profondità

Il riferimento campo per campo è `docs/ir-reference.md`, generato dagli schemi `schemas/ir/*.schema.json`. Qui c'è la struttura essenziale con estratti reali, le regole di lettura e i controlli.

### 3.1 Elementi comuni e intestazione

Ogni **elemento** ha `id` (stabile, `^[A-Za-z][A-Za-z0-9]*$`, mai riusato per un altro significato), `title`, `description` (una riga), opzionali `rationale` (l'unico altro posto per la prosa), `origin` e `annotations`.

`origin.type` dice da dove viene un elemento, ed è anche il tipo di asserzione che fa: `decision` (una voce del decision log, `ref: D-n`), `rule` (una regola del team), `documentation` (un fatto con citazione, snapshot in `.sherpa/sources/`), `inference` (con `premises`), `assumption` (non verificata, approvata o respinta da una persona a G2). Un elemento senza `origin` eredita quella dell'elemento che lo contiene.

**Intestazione di ogni file:**

| Campo | Note |
|---|---|
| `sherpa` | versione del formato: `"0.1"` o `"0.2"` (0.2 aggiunge solo campi opzionali; un file nuovo si scrive in 0.2; il sample è in 0.1) |
| `kind`, `id`, `version`, `status` | `status: draft \| frozen` |
| `title`, `description`, `rationale?`, `origin` | |
| `log` | il decision log a cui puntano le origini `decision` |
| `provides` | elementi esposti: `{element, kind}` con kind `type`, `error`, `event`, `stateMachine`, `operation`, `useCase`, `screen`, `entry`, `exit` |
| `requires` | dipendenze con snapshot (§2.4) |
| `profiles` | profili L1 usati, `{id, version}` |
| `assets` | asset L2 |
| `variances` | differenze di comportamento dichiarate tra target (la parità di G4 ne tiene conto) |
| `ladder` | perché un elemento sta sotto L0: per ogni gradino superiore scartato, una ragione |
| `risk` | `{level: low\|medium\|high, reasons}` |
| `citations`, `assumptions` | |
| `frozen` | scritto dal motore al freeze |

**La scala (ladder).** Un elemento sta a **L0** (core IR: comportamento puro) se può. Altrimenti sale: **L1** profilo (un'annotazione che non cambia il comportamento, es. `motion`), **L2** asset (token, catalogo testi, icone), **L3** mark per target (scelgono *come*, mai *cosa*; validati dallo schema del pack, `ladder/mark`), **L4** port (codice nativo scritto da persone). Il port del sample dichiara perché ha rifiutato L0–L3:

```yaml
ladder:
  - element: NoteStore
    rung: L4
    decision: D-004
    rejected:
      - {rung: L0, reason: The core IR describes behavior and performs no input or output.}
      - {rung: L1, reason: No profile for local storage exists and one feature does not justify one.}
      - {rung: L2, reason: Storage is not an asset authored in a tool.}
      - {rung: L3, reason: A mark chooses how a declared behavior is realized and cannot add one.}
```

**Tipi** (`typeRef`): `string`, `int` (64 bit), `double`, `bool`, `bytes`, `timestamp`, `duration`, un tipo nominato (`Note`, `domain.Note`), `list<T>`, `map<K, V>`. `timestamp` (RFC 3339 UTC, al più millisecondi), `duration` (`"90s"`) e `bytes` (base64) hanno una sola forma JSON ovunque; i pack portano un piccolo runtime (`Timestamp`, `TimeSpan`, `Bytes`) solo quando un IR li usa (`when: usesWire`).

### 3.2 Domain

Tipi (`entity` con `identity`, `value`, `enum`), invarianti in CEL, macchine a stati di dominio su un campo, errori, eventi. Estratto da `notes.domain.yaml`:

```yaml
types:
  - id: Note
    kind: entity
    identity: id
    fields:
      - {id: id, type: string, title: ID, description: Given by the store at the first save; empty for a draft.}
      - {id: title, type: string, title: Title, description: The line that names the note in the list.}
      - {id: status, type: NoteStatus, title: Status, description: The state of the note in NoteLifecycle.}
    invariants:
      - {id: titleNotBlank, expr: note.title.matches("\\S"), …}
      - {id: titleLength, expr: size(note.title) <= 120, …}
stateMachines:
  - id: NoteLifecycle
    subject: {type: Note, field: status}
    initial: draft
    states: [{id: draft}, {id: saved}, {id: archived, terminal: true}]
    events: [{id: save}, {id: archive}]
    transitions:
      - {id: firstSave, from: draft, event: save, to: saved}
      - {id: saveAgain, from: saved, event: save, to: saved}
      - {id: putAway, from: saved, event: archive, to: archived}
    ignored:
      - {states: [draft], events: [archive], rationale: A draft was never stored, so there is nothing to archive.}
errors:
  - {id: InvalidNote, fields: [{id: invariant, type: string}], …}
```

Una macchina è **totale**: transizioni e coppie `ignored` coprono ogni coppia (stato non terminale, evento) (`machine/total`). Le transizioni con lo stesso stato ed evento si provano in ordine; l'ultima di un gruppo non ha guard (`machine/guard-group`).

### 3.3 Port

Operazioni con `input`, `output`, `errors`, `preconditions`, `postconditions`, `timing` (`{mode: suspending, timeoutMs, onTimeout}`), `threading` (`{call, completion}`), `default` (port opzionali); errori; eventi spinti; `stateMachine` (gli eventi sono le operazioni: una transizione dice in quali stati un'operazione si può chiamare); `owner` (chi possiede i moduli); `approval` (ogni port richiede un'approvazione umana a G2); `implementations` (un modulo per target: `native/ios/NoteStore`, `native/android/notestore`); da M16 `capabilities` e `data`.

```yaml
operations:
  - id: save
    description: Stores a note. A note with an empty ID is new and gets one; otherwise the stored note with that ID is replaced.
    input: [{id: note, type: domain.Note, …}]
    output: domain.Note
    errors: [Unavailable]
    preconditions:  [{id: notDraft, expr: note.status != "draft", …}]
    postconditions:
      - {id: hasId, expr: result.id != "", …}
      - {id: keepsId, expr: note.id == "" || result.id == note.id, …}
      - {id: sameContent, expr: result.title == note.title && result.body == note.body && result.status == note.status, …}
    timing: {mode: suspending, timeoutMs: 5000, onTimeout: Unavailable}
    threading: {call: any, completion: caller}
```

- **Port opzionale** (`optional: true`, M14): ogni operazione con un risultato dichiara un `default` (una costante, o un errore dichiarato), verificato contro il contratto (`port/optional-default`). Un target può non avere il modulo: il pack genera `Default<Port>`, e G3 esegue i casi di contratto sulle risposte del default (`contract/default`).
- **Capacità e dati (M16)**: `capabilities: [{capability, purpose: {<lingua>: testo}, required?}]` da una lista chiusa e neutra (`motion`, `location`, `camera`, `microphone`, `photos`, `contacts`, `calendar`, `health`, `notifications`, `network`, `local-network`, `bluetooth`, `biometrics`, `speech`, `background.fetch`, `background.processing`, `background.location`, `background.audio`, `background.after-restart`); `data: [{kind, leaves, linked, tracking}]`. I pack ne derivano permessi, testi d'uso e dichiarazioni di privacy; G3 rifiuta un modulo che usa una capacità non dichiarata (`capability/undeclared`).

### 3.4 Feature

Use case, errori, schermi, navigazione, testi, scenari, requisiti non funzionali, discrezione, hook.

**Use case**: input, output, errori possibili, pre/postcondizioni, e passi; ogni passo ha esattamente uno tra `check`, `let`, `call`, `apply`, `return`.

```yaml
  - id: createNote
    input: [{id: title, type: string}, {id: body, type: string}]
    output: domain.Note
    errors: [ValidationFailed, NotEditable, StorageFailed]
    steps:
      - {id: draftIt, let: {name: draft, type: domain.Note, value: '{"id": "", "title": title, "body": body, "status": "draft"}'}}
      - {id: validateDraft, check: {value: draft, type: domain.Note, else: ValidationFailed}}
      - {id: markSaved, apply: {machine: domain.NoteLifecycle, event: save, to: draft, as: toStore, else: NotEditable}}
      - {id: storeIt, call: {operation: store.save, with: {note: toStore}, as: stored, errors: {Unavailable: StorageFailed}}}
      - {id: giveStored, return: stored}
```

**Errori della feature**: ognuno ha una `handling` (`correct`, `retry`, `acknowledge`) e un `outcome` (`{surface: field|notice|blocking, message: <chiave testo>}`).

**Schermo**: `params`, `viewState` (`fields` con `initial`, `derived` con `expr`, una macchina totale con `entry` effects), `view` (nodi semantici in ordine di lettura).

```yaml
      states:
        - id: loading
          entry: [{run: listNotes, onSuccess: notesLoaded, onFailure: loadFailed}]
      transitions:
        - id: startArchive
          from: loaded
          event: archiveTapped
          to: archiving
          assign: {failure: '""'}
          effects: [{run: archiveNote, with: {note: note}, onSuccess: noteArchived, onFailure: archiveFailed}]
    view:
      title: listTitle
      nodes:
        - {id: busy, kind: progress, visibleWhen: isBusy, accessibility: {label: loading}}
        - id: loadError
          kind: message
          severity: error
          text: loadFailed
          visibleWhen: state == "failed"
          accessibility: {announce: true}
          children:
            - {id: retry, kind: action, role: primary, text: retry, send: {event: retryTapped}}
```

Nodi: `text`, `input` (con `lines: single|multiple`, `error`), `action` (con `role: primary|secondary|destructive|navigation`), `list` (con `items: {in, as, key}`), `group`, `progress`, `message` (con `severity`); attributi `visibleWhen`, `enabledWhen`, `send`, `accessibility: {label, labelArgs, hint, announce}`. Un'azione o un input la cui etichetta non è il testo visibile deve avere un `accessibility.label`.

**Navigazione**: `entries`, `routes` (`push` o `back`, `params`, `onArrive`), `exits`. Le route del sample portano l'annotazione del profilo motion:

```yaml
    - id: newNote
      from: NoteList
      to: NoteEdit
      kind: push
      params: {note: '{"id": "", "title": "", "body": "", "status": "draft"}'}
      annotations: {profiles: {motion: {transition: motion.transition.listToEdit}}}
```

**Testi**: `strings: {language, catalog, keys}`; la vista si riferisce a un testo per chiave, le parole stanno nel catalogo (`strings/notes.csv`, colonne `key,en,it`). La regola del team TR-1 del sample lo impone ("No element of a view holds the text itself").

**Scenari**: `covers` (use case ed errori esercitati), `start` (un'entry o uno schermo con parametri), `ports` (le risposte dei fake, nell'ordine delle chiamate, su tutte le operazioni: una chiamata senza risposta o una risposta mai usata fa fallire lo scenario), `steps` (alternano `send` ed `expect` con `screen`, `state`, `where` in CEL, `visible`, `hidden`). Al freeze ricevono `lock` (hash dello scenario come la persona l'ha approvato); una versione successiva non può cambiarlo né toglierlo (`scenario/locked`).

```yaml
  - id: loadFailsThenRetry
    covers: [listNotes, LoadFailed]
    start: {entry: main}
    ports:
      - {operation: store.list, fails: Unavailable}
      - {operation: store.list, returns: "[]"}
    steps:
      - expect: {screen: NoteList, state: failed, visible: [loadError, retry], hidden: [noteRows, addNote]}
      - send: retryTapped
      - expect: {screen: NoteList, state: loaded, hidden: [loadError]}
```

**Discrezione**: `discretion: [{scope, bounds}]` dichiara le zone in cui l'implementer può scegliere (nel sample: layout e forma visiva dei due schermi, entro le regole del pack). Altrove un dettaglio mancante è una **lacuna della specifica**.

**Hook neutri (M14)**: `hooks: [{id, at, purpose: visual|animation|accessibility|performance, reason}]`, agganciati a un nodo o a un momento dello schermo (`appear`, `disappear`, `foreground`, `background`). Nessun contratto; i pack scrivono un registro con un default vuoto per hook; le persone scrivono i corpi in `native/<target>/hooks/`. Nessun nome di piattaforma (`l0/platform-name`).

### 3.5 Composition

```yaml
kind: composition
id: notes.app
app: {name: Notes, targets: [ios, android]}       # opzionali da M16: icon, launch
features:
  - {id: notesFeature, feature: notes, …}
entry: {id: start, to: notes.main, …}
wiring:
  - {id: noteStoreForNotes, port: store, consumers: [notes], scope: app, …}
navigation: []                                       # vuota con una sola feature
```

Una composition non ha schermi né stato propri. `scope: app` significa un'istanza per tutta la vita dell'app; il codice generato la riceve come argomento (`make{App}(environment)`).

### 3.6 Profili

Un **profilo** (L1) aggiunge un aspetto senza allargare il core: un elemento porta un'annotazione, e ogni pack dice come diventa codice. L'unico profilo del motore è `motion` (`profiles/motion/`): si applica a `route` e `transition`, legge `.sherpa/tokens/motion.tokens.json`, vincolo CEL `annotation.transition in tokens.transitions`, lowering `motion.tokens`, `motion.route`, `motion.transition`. Un profilo del progetto vive in `.sherpa/profiles/<id>/` e prevale. Regole: `ladder/unknown-profile`, `ladder/lowering` (ogni target deve abbassare ogni regola), `ladder/applies-to`, `ladder/annotation`, `ladder/input`, `ladder/constraint`. Un'annotazione non cambia mai ciò che fanno le macchine: interprete, scenari e vettori sono identici con e senza.

### 3.7 Le regole di lettura (`prompts/ir-semantics.md`)

Questa pagina è parte di ogni file IR: l'interprete di riferimento la applica, e ogni ruolo AI che legge un IR la riceve. "A question these rules answer is not a gap." In sintesi:

- **Precondizioni**: sono promesse di chi chiama. Una chiamata che le viola è colpa del chiamante, e l'operazione non promette nulla per essa.
- **Tipi, invarianti, macchine**: un'invariante si controlla in un solo posto, un passo `check` con `value` e `type`. Costruire un valore, un'assegnazione, la risposta di un port, un `apply` non controllano invarianti. `apply` imposta il campo di stato alla destinazione della transizione e nient'altro; senza transizione (o in uno stato finale) il passo termina con l'errore `else`. `==` confronta campo per campo; `identity` dice solo come uno store ritrova un'entità.
- **Espressioni**: CEL. `size(text)` conta i code point Unicode. `text.matches(re)` è vero se l'espressione trova un match ovunque; `\s` è la proprietà Unicode White_Space (tab, LF, U+000B, U+0085, U+00A0, U+2028, U+3000 sì; U+200B e U+FEFF no). `int` è a 64 bit. Un valore di enum è il suo ID come stringa.
- **Macchina di uno schermo**: all'apertura i campi prendono gli `initial`, la macchina entra in `initial`, girano gli `entry`. Un evento in uno stato terminale non fa nulla. Si prende la prima transizione candidata (in ordine) con guard assente o vera; nessuna candidata: la coppia deve essere in `ignored` e non succede nulla; candidate tutte false: non succede nulla. Con una transizione: assegnazioni e argomenti degli effetti si calcolano dai valori *prima*; poi si assegna, si cambia stato, girano gli effetti della transizione e, solo se lo stato è cambiato, gli `entry` del nuovo. I derivati si ricalcolano a ogni lettura e non si assegnano mai. `run` esegue lo use case fino alla fine, poi invia `onSuccess` con `result` o `onFailure` con `error` (l'ID dell'errore della feature) allo stesso schermo, dentro la gestione dell'evento che l'ha causato. `navigate` push apre lo schermo sopra con i `params` della route; back chiude lo schermo in cima e invia `onArrive` a quello sotto; senza schermo sotto la feature è finita. Il "back" di sistema non è una route.
- **Use case**: passi in ordine. `call`: un errore del port termina lo use case con l'errore della feature mappato; niente retry; un timeout è affare del port. Le postcondizioni sono promesse dello use case; le precondizioni non si controllano a runtime.
- **Macchina di dominio**: stessa scelta di transizione; cambia solo `subject.field`. La pagina aggiuntiva del probe (`prompts/probe-reading.md`, 0162) precisa che `ignored` su una macchina di dominio documenta soltanto: un `apply` di una coppia ignorata termina con `else`.
- **Vista**: un nodo senza `visibleWhen` è visibile; sotto una lista è visibile se la condizione vale per almeno un elemento; figlio di invisibile è invisibile; abilitato se visibile e `enabledWhen` assente o vero. Un `input` invia il suo evento a ogni modifica con il testo intero come `value`; con `lines: single` ogni a capo (CR, LF, CRLF, U+2028, U+2029, incollati compresi) diventa uno spazio prima dell'invio. Layout, spaziature, colori e componenti sono del pack e dell'implementer, entro la `discretion`.
- **Port**: le `ports` di uno scenario sono le risposte nell'ordine delle chiamate, su tutte le operazioni. Ciò che un port promette è solo descrizione, pre e postcondizioni. (`probe-reading.md`: `threading` non promette ordine tra chiamate sovrapposte.)
- **Altri file**: un file si legge con i file che richiede, che sono congelati. `handling`, `nonFunctional` e `annotations` non cambiano ciò che fanno le macchine; un criterio non funzionale si misura fuori dal passo, e come misurarlo non è una lacuna.
- **Composition**: un wiring dà a una feature il port che richiede; nell'app il port è il modulo nominato in `implementations`; il fake generato è solo per i test.

### 3.8 Che cosa verificano i controlli deterministici

`sherpa ir check` (RPC `ir.check`) esegue i controlli di G2 layer 1 su tutti i file. Le famiglie di regole presenti nel codice (`src/core/ir/checks.ts`, `link.ts`, `validate.ts`, `version.ts`):

| Famiglia | Regole | Che cosa garantisce |
|---|---|---|
| Schema | `schema/kind`, `schema/required`, `type/syntax`, `type/unknown` | forma del file |
| ID e riferimenti | `ids/unique`, `ids/shadow`, `ref/unresolved` | ogni riferimento si risolve, ID unici |
| CEL | `cel/type` | ogni espressione è tipata e del tipo giusto (es. `bool` per guard e invarianti) |
| Macchine | `machine/total`, `machine/guard-group`, `machine/unknown-state`, `machine/unknown-event`, `machine/unreachable`, `machine/unused-event`, `machine/terminal`, `machine/subject`, `machine/pure` | macchine totali, raggiungibili, deterministiche |
| Effetti e use case | `effect/event-shape`, `effect/unhandled`, `usecase/return`, `usecase/unmapped-error`, `usecase/unused-error`, `error/unused` | ogni esito di un `run` è gestito, ogni errore di port è mappato |
| Navigazione | `route/from`, `route/params`, `route/unreachable`, `route/unused` | |
| Testi | `strings/catalog`, `strings/missing`, `strings/placeholders`, `strings/undeclared`, `args/missing`, `args/unknown` | ogni chiave esiste in ogni lingua del catalogo, placeholder coerenti |
| Asset | `asset/hash`, `asset/missing` | |
| Linker | `link/unknown-ir`, `link/version`, `link/alias`, `link/cycle`, `link/not-provided`, `link/provides`, `link/undeclared-use`, `link/unused`, `link/snapshot` | dipendenze coerenti e snapshot fedeli |
| Composition e port | `composition/unwired`, `port/implementation`, `port/machine-events`, `port/optional-default`, `risk/port` | ogni port cablato e implementato su ogni target |
| Scala e profili | `ladder/*`, `l0/platform-name` (un nome di API di piattaforma, dai pattern `names` dei pack, in un elemento L0 o in un hook) | nessuna piattaforma nell'IR neutro |
| App (M16) | `app/lowering`, `app/purpose`, `app/icon`, `app/launch` | ogni capacità e dato è abbassabile da ogni pack; testi d'uso in ogni lingua |
| Hook | `hook/at` | |
| Scenari | `scenario/coverage`, `scenario/fails` | ogni use case ed errore coperto; ogni scenario passa sull'interprete |
| Versioni e freeze | `version/patch`, `version/minor`, `version/major`, `version/frozen`, `version/order`, `freeze/changed`, `freeze/record`, `freeze/tampered` | il livello dichiarato è quello vero; un file congelato non è cambiato |
| Varie | `budget/size` (un IR con gli snapshot deve stare in `limits.implementerContextTokens`), `walks/reserved` | |

In G2 si aggiungono le precondizioni (`gate/brief`, `gate/g1`, `question/overdue`, `decisions/rewritten`, `freeze/provider`), `ir/hand-edited`, `scenario/locked` e il **mutation score**: il motore applica piccole mutazioni a una feature (`dropAssign`, `dropCheck`, `dropEffect`, `dropGuard`, `dropVisible`, `negateDerived`, `negateEnabled`, `negateGuard`, `negateVisible`, `removeTransition`, `retarget`, `swapError`) e conta quante gli scenari notano. Sotto `limits.mutationScore` (0.8) G2 fallisce (`scenario/mutation`); ogni sopravvissuto è un warning (`scenario/mutation-survivor`). Un mutante dichiarato equivalente esce dal punteggio solo se nessun cammino casuale lo confuta (`.sherpa/mutants/<id>.yaml`).

Strumenti di lettura dell'IR per un client: `ir.read` (YAML o vista Markdown, con `fileVersion`), `ir.refs` (dove un elemento è nominato, con file, percorso, riga, tipo, frozen), `ir.graph` (Mermaid), `ir.vectors` (i vettori calcolati), `ir.views` (l'albero di accessibilità atteso a ogni passo), `ir.replay` (riapplica le operazioni e confronta i byte), `ir.view` (scrive le viste Markdown).

---

## 4. I ruoli AI, i modelli, G0

Ogni ruolo ha un **modello fissato** (pinned) in `config.roles`, prompt di sistema in `prompts/`, un contesto costruito da programma, un output strutturato (JSON Schema, verificato dal motore qualunque cosa il provider prometta) e un'etichetta di chiamata che compare nel run log. Ogni prompt che porta dati citati aggiunge una regola sui dati, e il testo esterno è avvolto in `<data source=… hash=…>`.

### 4.1 I ruoli

| Ruolo | Modello nel sample | Prompt | Input (contesto) | Output | Dove si usa |
|---|---|---|---|---|---|
| `interviewer` | Opus 5.5, medium | `interviewer` (+ `interviewer-delta`) | solo la trascrizione finora; nella delta anche il brief approvato citato | `{done, question, options (≤4), default}`; read-back `{points: [{statement, turns}]}` | `interview`, flusso A (fase `interview`); G0 `interview`, `delta` |
| brief writer (ruolo `interviewer`) | idem | `brief-writer` (+ `brief-delta-writer`) | solo la trascrizione (nella delta: le voci aggiunte/cambiate) | il brief (o le sole voci nuove, fuse da programma) | fine dell'intervista, prima di G1 |
| `irWriter` | Opus 5.5, high | `ir-writer`, `ir-semantics` (+ `ir-delta`) | brief approvato (G1 obbligatorio), decision log (vista autori), `conventions.yaml`, elenco asset, file già scritti, feedback dei controlli; mai codice di persone | `{files: [{name, yaml}]}`; nella delta anche `edits: [{ir, operations}]` | `ir write` (un kind per chiamata: domain, port, feature, composition), fase `ir` del flusso A |
| `irReviser` | Opus 5.5, high | `ir-reviser`, `ir-semantics` | il draft, decision log in vigore, convenzioni, finding aperti o *upheld* di G2; mai codice né parole del diff reader | `answers: [{finding, exit: patch\|reject\|needs-intent, evidence, question, options, default}]` + `operations: [{file, op: replace\|add\|remove, at, yaml}]` | `ir revise`, `flow.revise`, riparazioni del writer dal 2º tentativo |
| `scenarioWriter` | Opus 5.5, high | `scenario-writer`, `scenario-ports`, `ir-semantics` | **allowlist** da programma: intento, brief, decisioni, convenzioni, vocabolario della feature (ID, tipi, eventi, stati, nodi, testi…), scenari esistenti. **Vietati**, controllati prima della chiamata: transizioni, guard, `visibleWhen`, `enabledWhen`, `assign`, effetti, postcondizioni, invarianti, espressioni, passi `call`/`return`, percorsi `generated/`, `native/`, `.sherpa/units/`, output del diff reader | scenari | `scenario propose`, `flow.scenarios`, `expect transcribe` |
| `verifier` | Haiku 5.5, low | `verify-contradictions`, `verify-coverage`, `verify-fact`, `verify-rule`, `verify-skill`, `verify-trace` | un'affermazione o un elemento alla volta, con le sole fonti pertinenti | finding con citazione | G1 layer 2, G2 layer 2, G3 layer 2 |
| `implementerProxy` (probe) | Haiku 5.5, medium | `probe`, `ir-semantics`, `probe-reading` | il file (lettura 1 in YAML, lettura 2 nella vista Markdown), i file richiesti, `pack.yaml` e `skills/implementer.md` del target, gli scenari **senza** le attese | `guesses: [{element, checked, question, observable, blocking}]`, `predictions` per scenario | G2 layer 3, due letture × ogni target |
| `highRiskReviewer` | Fable 5.2, high | `review-risk-spec` (G2), `review-risk-code` (G3), `ir-semantics` | perché l'IR è ad alto rischio, le fonti (a G3 anche i sorgenti generati e il modulo nativo) | `{element, area, source, quote, blocking, reason}` | G2 layer 4, G3 layer 3, solo per file ad alto rischio |
| `implementer` | Haiku 5.5, medium | `implementer`, `ir-semantics` (+ `implementer-repair`) | lo slice dell'IR, lo stub, guide del pack (wire, hooks, per kind), stub delle altre unit, la trace, il file precedente se l'IR è cambiato | `{content, gapElement, gap}`; nel loop di riparazione strumenti `read_file`, `write_unit`, `check`, `report_spec_gap`, `report_test_defect` | `generate` |
| `escalationImplementer` | Sonnet 5.5, medium | come l'implementer | come l'implementer | come l'implementer | `generate`, dopo i tentativi esauriti dell'implementer |
| `diffReader` | Sonnet 5.5, medium | `diff-reader`, `ir-semantics` | il file IR, l'intento dato, e (salvo il braccio cieco di E1) il diff e i file toccati | ≤ 5 domande `{question, options (2–4), default, about, cites}` | flusso B fase `diff` (`flow.read`) |

Etichette nel run log: `interview.turn:`, `interview.readback:`, `interview.brief:`, `interview.delta.turn:`, `interview.delta.brief:`, `ir.write:`, `ir.write.repair:`, `ir.write.delta:`, `ir.revise:`, `scenario.propose:`, `scenario.propose.ports:`, `expect.transcribe:`, `g1.contradictions:`, `g1.trace:`, `g2.fact:`, `g2.rule:`, `g2.coverage:`, `g2.trace:`, `g2.probe:<ir>:<target>:<run>`, `g2.risk:`, `g3.skill:`, `g3.risk:`, `implement:<unit>:<target>:<key12>`, `repair:<ir>:<target>:<role>:<n>`, `diff.read:<CH>:<n>`.

Regole trasversali sui contesti, verificate da programma:

- il **diff reader** è isolato: ogni sequenza di 8 parole del suo output che non è già nell'IR o nell'intento è registrata per hash (`reads[].withheld`), e qualsiasi altro contesto (scenari, reviser, writer) che la contenga è rifiutato;
- l'**intento** che la persona scrive dopo le domande del lettore è rifiutato (`intent/copied`) se riprende 8 parole consecutive dalle domande, salvo citazioni tra virgolette della domanda;
- **il codice scritto da persone** (seed, unit) non entra mai nel contesto di writer, reviser o scenario writer;
- il **probe** non riceve le convenzioni; l'implementer neppure.

### 4.2 Che cosa produce ogni ruolo e chi lo giudica

| Ruolo | Il suo output è giudicato da |
|---|---|
| interviewer, brief writer | controlli del brief (programma), verifier di G1, firma G1 |
| irWriter, irReviser | controlli deterministici, replay, G2 (verifier, probe, rischio), firma |
| scenarioWriter | interprete (C1: uno scenario di una modifica deve fallire sulla versione precedente, altrimenti `scenario/not-discriminating`), mutation score, conferma degli scenari |
| implementer, escalationImplementer | controlli statici, build, test sui vettori e cammini, verifier di G3, firma G3 |
| verifier, probe, highRiskReviewer | evidenza ricontrollata da programma; casi G0; harness dei giudici (§10) |
| diffReader | lint `packet/language`, limiti di forma; caso G0 `notes-diff-questions` |

### 4.3 Modelli e provider

| `provider` | Chiama | Serve |
|---|---|---|
| `claude-code` | il comando `claude -p` una volta per chiamata, headless, senza strumenti, senza MCP, senza sessione; il modello che ha risposto si legge dalle chiavi di `modelUsage` | un login Claude Code (abbonamento), nessuna API key (il motore toglie `ANTHROPIC_API_KEY` dall'ambiente del figlio) |
| `anthropic` | la Claude API, in streaming, nessun modello di fallback, prompt caching sulle parti marcate | `ANTHROPIC_API_KEY` o un login del comando `ant` |
| `openai-compatible` | qualunque server chat-completions (Ollama, LM Studio, llama.cpp, vLLM, servizi ospitati) | `providers.<name>.baseUrl`, `apiKeyEnv` se serve, `structuredOutput: json_schema\|json_object\|none` |
| altro nome | un adapter registrato con `registerProvider(name, factory)` | le sue impostazioni sotto `providers.<name>` |

Un ruolo può usare un provider diverso (`roles.<role>.provider`); `providers.<name>.adapter` permette a un adapter di servire due nomi.

**Ordine dei controlli di ogni chiamata** (`ModelRunner.call`, `src/core/model/runner.ts:161-271`):

1. il ruolo è configurato; il modello è tra i `models` fissati (`unpinned-model`); capacità del provider;
2. **redazione**: se il prompt contiene una chiave API, una chiave privata, un JWT, una password, un'email, un IBAN, un numero di carta o un segreto registrato, la chiamata è rifiutata (stop, exit 5);
3. annullamento (pausa);
4. **cache delle chiamate** (`.sherpa/cache/calls/<hash di {model, label, promptHash}>.json`; costo 0, `cached: true`);
5. **blocco G0** del ruolo (`g0-blocked`, §4.5), solo per provider configurati;
6. **budget** `run`/`ir`/`gate` nel caso peggiore (input stimato come caratteri/4, output = `maxTokens`): oltre, pausa (exit 4);
7. la chiamata, con timeout del ruolo (`roles.<role>.timeoutMs`; superato: stop `timeout`, exit 5) e retry (`limits.providerRetries`, attesa crescente; esauriti: `provider-unavailable`, pausa, exit 4);
8. **verifica della risposta**: `model-mismatch` se ha risposto un modello diverso da quello fissato (un ID datato `<id>-YYYYMMDD` è lo stesso modello; un provider che non lo dice è accettato e il log registra `answeredBy: null`); rifiuto; troncamento; output non JSON o non conforme allo schema;
9. costo e voce nel run log; scrittura in cache (non in modalità `--cold`).

Prima di ogni esecuzione reale c'è anche un controllo separato: il modello di ogni ruolo deve essere quello che il baseline G0 accettato ha misurato (`src/core/api.ts:124-129`).

### 4.4 Il baseline G0 e il fingerprint

**G0** è la suite di valutazione (`sherpa eval`): casi "golden" in `evals/cases/` (eseguiti su una copia del sample) e in `.sherpa/evals/cases/`. Il risultato si confronta con il **baseline accettato** (`.sherpa/evals/baseline.yaml`); `sherpa eval --accept --key <file>` firma un risultato che passa come nuovo baseline (solo un owner, solo su un'esecuzione completa e passata). Ogni esecuzione scrive anche `.sherpa/reports/eval.yaml`.

Il baseline registra un **fingerprint**, per gruppi:

- gruppi globali: `prompts`, `schemas`, `profiles` (gli alberi del motore), `cases`, `rules` (`.sherpa/rules`), `packs` (`.sherpa/packs`), `models` (provider, modello ed effort di ogni ruolo);
- un gruppo per ruolo, `role:<role>`: modello, effort, `maxTokens`, provider, hash di ogni prompt del ruolo, hash dei casi che legano il ruolo.

### 4.5 Che cosa blocca un ruolo

`sherpa eval --blocked` (RPC `eval.blocked`) elenca i ruoli che un'esecuzione reale non può chiamare ora, con le ragioni; exit 1 se ce n'è uno.

- **Baseline che non conta** (con `signing: ssh`: non firmato e non ratificato, approvatori non fidati, firmatario fuori dal file, firma invalida): **ogni ruolo** è bloccato. Era lo stato del sample: `eval --blocked` sul sample diceva "the baseline does not count: the baseline is not signed, and no owner ratified it" per tutti e dieci i ruoli; da 0179 il sample non firma (`signing: none`) e il suo baseline conta.
- **Gruppo cambiato**: il gruppo `role:<role>` del ruolo; oppure un gruppo condiviso: `schemas`, `profiles` e `rules` legano tutti i ruoli; `packs` lega `implementer`, `escalationImplementer`, `verifier`, `implementerProxy`.
- **Modello diverso** da quello misurato: errore prima dell'esecuzione (exit 1).
- **Nessun baseline**: nulla è bloccato.

Procedura per cambiare modello, prompt, pack o schemi: eseguire G0 con il cambiamento, farlo accettare da un owner, poi usarlo. `sherpa eval --check` dice che cosa è cambiato dal baseline (exit 1 se qualcosa).

Un giudice che nessun caso G0 misura è **unmeasured**: i suoi finding bloccanti diventano consigli (0076). Eccezione: i guess del probe, che vanno sempre a una persona (0161).

---

## 5. I gate G0–G5

### 5.1 Regole comuni

- Un gate esegue i layer in ordine e **si ferma al primo che non passa**. Stati: `pass`, `fail`, `needs-human`; un layer può essere `stub` (conta come pass).
- Risultato: `{gate, artifact, artifactHash, status, layers, packet?, approval?}`.
- **Finding** (`.sherpa/findings/<gate>-<artifact>.yaml`): stati `open`, `accepted`, `rejected`, `escalated`, `upheld`, `dismissed`. Un finding è **blocking** solo se (a) il controllo può bloccare **e** un programma ha ritrovato l'evidenza, oppure (b) è una domanda (un guess del probe). Tutti gli altri sono **advisory** e vanno nel packet.
- **Giro autore–revisore**: l'autore risponde a un finding (`sherpa finding accept|reject <gate> <artifact> <id> [--evidence]`); dopo `limits.findingRounds` rifiuti (2) il finding è `escalated` e una persona che può approvare il gate decide (`sherpa finding uphold|dismiss … --reason … --key`), firmato nel decision log. La decisione resta valida finché l'hash dell'artefatto o dell'elemento non cambia.
- Stato di un layer con finding: un blocking non deciso → `fail`; altrimenti un escalated → `needs-human`; altrimenti `pass`.
- **Packet e approvazione**: `sherpa gate packet <gate> <artifact> [--target]` mostra ciò che si approva e il suo hash; `sherpa gate approve <gate> <artifact> --packet <hash> [--key]` riesegue il gate e registra l'approvazione firmata se l'hash coincide; altrimenti rifiuta.
- **Codici d'uscita**: pass 0, fail 1, needs-human 3.

### 5.2 G0: la suite di valutazione

Non è un gate su un artefatto: protegge il **processo**. Un cambio di regole, pack, prompt, schemi o modelli non si usa per un'esecuzione reale finché i casi del gruppo cambiato non ripassano e un owner non firma il nuovo baseline (§4.4–4.5). Tipi di caso e casi in §10.1.

### 5.3 G1: il brief

| Layer | Controlla | Blocca |
|---|---|---|
| 1 `deterministic` | diagnostica del brief; poi `brief/delivery` (un target due volte, non nella config, senza turno dello sviluppatore, o assente mentre altri ci sono), `delivery/unsupported` (il pack non ha `deliver.<form>`), `question/overdue` | sì |
| 2 `verifier` | `g1.contradiction:a~b` (due affermazioni in contraddizione; non blocca se una domanda aperta le nomina entrambe in `about`); `g1.untraced:<statement>` (un'affermazione che i turni citati non sostengono: consiglio); `g1.untraced:delivery.<target>` (una scelta di consegna inventata: blocca) | contraddizioni e consegna |
| 3 `confirmation` | packet `{brief, title, hash, statements, delivery?, openQuestions, findings}`; senza la conferma del brief in un flusso (`confirmed.brief`, legata al suo hash) `needs-human` | una **conferma** di una persona (una risposta, 0183) |

### 5.4 G2: un file IR

| Layer | Controlla | Note |
|---|---|---|
| 1 `deterministic` | errori del workspace e del file (§3.8); precondizioni `gate/brief`, `gate/g1`, `question/overdue`, `decisions/rewritten`, `freeze/provider` (un IR richiesto non è congelato); `ir/hand-edited`; `scenario/locked`; mutation score (`scenario/mutation` sotto 0.8, `scenario/mutation-survivor` warning) | blocca |
| 2 `verifier` | `g2.unsupported:<key>` (un fatto documentato che la citazione non sostiene: domanda, e il fatto è declassato ad assunzione nel packet); `g2.rule:<rule>:<element>` (una regola del team o un "fuori scope" del brief violato: blocca se verificato, altrimenti domanda); `g2.uncovered:<req>:<element>` (copertura brief → IR, su feature, domain e port: domanda all'elemento dove il requisito vive o dovrebbe vivere, S2-03); `g2.untraced:<key>` (traccia IR → fonte: domanda). Le domande sono quelle di S2-02 (0184) | |
| 3 `implementer-proxy probe` | per ogni target, **due letture** (YAML e vista Markdown) del modello dell'implementer: `g2.ambiguous:<target>:<scenario>` (le due letture divergono), `g2.misread:<target>:<scenario>` (concordano ma divergono dall'interprete), `g2.guess:<element>` (un punto in cui l'implementer dovrebbe indovinare) | ambiguous/misread bloccano; **ogni guess è una domanda a una persona** (0161) |
| 4 `risk-based review` | solo se `risk.level` è `high`, o il livello è stato abbassato rispetto all'ultima versione congelata: `g2.risk:<area>:<element>` con area `concurrency`, `lifecycle`, `security`, `data`, `contract`, `other` | blocca solo se marcato blocking, elemento noto e citazione ritrovata |
| 5 `green light` | costruisce il **behavior packet** (§5.9); se il lint `packet/language` trova qualcosa il layer fallisce; passa se la luce verde di un flusso nomina l'IR e il suo hash, altrimenti `needs-human` | la **luce verde** di un flusso (0183); non ci sono ruoli |

**Il guess come domanda.** Ogni `g2.guess` porta `question: {calls, raised, blocking}` (quante chiamate del probe sono state fatte, quante l'hanno sollevato, quante l'hanno marcato blocking); i conteggi si registrano e non decidono nulla. La domanda è `escalated` subito; l'autore non può `accept`/`reject`; una persona fa `finding uphold` (la ragione è la risposta; poi il reviser deve applicarla e il gate fallisce finché l'IR non cambia) o `finding dismiss` con ragione "answered by …". Un guess deciso sollevato di nuovo sullo stesso elemento conserva lo stato; se l'elemento cambia, è chiesto di nuovo. I guess respinti compaiono nel behavior packet con la loro ragione.

**La regola d'uscita** (0059 §14). Una volta che una versione ha avuto `limits.g2Reviews` revisioni di G2 (3) o il reviser ha fatto `limits.reviserQuestions` domande su di essa (8), contate dall'ultima luce verde, ogni finding blocking ancora aperto diventa `escalated`: una persona lo conferma o lo respinge. È il freno ai cicli infiniti probe–reviser misurati in E0.

**Freeze** (solo dentro la luce verde di un flusso, S2-01: non c'è un comando né un metodo): riesegue G2, richiede `pass` (quindi la luce verde); imposta `status: frozen` e `frozen{hash, approval, at}` con un'operazione registrata, aggiunge i `lock` agli scenari, scrive la copia congelata, gli oracoli, `scenarios.yaml`, il verdetto della policy e le viste.

### 5.5 G3: il codice di un IR su un target

Artefatto `<ir>@<target>`.

| Layer | Controlla |
|---|---|
| 1 `deterministic` | IR congelato e generabile (`g3/frozen`); stato di ogni file (`generated/missing\|stub\|stale\|edited\|revalidate\|needs-revalidation\|in-change`, `generated/header`); codice di persone (`hand/record`, `hand/escalation`); `deps/allowlist`; oracoli (`oracle/edited`, `oracle/version`); tracciabilità (`trace/scenario`, `trace/walk`: ogni scenario e ogni cammino ha un `test_<id>` che ha girato); lettura statica (`capability/undeclared`, `privacy/reason`, `port/provider`, `hook/undeclared`, `hook/import`, `hook/state`); poi i controlli del pack in ordine `format`, `rules`, `lint`, `build`, `test` (`g3/<stage>`); test di view (`view/host`, `view/missing`, `view/hidden`, `view/label`, `view/enabled`, `view/order`, `view/extra`, `view/unobserved`); hook con i corpi installati (`hook/adapter`, `hook/observation`, `hook/tests`); per una composition consegnata come app `g3/build-app`, come libreria `g3/build-library`, `library/extra-public`, `library/missing-public`; per un port i casi di contratto letti dalle righe `SHERPA-CONTRACT` (`contract/module`, `contract/adapter`, `contract/tests`, `contract/broken`, `contract/default`) |
| 2 `verifier` | una chiamata per voce della checklist del pack (`skills/checklist.yaml`) e regola `code` del team, per file scritto da un modello: `g3.skill:<item>:<path>`, blocca se la citazione è ritrovata |
| 3 `risk-based review` | solo se `risk.level` è `high` (a differenza di G2, non considera un rischio abbassato); legge IR, sorgenti generati e modulo nativo: `g3.risk:<area>:<element>` |
| 4 `evidence` | scrive il trace report `.sherpa/reports/trace-<ir>-<target>.yaml` e il packet `{ir, version, target, code, report, files{program, model[{path, model}]}, traced{elements, scenarios, walks?, tests}, findings, contract?, views?, hooks?, app?, risk}`. Nessuna persona: G3 è solo programmi (0183, S2-05). Quando passa dopo una luce verde, il motore registra un **verdetto** `.sherpa/verdicts/G3-<ir>@<target>-<12 hex del codice>.yaml` che nomina la luce verde |

Il verdetto è legato al **code hash**: gli hash di contenuto (corpi senza header) delle unit dell'IR, esclusi i dati `release`, più l'hash della cartella del modulo nativo del port e dei corpi degli hook. Un bump di versione dell'IR o un cambio di chiave che non tocca il corpo non riapre G3. Approvato G3, il verdetto della policy per G3 si scrive in shadow.

### 5.6 G4: una composition, tutti i target

G4 **non ha un'approvazione propria**: restituisce un packet con `complete: true|false`.

| Layer | Controlla |
|---|---|
| 1 `drift` | per ogni target, nessun file `stale`, `stub`, `revalidate`, `needs-revalidation`, `in-change` o modificato (`g4/stale`, `g4/stub`, …, `g4/drift` con suggerimento `sherpa drift --restore`); codice di persone; `delivery/mismatch`, `delivery/unsupported`; oracoli |
| 2 `integrated` | i controlli del pack per la composition e ogni IR sotto di essa (`g4/<stage>`); ogni scenario di ogni feature passa come test end-to-end attraverso la composition root (`g4/end-to-end`); `g4/root` |
| 3 `parity` | confronta le righe `SHERPA-OBSERVED {suite, scenario, step, observed}` tra i target, chiave per chiave; una differenza non coperta da una `variance` che nomini i due target è `g4/parity`; una variance inutilizzata è `g4/variance-unused` (warning); scrive `.sherpa/reports/parity-<ir>.yaml` |
| 4 `pipeline` | per ogni IR@target un'approvazione G3 il cui `artifactHash` è il code hash di oggi; mancanti → `needs-human`; oltre il tetto di codice di persone → `hand/cap`, `needs-human` |
| 5 `project` (app) / `consumer` (libreria) | app: build di release non firmata (`project/release`), confronto tra ciò che il prodotto dichiara (righe `SHERPA-DECLARED`) e ciò che l'IR deriva (`project/declared`, `project/undeclared`, `project/extra`, `project/name`, `project/icon`), API private fuori dal test host (`project/private-api`); libreria: superficie, staging (`library/stage`), build di un'app consumer contro la sola libreria impacchettata (`library/consumer-build`), dichiarazioni (`library/declared`, `library/undeclared`, `library/extra`), sostituzione di un port (`library/override`) |

### 5.7 G5: un rilascio

Artefatto `<composition>@<target>[:<env>]` (env di default `release`). Esterno ai flussi: un flusso non scrive mai il release record e finisce a G4 (0170).

| Layer | Controlla |
|---|---|
| 1 `record` | release record: `release/shape`, `release/chain`, `release/signer` (owner, namespace `sherpa-release`), `release/monotonic`, `release/target`, `release/field`, `settings/unknown`, `settings/out-of-scope`; senza record `release/unlinked` (attende); `release/version`, `release/units`; libreria `release/semver`, `release/surface`; app `release/icon` |
| 2 `g4` | G4 deve essere `pass` e `complete` (`g5/g4`) |
| 3 `floors` | regole datate dello store o del registry: errore a data passata, warning entro 90 giorni (`floors/<id>`) |
| 4 `local` | controlli locali di firma del pack (`release.checks`, o `deliver.library.checks`), righe `SHERPA-CHECK`; `equals` confronta un valore stampato con un campo d'identità (`local/<check>`) |
| 5 `package` | il comando `package` del pack produce un pacchetto firmato (`SHERPA-ARTIFACT {path}`), hashato; riusato dalla cache se gli input coincidono (`g5/package`) |
| 6 `online` | solo con `--online` o `release.online: required` (`g5/online`: warning, o errore se required) |
| 7 `approval` | packet `{form?, library?, app, target, env, record{version, head, signedBy}, release, identity, asks (capacità e testi d'uso), data, fingerprints, expires?, artifact{path, hash}}`; firma di un **owner** |

### 5.8 La policy, in shadow

A ogni freeze il motore calcola un verdetto con otto condizioni e la loro evidenza (`src/core/policy.ts`), scritto in `.sherpa/policy/<ir>-<version>.yaml`. **Non decide nulla** (`shadow: true`): il freeze richiede comunque la persona. Serve a misurare se un giorno potrà attestare da sola per classi a basso rischio (piano, R5–R6).

| Condizione | Vale quando |
|---|---|
| P1 | nessun errore deterministico; il draft è la fine del suo registro |
| P2 | (feature) ogni scenario è dello `scenarioWriter`, è in un packet firmato, è bloccato per hash |
| P3 | (feature) mutation score sopra soglia e nessun sopravvissuto su un elemento cambiato (`unmeasured` senza mutanti) |
| P4 | nessun finding di copertura o traccia aperto, nessuna assunzione nuova, nessun fatto declassato |
| P5 | nessun finding blocking aperto del verifier o del probe |
| P6 | nessuna ragione per un exception packet (major, high risk, port L4, rischio abbassato, capacità nuova o riformulata, uso di dati nuovo) e nessuna variance nuova |
| P7 | ogni giudice coinvolto è misurato da G0 sopra le sue soglie, il suo gruppo non è cambiato e il canary non è sceso (`unmeasured` se nessun caso lo misura) |
| P8 | nessuna esecuzione fermata per budget, iterazioni o timeout dall'ultimo freeze, nessun finding escalato |

Verdetto: una condizione fallisce → `refuse`; altrimenti una `unmeasured` → `unmeasured`; altrimenti `attest`. `sherpa policy show <IR> [--version]`.

Per G3 c'è un verdetto analogo Q1–Q8 (layer 1 pulito; nessun finding del verifier né del rischio; non high risk e non port; nessuna unit riparata; nessuna regione cambiata fuori dall'elemento; verifier di G3 misurato; verdetto G2 non refuse; nessuno stop), in `.sherpa/policy/g3/<ir>@<target>-<code12>.yaml`; `sherpa policy show <IR> --gate G3 [--target]`.

Stato misurato: in E0 (M7) la policy ha rifiutato tutti e quattro i file del sample, soprattutto per i falsi allarmi del tracciatore su P4 (§11).

### 5.9 I packet e le loro regole di lingua

**Principio (piano R1): una persona non approva mai testo IR.** Approva un packet generato da programma, in parole.

Il **behavior packet** (G2, e la conferma degli scenari nei flussi) è un oggetto hashato e firmato con: `subject`, `version`, `since`, `intent`, `scenarios` nuovi e cambiati (`{title, status, story}`, raccontati in forma data/quando/allora con ciò che l'interprete ha calcolato e i testi del catalogo), scenari invariati, `changes` (prima/dopo in frasi), `assumptions`, `questions` (con opzioni e default), `findings` (i consigli e i guess respinti), `risk`, `ladder`, `mutants` (punteggio e cambiamenti che nessuno scenario nota), `exception` e `references`. Reso in Markdown con queste sezioni: titolo e "What it is for"; "Why a person signs this" (solo se c'è un'eccezione, con chi firma); "Scenarios"; "What changes" o "What it does"; "Assumptions"; "Open questions"; "What the reviewers noted"; "Risk"; "Where people's code is used"; "How well the scenarios catch mistakes"; "Not said in words"; e infine "References", un blocco JSON con gli identificatori.

**Il lint `packet/language`** (`src/core/packets/lint.ts`) controlla solo il corpo (prima di "References"), dopo aver oscurato i testi del catalogo tra virgolette, e rifiuta:

- **YAML**: `chiave: valore` a inizio riga (anche dopo `- `), `{chiave: `, `[a, b]` (le righe che iniziano con `**` sono esenti);
- **CEL**: `==`, `!=`, `&&`, `||`, `<=`, `>=`, `size(`, `!` prima di una lettera o di `(`, `.all(`, `.exists(`, `.filter(`, `.map(`;
- **percorsi puntati**: `a.b`;
- **identificatori IR** di questo file e di quelli che richiede, quando hanno forma da identificatore (una maiuscola interna, una cifra, `_` o `-`); un ID che è una parola semplice (es. `notes`) passa.

Messaggio: "a packet is in words, identifiers go to its references". Lo stesso lint vale per le domande del diff reader e per il packet della luce verde.

**L'eccezione** è la sezione `exception` del behavior packet, con le ragioni per cui una policy non potrebbe mai attestare: versione major, alto rischio (o rischio abbassato), port L4, una capacità nuova o con testo d'uso cambiato, un uso di dati nuovo. Dice chi firma ("the owner of the port", o "an owner of the project"). L'**exception packet di un flusso** è diverso: è il packet che un flusso B emette quando esce dal suo ciclo (§6.4) e che un owner decide con `flow.decide`.

Gli altri packet: G1 (§5.3), G3 (§5.5), G5 (§5.7), il **packet della luce verde** (§6.6), tutti identificati da un hash che l'atto deve ripetere.

---

## 6. I due flussi

Decisioni 0170 (due flussi), 0171 (la facciata `flow.*`), 0172 (intervista incrementale), 0183 (una sola luce verde per flusso). Una persona vede **due flussi lineari**; niente altro è un processo che avvia. Sotto entrambi c'è un **record di sessione**, la *Change* (`.sherpa/changes/CH-n.yaml`), il cui ID `CH-n` è l'ID del flusso.

- **Flusso A, dalla specifica al codice.** La prima volta e per ogni cambio successivo della specifica.
- **Flusso B, dal codice alla specifica al codice.** Una persona ha modificato il codice di un target; la modifica torna nell'IR e da lì su entrambi i target.

### 6.1 La spina delle fasi

Una spina sola per entrambi i flussi; B aggiunge due fasi prima di `ir`. `freeze`, `generate` e `g3` avvengono **dopo la luce verde**, solo programmi: un flusso fermo è a `green-light` mentre il suo packet aspetta la persona, poi a `g4`.

```mermaid
flowchart LR
  subgraph A["solo flusso A"]
    interview --> brief --> g1
  end
  subgraph B["solo flusso B"]
    diff --> backport
  end
  g1 --> ir
  backport --> ir
  ir --> g2 --> gl["green-light"]
  subgraph R["dopo la luce verde: solo programmi"]
    freeze --> generate --> g3
  end
  gl --> freeze
  g3 --> g4 --> done
```

| Fase | Che cosa succede | Chi agisce |
|---|---|---|
| `interview` | l'interviewer chiede, lo sviluppatore risponde (o scrive l'intento, per un intento su una feature congelata) | persona |
| `brief` | il brief si scrive dalla trascrizione; un brief rifiutato dai controlli aspetta qui | macchina, poi persona |
| `g1` | packet di G1 sul brief; una persona lo conferma (una risposta) | persona |
| `diff` | B: il diff reader legge la modifica e chiede | macchina, poi persona |
| `backport` | B: intento, scenari (confermati da una persona), reviser, controlli sul codice, divergenze | entrambi |
| `ir` | A: l'IR writer, lo scenario writer, la conferma degli scenari, il reviser | entrambi |
| `g2` | Verify sui draft (blocca il deterministico, i giudici consigliano), domande sui draft | macchina, poi persona |
| `green-light` | il packet della luce verde, preparato in una copia; la persona dà la luce verde | macchina, poi persona |
| `freeze`, `generate`, `g3` | dopo la luce verde: draft congelati in ordine, entrambi i target riscritti, verdetti G3 registrati | nessuno: solo programmi |
| `g4` | G4 su ogni app che contiene gli IR del flusso | macchina |
| `done` | il flusso è finito | — |

Un token edit di B va da `diff` direttamente a `green-light`. Un refactor fa il passo `refactor` (fase `ir`), poi va a `g2`.

### 6.2 Il ciclo di guida: `flow.status` e `flow.next`

Il motore decide l'ordine dei passi; il client non lo conosce né lo impone. Lo schema è sempre:

```
flow.start {...}                                  → il record, CH-n
loop:
  s = flow.status {id}
  s.phase == "done"                → fine
  s.waiting == null                → flow.next {id}          (esegue l'unico passo macchina successivo)
  s.waiting.act == "flow.answer"   → flow.answer {id, answer, question}
  s.waiting.act == "flow.intent"   → flow.intent {id, text, key?}
  s.waiting.act == "flow.confirm"  → mostra il packet (brief o scenari); flow.confirm {id, packet: s.waiting.packet, key?}
  s.waiting.act == "flow.greenLight" → mostra il packet; flow.greenLight {id, packet: s.waiting.packet, key?}
  s.waiting.act == "flow.resolve"  → flow.resolve {id, question, answer: code|intent|platform}
  s.waiting.act == "flow.decide"   → flow.decide {id, choice: freeze|close|park, key?}
  s.waiting.act == "flow.rebase"   → flow.rebase {id}
  s.waiting.act == "question.close"→ question.close {brief: subject, question, answer?, key?} per ogni domanda
  s.waiting.what == "unblock"      → mostra s.waiting.why; flow.next riprova dopo che la persona ha rimosso la causa
```

`flow.status {id}` restituisce `{id, mode, flow, entry, phase, step, waiting, next, change, behind?, count}`: `step` è il passo corrente (macchina o atto di persona), `next` il prossimo passo macchina (`interview`, `g1`, `write`, `scenarios`, `revise`, `verify`, `read`, `check`, `green-light-packet`, `ready`, o null), `change` è il record, `count` i conteggi di decisioni e interazioni. Exit: 3 quando una persona deve agire o il flusso è indietro, 1 quando è in disaccordo, altrimenti 0.

`flow.next {id, fate?, reason?}` esegue un passo e restituisce `{ran, result?, status}`; non esegue nulla se una persona deve agire.

**`waiting`**:

```ts
interface Waiting {
  who: "person" | "machine";
  what: "answer" | "intent" | "confirm" | "green-light" | "resolve" | "decide" | "resume" | "rebase" | "unblock";
  act: string;              // flow.answer | flow.intent | flow.confirm | flow.greenLight | flow.resolve | flow.decide
                            // | flow.resume | flow.rebase | question.close | flow.show / flow.next (per "unblock")
  subject?: string;         // brief, IR o flusso
  confirm?: "brief" | "scenarios"; // per confirm: che cosa la persona conferma (una risposta, 0183)
  packet?: string;          // per confirm e green-light: hash del packet mostrato
  questions?: FlowQuestion[];
  why?: string;             // in parole, quando nient'altro lo dice
}
interface FlowQuestion { id: string; by: string; question: string; options?: string[]; default?: string; about?: string[] }
```

`questions` è l'unico punto in cui arriva ogni domanda per una persona:

| `by` | ID | Da dove |
|---|---|---|
| `interviewer` | `T-n` | la prossima domanda dell'intervista |
| `reader` | `Q1`, `Q2`, … | il diff reader (B) |
| `divergence` | `Qn` | una divergenza tra codice e IR in bozza (B) |
| `brief` | `Q-n` | domande aperte del brief a G1 |
| `reviser` | ID della domanda | domande del reviser e guess di G2 sugli IR del flusso (0160) |

Le opzioni vanno mostrate con il default marcato; una risposta libera è sempre ammessa; un numero o "default" scelgono un'opzione.

Per `question.close` il soggetto (`waiting.subject`) va nel parametro `brief` e l'ID della domanda in `question`; `convention` è un **testo** (la convenzione come la persona la scrive), non un flag.

Per mostrare un packet prima dell'atto: quello del brief con `gate.packet {gate: "G1", artifact}`; gli scenari con `flow.packet {id}` (una lettura); la luce verde con il testo che `flow.next` ha restituito quando l'ha preparato (`result.text`), con `flow.packetText {id, packet}`, oppure con `flow.greenLightPacket {id, fate?, reason?}` (scrittura lunga: rifà la preparazione in una copia, dalle cache). L'hash mostrato deve essere `waiting.packet`; `flow.confirm` e `flow.greenLight` rifiutano ogni altro hash.

**Il testo di un packet non è conservato.** `change.asked.packet` (e quindi `waiting.packet`) è l'**hash**, non il testo; il testo sta in `.sherpa/changes/CH-n/packets/<hash>.md` e `flow.packetText` lo rilegge. Un client che ha perso il testo (riavvio, seconda finestra) lo richiede così, oppure per la luce verde con `flow.greenLightPacket` con lo stesso `fate` e `reason` di `change.asked`, che deve dare lo stesso hash; per il brief con `gate.packet`. Se l'hash restituito è diverso da `waiting.packet`, ciò che aspetta non è più ciò che si può mostrare: il client non abilita l'atto e rilegge `flow.status`. `flow.packet`, `flow.packetText` e `flow.greenLightPacket` sono i soli metodi "avanzati" (§6.8) che un client normale usa, e solo per mostrare un packet.

### 6.3 Flusso A

Quattro ingressi:

| Ingresso | Avvio | Sequenza (fasi a riposo) | Decisioni |
|---|---|---|---|
| **Nuova app** da intervista | `flow.start {mode: "create", brief, request}` (CLI `sherpa flow create <brief> --request <text>`) | `interview` (domande `T-n`) → `g1` (conferma del brief) → `ir` (IR writer, un kind alla volta; scenario writer sulle feature nuove; domande del reviser) → `g2` (Verify, revise→verify se fallisce, fino a 4 revisioni) → `green-light` → `g4` → `done` | 1: la luce verde |
| **Nuova app** da draft | `flow.start {mode: "create", irs: [a, b]}` (`flow create --irs a,b`) | parte da Verify | 1: la luce verde |
| **Intento** su una feature congelata | `flow.start {mode: "spec", ir, intent, key?}` (`flow spec <intent> --ir <IR>`) | intento firmato subito → `ir` (scenari → **conferma degli scenari** → revise) → `g2` (Verify) → `green-light` → `g4` → `done` | 1: la luce verde (intento e conferma sono risposte) |
| **Refactor** (S1-18) | `flow.preview {ir, refactor}` per vedere cosa cambia e i nomi derivati da spuntare, poi `flow.start {mode: "spec", ir, refactor: {kind: "rename", element, to, derived?}}` (`flow spec --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]`) | `ir` (passo `refactor`: il motore rinomina, senza chiamate a modello) → `g2` (Verify) → `green-light` → `g4` → `done` | 1: la luce verde |
| **Nuova feature** con intervista incrementale | `flow.start {mode: "spec", brief, request}` (`flow spec <request> --brief <brief>`) | `interview` (solo ciò che il brief non stabilisce) → `g1` (il brief con le voci aggiunte e cambiate marcate) → `ir` (il writer propone i file nuovi accanto a quelli congelati) → `g2` → `green-light` → `g4` → `done` | 1: la luce verde |

**Nessun edit diretto dell'IR** (S1-18, T9, decisione 0181): una persona non modifica mai l'IR. `ir.edit` e `ir.rename` non sono più metodi né comandi; un cambiamento dell'IR è sempre il risultato di un flusso. **Il refactor** è un flusso spec: il motore applica la rinomina di un elemento di primo livello e dei suoi riferimenti, con i nomi derivati spuntati (`NoteEdit` in `NoteEditModel` o `noteEditTapped`, non in `NoteEditing`), in una copia di `.sherpa`, e la porta nel progetto con uno scambio registrato (riprendibile). Apre una nuova versione dell'IR e di ogni file congelato che nomina l'elemento: maggiore se tocca ciò che il file fornisce (`provides`), altrimenti minore. Rifiuta tutto o niente, prima di aprire il flusso: `rename/collision`, `rename/ambiguous`, `rename/not-element`, `rename/name`, `rename/breaks`, `rename/not-derived`, `rename/draft`. Uno scenario bloccato toccato dalla rinomina resta bloccato: differisce da ciò che la persona ha confermato solo per la rinomina, e il packet della luce verde lo mostra.

**L'intervista incrementale** (0172), in dettaglio:

- la trascrizione è `<brief>.<n>`, i turni continuano la numerazione della catena; `flow.status` la dà in `change.transcript`;
- l'interviewer riceve il brief come dato citato e la nuova trascrizione, con `prompts/interviewer-delta.md`: chiede solo ciò che il brief non stabilisce sulla nuova richiesta;
- il brief writer restituisce solo voci aggiunte o cambiate; un programma le fonde (`mergeBrief`): una voce con un ID esistente lo sostituisce al suo posto; una nuova deve continuare la numerazione della sezione (`R-n`, `G-n`, `X-n`, `N-n`, `Q-n`) e va in fondo; ogni altra voce resta identica byte per byte; ogni voce cita solo turni della nuova trascrizione e porta `interview: <brief>.<n>`. Una fusione che viola queste regole, o un brief rifiutato dai controlli, torna al writer con le ragioni; il brief su disco cambia solo con una fusione che regge;
- G1 riparte sul brief fuso (la conferma è legata al suo hash);
- l'IR writer (con `prompts/ir-delta.md`) restituisce file nuovi e modifiche ai file esistenti: un programma rifiuta un file nuovo che ne sovrascrive uno esistente, apre la versione **minor** successiva di ogni file congelato che modifica, applica le operazioni come del writer, poi link e controlli. `change.irs` elenca i file nuovi e le nuove versioni, nell'ordine in cui la luce verde li congelerà;
- limiti: una sola intervista incrementale per brief alla volta; una major è sempre della persona (`ir bump`).

**Verify** (0113): blocca il layer deterministico di G2 sul draft, gli scenari del draft nell'interprete (`scenario/fails`) e il replay delle sue operazioni (`ir/replay`); i finding dei giudici sono consigli, ognuno con l'indicazione se un programma ne ha controllato l'evidenza. Le domande del reviser e i guess di G2 sugli IR del flusso arrivano come `waiting.questions` (`act: question.close`) prima di Verify. Verify ha risultato `{at, hash, ok, blocking, advisory, machineMs}`.

### 6.4 Flusso B

Avvio: `flow.start {mode: "code", target, diff | diffFile, intent?, blind?, ir?, branch?, worktree?}` (CLI `sherpa flow code <target> <patch>|--diff-file <file> [--intent] [--blind] [--ir] [--branch] [--worktree <dir>]`). `ir` serve quando il lock non sa dire a quale IR appartiene il codice; `blind` è il braccio cieco di E1 (il lettore riceve solo IR e intento).

**Il diff e i byte su disco** (`src/core/change/change.ts` `startChange`, `src/core/backport/loop.ts` `openChange`, `src/core/backport/code.ts`):

- I percorsi del diff sono **relativi alla radice del target** (`root` del manifest del pack, di default `generated/<target>`), con o senza i prefissi `a/` e `b/`: `+++ b/Sources/NotesFeature/NoteEditModel.swift`. Un percorso che comincia con la radice del target è accettato e ridotto (`filesOfDiff`), ma solo senza worktree.
- **Senza worktree il motore non applica il diff.** Lo salva in `.sherpa/changes/CH-n/diff.patch` e lo usa per sapere quali file e quale IR la modifica tocca, e per il diff reader; i controlli (`check`) leggono **i byte che sono su disco** in `generated/<target>/`. La modifica deve quindi essere già scritta nei file quando il flusso parte, e restarci fino alla luce verde. È ciò che fa `test/ide-client.test.ts`: scrive il file, poi chiama `flow.start` con il diff.
- **Con `worktree`** il motore crea il worktree da `HEAD` (non dalle modifiche non committate) e vi applica il diff con `git apply --directory=<radice del target>` (`start.patch`). La base della modifica è quindi il codice committato.
- **I file della persona sono tenuti** (S1-05): un flusso senza worktree dichiara `in-change` le unit model che tocca (nel record del codice a mano, `note: "held by CH-n"`), e registra in `held` l'hash di ogni file all'avvio. Fino alla sua luce verde o alla sua chiusura, `generate` e la luce verde di un altro flusso li lasciano stare; una luce verde rimette i byte del motore solo nei file del proprio flusso (il lavoro in corso di altri è messo da parte nella copia della luce verde e rimesso prima dello scambio, quindi resta com'è). Se un file tenuto cambia dopo l'avvio, i passi che leggono il codice (check, packet della luce verde, luce verde) aspettano: `flow.status` dà `step: "edit-changed"` e `waiting {what: "unblock", why: "your edit changed since the flow started …"}`; la persona riparte, oppure conferma con `flow.next {confirm: true}` (CLI `--confirm`) che i file come sono ora sono la modifica. I metodi avanzati rifiutano con exit 5 (`edit/changed`).
- In nessuno dei due casi il motore serve i "byte del motore" di un file modificato: il lock ne ha l'hash (`content`), non il testo. Dopo una `generate` non committata `HEAD` non coincide con ciò che il motore ha scritto.

Il motore prova i gradini della **scala** in ordine (piano §5.1) e registra l'esito di ciascuno in `change.ladder`:

```
1  token          tutto il diff è un cambio di valore di token? → l'IR non cambia, si aggiorna il file dei token
1b platform-only  nessun cambio di comportamento e la persona dichiara che resta su questa piattaforma
2  backport       intento → scenari → conferma → revise → controlli sul codice → luce verde
3  seed           i byte della persona restano finché passano i controlli dell'IR (hand adopt --rung seed)
4  unit           codice di persone che resta, con motivo e owner (hand adopt --rung unit)
```

I gradini 3 e 4 non sono passi del flusso: sono atti `hand.*` (§6.9).

**Rotta token** (0112, `src/core/change/token.ts`). Ogni file toccato deve essere un'unit `…/lowering-motion-tokens`; il motore riporta i valori cambiati (durate, ritardi, curve) nel file dei token e prova, in una copia (il file dei token del progetto non è mai scritto per la prova, S1-13), che ripianificando con il nuovo file il template rende byte per byte ciò che c'è su disco. Se sì: stato `token`, nessuna conferma di scenari, il flusso va diretto al packet della luce verde; la luce verde applica i valori cambiati dalla persona (`token.edits`, ciascuno `before → after`) al file dei token **com'è in quel momento**, così un altro token cambiato nel frattempo resta, e rigenera entrambi i target. Se un valore che il flusso cambia è cambiato di nuovo nel frattempo, il packet della luce verde è rifiutato (`token/changed`). Altrimenti il gradino è rifiutato con la ragione e si va al backport.

**Backport** (M8, decisioni 0060–0064), passo per passo:

1. **`read`** (macchina): il diff reader, in contesto isolato, produce al più 5 domande nel vocabolario del comportamento, ciascuna con 2–4 opzioni e un default tra esse, senza data/quando/allora, conformi a `packet/language`. Al più 3 letture per Change.
2. **`answer`** (persona): `flow.answer {id, question: "Q1", answer}` per ogni domanda tenuta. Le risposte restano nel record.
3. **`intent`** (persona): `flow.intent {id, text, neutral?, key?}`. L'intento è scritto con parole della persona; è rifiutato con `intent/copied` se riprende 8 parole consecutive dal lettore (salvo citazioni della domanda). È una decisione firmata nel log dell'IR, di una persona qualunque (0178); per il conteggio è un'interazione. `neutral: true` dice che la persona non intende cambiare comportamento. Apre un nuovo **giro**.
4. **`scenarios`** (macchina): lo scenario writer, che vede solo intento e vocabolario, propone scenari in una copia; **C1** tiene solo quelli che falliscono (o non possono girare) sull'ultima versione congelata, gli altri sono scartati come non discriminanti. Se almeno uno resta, apre una versione minor del draft.
5. **`confirm scenarios`** (una persona qualunque): conferma il packet degli scenari (intento + scenari nuovi in parole), una risposta legata al suo hash; i nuovi scenari ricevono il `lock`.
6. **`revise`** (macchina): il reviser scrive la patch del draft.
7. **`check`** (macchina, in una copia): l'IR in bozza è messo in scena come congelato con gli oracoli calcolati dal motore; template e dati si riscrivono, le unit di modello tengono **i byte della persona**; build e test. **C2**: gli scenari nuovi sul codice della persona devono tenere; **C3**: gli scenari esistenti devono tenere; **cammini**: i 30 cammini dell'IR in bozza sul codice della persona. Prima ancora, il draft deve passare i suoi scenari.
8. **Divergenze** (persona): il primo passo divergente di ogni scenario, raggruppato per causa (stesso schermo/stato, stessa azione, primo campo diverso): **una domanda per gruppo**, in una frase ("In questa situazione il codice fa X; secondo l'intento confermato dovrebbe fare Y. Quale vale?"), con tre risposte via `flow.resolve`:
   - `code`: vale il codice, l'intento si estende → nuovo giro dal passo 3;
   - `intent`: vale l'intento, il codice ha un bug che l'esperto correggerà;
   - `platform`: solo su questa piattaforma (hook o `variance`, mai la specifica condivisa).
   Il default è `intent`. Esito di `check`: build fallita → `disagree`; nessun gruppo → `ready` (se c'è un draft) o `neutral`; C2 fallito → `disagree`; altrimenti `diverged`.
9. **Luce verde** (§6.6), poi **G4**.

**Uscita verso un exception packet.** Al 4º giro (`limits.changeRounds`, 3), oltre 8 domande in tutto (`limits.changeQuestions`: lettore, divergenze e domande del reviser sull'IR), alla 5ª proposta di scenari o alla 5ª revisione, oppure subito se il codice cambiato non è di una feature (il ciclo fa il backport solo in una feature) o appartiene a più feature (`src/core/backport/loop.ts:82-84`), il flusso emette un exception packet in parole (perché, che cosa resta aperto, le opzioni) e aspetta `flow.decide {choice}` da una **persona**: `freeze` (S1-06: senza draft lo stato è `neutral`, e la luce verde tiene la modifica su questa piattaforma o la mette da parte, come per ogni modifica neutra; su un draft di un flusso di specifica lo stato è `revised` e Verify gira di nuovo; su un draft di un flusso di codice `ready`, e i gruppi aperti diventano `intent`, cioè bug del codice), `close` (riporta i draft del flusso alla loro ultima versione congelata, con un'operazione registrata, e chiude il flusso) o `park` (stato `parked`: il flusso tiene i suoi draft e i suoi file, un altro flusso sullo stesso IR è rifiutato e lo nomina; `flow.resume`, o `flow.next`, lo riporta alla decisione, S1-14).

**Modifiche neutre e destino del codice a mano** (`fate`):

| Stato del flusso | Destini ammessi | Che cosa fa la luce verde |
|---|---|---|
| `ready` (un backport) | `absorbed` | il codice a mano è **assorbito**: per ogni unit di modello toccata la cui chiave cambia con il nuovo IR, il lock registra i byte della persona come contenuto, così la rigenerazione parte da essi (minimal diff); le unit che il nuovo IR non tocca tornano ai byte del motore |
| `neutral` | `platform-only` (ragione `neutral`, default, o `platform-quirk`) oppure `discarded` | `platform-only`: la modifica diventa un'unit di codice di persone con quella ragione, adottata con la chiave della luce verde; nessuna rigenerazione; G3 solo sul target editato. `discarded`: tornano i byte del motore |
| `token`, flussi A | nessuno | — |

Il destino si sceglie sul `flow.next` che prepara il packet della luce verde (`fate`, `reason`) o su `flow.greenLight`; senza indicazione vale la scelta del motore (vedi l'Appendice A per una sottigliezza).

**Backport prima dei controlli** è sempre rifiutato, e C2 blocca: B arriva a `green-light` solo da `ready`, `neutral` o `token`.

### 6.5 Flusso B, sequenza tipo via server

```
flow.start {mode: "code", target: "ios", diff: "<unified diff>"}      → CH-3, phase diff
flow.next                                                            → read (diff reader)
flow.status  → waiting {act: flow.answer, questions: [{id: Q1, by: reader, …}]}
flow.answer {id: "CH-3", question: "Q1", answer: "2"}
flow.status  → waiting {act: flow.intent}
flow.intent {id, text: "<parole della persona>", key: "~/.ssh/id_ed25519.pub"}
flow.next                                                            → scenarios
flow.status  → waiting {act: flow.confirm, confirm: scenarios, packet: sha256:…}
flow.packet {id} (mostra) ; flow.confirm {id, packet}
flow.next → revise ; flow.next → check
flow.status  → (eventuale) waiting {act: flow.resolve, questions by divergence}
flow.next                                                            → green-light-packet
flow.status  → waiting {act: flow.greenLight, packet: sha256:…}
flow.greenLight {id, packet}                                         → freeze, generate ios+android, G3
flow.next                                                            → ready (G4) → phase done
```

`scripts/ide-client.ts` è un client senza CLI che esegue esattamente questo ciclo (senza lista di passi); `test/ide-client.test.ts` lo fa girare su una copia del sample, con ogni atto via server.

### 6.6 La luce verde: l'unica approvazione del flusso (0183)

**Il packet della luce verde** (`flow.greenLightPacket`, o `flow.next` al passo `green-light-packet`) prepara tutto **in una copia** del progetto, e racconta in parole che cosa succederà: ciò che è stato chiarito nel flusso, ogni IR e versione che congelerà, il destino del codice a mano; il suo hash è ciò a cui si dà la luce verde. Nella copia, in ordine:

1. G2 (i suoi programmi) e freeze di ogni IR non congelato di `irs`, in ordine (domain, port, feature, composition); il verdetto della policy in shadow;
2. **dipendenti**: se un provider cambia versione, ogni dipendente fuori da `irs` riceve un bump allo stesso livello (major per major, altrimenti **minor**, decisione 0160/0111), il range è spostato, poi G2 e freeze;
3. il file dei token, se c'è;
4. il destino del codice a mano;
5. generazione di ogni target configurato (salvo `platform-only` e `discarded`);
6. G3 di ogni IR il cui code hash non ha un verdetto;
7. G4 di ogni composition congelata (non con `platform-only`); un G4 che fallisce ferma la preparazione.

Il testo del packet ha queste sezioni, in quest'ordine (S2-04, 0186): ciò che il cambiamento fa (l'intento nelle parole della persona); **ciò che è stato chiarito** durante l'iterazione, ogni domanda con la sua risposta e la sua **provenienza** (la risposta di una persona, un'affermazione del brief, una regola del team, una convenzione, il decision log, un pack, il controllo di un programma, o il default preso come assunzione); ciò che la luce verde congela e genera, e ciò che i programmi controllano dopo (G3, G4); il verdetto della policy; **ciò che nessun giudice ha letto** (gli elementi senza origine, e una composition, che nessun giudice legge). Le domande e le risposte che nominano elementi per ID restano nei riferimenti. L'oggetto ha `clarified` e `unread`, che entrano nell'hash: un'altra risposta è un altro packet. **Nessuna domanda aperta**: il packet non si prepara e la luce verde non si dà finché sul flusso resta una domanda aperta (del brief, del reviser, di un giudice o del flusso stesso): `packet/open-question`.

Dopo la luce verde girano solo programmi (S2-05, 0187): nessuna persona agisce, e G3 registra un verdetto di programma che nomina il flusso e la sua luce verde. Se un programma fallisce mentre il packet della luce verde viene preparato o applicato (generazione, build, test, un layer di G3 o G4, codice diverso da quello preparato), il progetto non cambia (S1-02) e il flusso riceve una domanda (`F-n`, `by: failure`) che dice cosa è fallito e chiede cosa cambiare: la specifica (`spec`: il fallimento diventa un finding confermato da una persona sulla bozza, il reviser lo corregge, poi Verify), il codice delle persone (`hand`) o il pack (`pack`); per `hand` e `pack` il flusso aspetta `flow.next`. Il codice di una persona che il nuovo codice riscriverebbe (T2) è una domanda per file: `keep` (il codice resta, cambia la specifica), `accept` (il codice rigenerato lo sostituisce, alla prossima preparazione) o `adapt` (la persona lo cambia, poi `flow.next`). `hand.decide` resta solo fuori dai flussi.

Sherpa propone la luce verde solo quando è pronta (S2-06, 0188): nessuna domanda aperta, Verify passato sulle bozze, i layer deterministici di G2 passati, ogni finding dei giudici diventato una domanda a cui una persona ha risposto, e il criterio di alta confidenza. Finché il valutatore indipendente non esiste (S4-11) e il criterio non è misurato (S5-06), il criterio è prudente: la policy, in ombra, non ha condizioni che falliscono oltre a "non misurato". Ogni condizione che fallisce diventa una domanda del flusso (`E-n`): "il valutatore non ha potuto confermare che …; è voluto?". Finché non ha risposta il flusso aspetta e dice perché; con "sì" il packet viene preparato di nuovo e riporta la risposta, con "no" la bozza torna al reviser e poi a Verify. La policy non approva mai: fa solo chiedere di più.

Prima che una modifica al codice resti su una sola piattaforma (S2-07, 0189): quando la specifica congelata regge sulla modifica (un flusso `neutral`), un passo `cross-platform` chiede a un modello se la modifica aggiunge qualcosa che un utente nota, lo dice in parole neutrali rispetto alla piattaforma e propone come la specifica lo direbbe, con il modo di ogni piattaforma (per esempio un feedback tattile al salvataggio: `UIImpactFeedbackGenerator` su iOS, `HapticFeedbackConstants` su Android). La persona accetta (il flusso diventa un backport della proposta: una bozza, il reviser, i controlli sul codice, Verify, la luce verde) o rifiuta (la modifica resta su questa piattaforma, `platform-only`). Se il vocabolario dell'IR o dei pack non può dirlo, l'estensione proposta è registrata in `.sherpa/followups/<CH>.yaml` per le persone e non viene mai applicata.

Tornano dalla copia solo le cache (unit, chiamate) e il run log, marcato `staged: true`. Ogni packet che un flusso prepara (G1, scenari, luce verde) è tenuto con il flusso, per hash: `.sherpa/changes/CH-n/packets/<hash>.md` (il testo esatto mostrato) e `.json` (l'oggetto), committati; `flow.packetText {id, hash}` lo rilegge anche dopo un riavvio. Un atto su un hash che il flusso non ha mai preparato è rifiutato (`packet/unseen`, S1-12). Il packet dice, per ogni file della modifica della persona, che cosa ne sarà (`fates`, S1-06): `kept` (resta, codice di persone su questa piattaforma), `start` (il modello lo riscrive partendo da ciò che la persona ha scritto: la sua unit è cambiata con la specifica), `reverted` (torna il file del motore: la specifica non cambia ciò che fa, e la modifica non resta). Per Spec e create, la luce verde è rifiutata finché Verify non è passato.

**L'atto** (`flow.greenLight`): ripete la preparazione dalle cache, rifiuta un hash diverso da quello mostrato (exit 5, `packet/stale`: `flow.next` prepara di nuovo il packet), scrive **un solo record** `GL-<CH-n>-<n>` (§2.8: il flusso, l'hash del packet, ogni IR con versione e hash, i target, il brief confermato, le decisioni) come atto di una persona qualunque, poi **applica tutto in una nuova copia del progetto** (0180), solo con programmi: G2 passa perché la luce verde nomina l'IR e il suo hash, freeze per IR, dipendenti, token, destino del codice a mano, generazione, e G3 sul codice: per ogni code hash nominato nel packet i programmi di G3 devono passare e il motore registra un verdetto in `.sherpa/verdicts/` (se un code hash non coincide, o G3 fallisce, la luce verde è nulla e il flusso torna all'iterazione). Su un'app di test con 4 IR e 2 target, un atto produce 1 approvazione e 8 verdetti G3. Solo se ogni passo riesce i file cambiati entrano nel progetto **in un unico passo registrato**: copiati in `.sherpa/changes/CH-n/apply/`, poi un journal che li nomina, poi rinominati uno per uno (prima il record del flusso). Prima dello scambio il codice a mano del flusso è copiato in `.sherpa/changes/CH-n/before-apply/`. Se qualcosa fallisce, il progetto resta identico byte per byte e `outcome` dice perché; la luce verde si può chiedere di nuovo. Un processo che muore dopo il journal lascia uno scambio che il prossimo scrittore completa; prima del journal, il progetto è com'era. In caso di successo `result.applied = true`, `made` registra ciò che il flusso ha congelato, e lo stato diventa `result`; il passo `ready` esegue poi G4 su ogni composition congelata che contiene gli IR del flusso e chiude il flusso a `done`.

**Uno scrittore alla volta** (S1-04): un comando che scrive, e ogni scrittura di `sherpa serve`, tiene `.sherpa/.lock`; un altro scrittore si ferma con exit 4 e i dati di chi lo tiene, le letture non aspettano. Ogni file è scritto in un file temporaneo e poi rinominato: o è intero o è quello di prima. I log (run log, log delle operazioni) sono aggiunti a righe intere: un'ultima riga senza fine, come la lascia un processo morto a metà, non è un record; chi legge la ignora e l'aggiunta successiva la taglia. Ogni passo lungo, fermato a una chiamata a modello o a una scrittura, riprende con `flow.next` (o l'atto di nuovo) e arriva alla stessa fine di un'esecuzione mai fermata: stessi file, nessuna chiamata pagata due volte (S1-00, `test/resume.test.ts`).

### 6.7 Indietro, rebase, annullamento, costi, i tre numeri

**`behind`.** Un flusso è indietro quando un IR congelato che non ha congelato lui stesso si è mosso (versione nuova, hash cambiato, versione sparita rispetto a `base.frozen`, escluso `made`), o quando il branch base è avanzato (se il flusso usa un branch). Il controllo gira a ogni passo; `flow.status` lo dice ma non scrive nulla (S1-03): è il passo successivo (`flow.next`, `flow.rebase`) a registrarlo. Un flusso finito (`done`, `closed`) non è mai indietro. Effetti: le conferme degli scenari non contano più, la luce verde è annullata (il suo record va in `.sherpa/changes/CH-n/voided/`), un packet preparato (`asked`) è nullo; `flow.status` dà `step: "rebase"`, `waiting.act: "flow.rebase"` e `behind` con la ragione. `flow.rebase {id}` prende la nuova base e riporta il flusso al primo atto perso (scenari da confermare, o il packet della luce verde); dopo una luce verde applicata va a `ready`, e la luce verde delle versioni congelate dal flusso resta (S1-08). Una nuova luce verde salta gli IR già congelati. Un flusso tiene il suo IR finché la sua luce verde non è applicata o il flusso non è chiuso: un secondo flusso sullo stesso IR è rifiutato (S1-09). Un flusso di creazione ha come base ciò che è congelato quando parte (nulla, per una nuova app); i suoi freeze sono lavoro suo, non uno spostamento della base.

**Branch e worktree.** `branch: true` fa `git checkout -b change/CH-n`. `worktree: <dir>` fa `git worktree add -b change/CH-n <dir> HEAD`, applica il diff lì (in `start.patch`) e il flusso **vive nel worktree**: i passi successivi vanno a un secondo server avviato su quella cartella (§9.10). Il worktree nasce dall'ultimo commit: se sotto `.sherpa/` o nella cartella del target ci sono file non committati (esclusi quelli della modifica stessa) l'avvio è rifiutato e li nomina (`worktree/uncommitted`); la base del flusso è calcolata nel worktree. L'albero principale tiene uno **stub** del record (`status: "elsewhere"`, `worktree`) che tiene l'IR e l'ID del flusso; `flow.status` sullo stub dice dove vive il flusso (S1-10). Il motore non fa mai merge e non rimuove worktree.

**Annullamento.** `rpc.cancel` su un passo lungo lo ferma: Verify, packet della luce verde, luce verde e ready si fermano tra le loro parti (eccezione `ChangeCancelled`, exit 4) e il flusso resta all'ultimo passo completato; gli altri passi (lettura, scenari, revise, check, intervista, G1, writer) si fermano alla prossima chiamata a modello o al prossimo tool. `flow.next` riesegue il passo; le chiamate già risposte sono in cache.

**Costi.** Il totale speso da un flusso è sempre visibile: `flow.status` e ogni evento `progress` portano `spentUsd`, ai prezzi della config, comprese le preparazioni in copia (S1-16). `budgets.change` (`soft`, `hard`, `softHighRisk`, `hardHighRisk`; nessun default: senza la chiave non c'è tetto, OD-11) è controllato prima di ogni passo di `flow.next`, con la coppia high-risk per un IR high-risk. Raggiunto un tetto, il passo si ferma con exit 3 e un evento `waiting` (la persona decide se continuare). I budget `run`/`ir`/`gate` di ogni chiamata restano validi (pausa, exit 4).

**I tre numeri** (`flow.cost {id}` → `{change, costUsd, machineMinutes, people}`; `flow.count {id}` → `{decisions, interactions, humanMinutes, items}`):

- **dollari**: somma delle chiamate non in cache del run log `CH-n`, ai prezzi della config;
- **minuti macchina**: durate degli eventi non-chiamata più le latenze delle chiamate non in cache, preparazioni comprese;
- **persone**: *decisioni* (la luce verde, e una decisione su un exception packet) e *interazioni* (il brief confermato a G1, gli scenari confermati per giro, gli intenti, le risposte al lettore e alle divergenze, le domande del reviser sull'IR principale), con i **minuti umani** stimati dagli intervalli tra ciò che è stato mostrato e la risposta, ciascuno al più 15 minuti (stima per eccesso).

### 6.8 Il record di sessione (ChangeRecord)

`.sherpa/changes/CH-n.yaml`, scritto solo dal motore (l'intestazione dice di non modificarlo). Campi (`src/core/backport/change.ts:97-155`):

| Campo | Significato |
|---|---|
| `id` | `CH-n`, il successivo al più alto esistente |
| `mode` | `create`, `spec`, `code` |
| `entry` | `interview`, `interview-delta`, `drafts`, `intent`, `refactor`, `diff` |
| `target` | il target editato (`""` in spec e create) |
| `ir`, `irs` | l'IR principale; i file che il flusso crea o cambia, in ordine di freeze |
| `from` | l'ultima versione congelata (`""` per una creazione) |
| `brief`, `transcript` | il brief; la trascrizione incrementale `<brief>.<n>` |
| `opened`, `arm`, `given`, `files` | apertura; braccio `reader` o `blind`; l'intento di una riga; i file del diff |
| `status` | `open`, `intent`, `scenarios`, `behavior`, `revised`, `diverged`, `disagree`, `ready`, `neutral`, `exception`, `closed`, `token`, `result`, `behind`, `done` |
| `reads[]` | `{n, at, kept, refused, withheld}` delle letture del diff reader |
| `questions[]` | `{id, by: reader\|divergence\|exception, question, options, default, about?, cites?, group?, answer?, answeredAt?}` |
| `intent` | `{text, decision, neutral, at}` |
| `rounds[]` | giri: `{n, intent, proposals, added, dropped, refused, behavior?, revisions, check?, groups}` |
| `exception` | `{reasons, packet, hash, decided?}` |
| `g1` | `{approval, hash, at}`: l'approvazione del brief, una decisione del flusso |
| `asked` | il packet preparato per una firma: `{what: brief\|behavior\|result, packet, at, fate?, reason?}` |
| `steps[]` | i passi macchina fatti |
| `cause` | ciò che ha fermato l'ultimo passo |
| `base` | `{at, frozen: {id@version: hash}, branch?, commit?}` |
| `branch`, `worktree` | |
| `route`, `ladder[]`, `token` | la rotta (`token`, `platform-only`, `backport`, `neutral`), i gradini provati, la modifica di token |
| `verify` | l'ultimo Verify |
| `result` | `{hash, by, at, signer, signature, fate, reason?, approvals[], frozen[], applied}` |
| `shown`, `voided[]`, `made[]`, `before` | istanti mostrati; ciò che è stato annullato; ciò che il flusso ha congelato; lo stato prima di restare indietro |
| `outcome` | l'esito in parole |

`flow.show [<id>]` legge uno o tutti i record. Il client legge il record solo per mostrare dettagli: lo stato del flusso è `flow.status`.

**I passi avanzati** restano pubblici per gli script: `flow.open`, `flow.read`, `flow.scenarios`, `flow.packet`, `flow.packetText`, `flow.revise`, `flow.check`, `flow.verify`, `flow.greenLightPacket`, `flow.ready`. Un client normale usa solo `flow.next` e gli atti.

**Alias deprecati `change.*`.** I metodi del protocollo 1.0 restano per una versione come alias di `flow.*` (stessa esecuzione), marcati `deprecated: true` con `replacedBy` in `rpc.describe`. Sono 21 (uno per ogni metodo `flow.*` tranne `next` e `approve`). `change.start` conserva la sua esecuzione 1.0, in cui `intent` è la riga con cui una Change arriva. Da CLI, `sherpa change …` funziona e scrive su stderr che è deprecato. `scripts/change.ts`, `scripts/e1.sh` e `sherpa e1 table` passano da lì.

### 6.9 Il codice scritto da persone

Quando una modifica a mano non torna nell'IR (gradini 3–4 della scala), resta come record firmato (`src/core/hand/`):

- `sherpa hand adopt <file> --target <t> --rung seed|unit [--reason] [--owner] [--key]`: solo unit scritte da modelli, mai template, dati o test. I byte devono passare i controlli; un **seed** richiede anche che una generazione a freddo dell'IR passi, e resta finché passa i controlli dell'IR (poi lascia il posto all'IR: `stale`); una **unit** resta con una ragione (`pack-gap`, `model-capability`, `platform-quirk`, `neutral`; `ir-gap` è rifiutata: è un caso da backport) e un owner, e viene ricontrollata da programma quando i suoi input cambiano. Lock `origin: person`, copia canonica in `.sherpa/units/<target>/files/`.
- `hand declare <file> --target <t> [--note]`: una modifica in corso (`in-change`); passa l'hook git, G3 e G4 la rifiutano finché non è adottata o ritirata.
- **Rinnovo ed escalation**: se il contratto cambia e il codice passa ancora, il programma emette il nuovo record; se fallisce, il motore scrive una proposta ed escala all'owner (exit 3): `hand decide <file> keep|accept|adapt --target <t>` (keep rifiutato se il codice fallisce il nuovo contratto; dopo due keep la terza è rifiutata).
- `hand cap <ir> --target <t>`: una persona accetta più di `limits.personUnits` (2) unit di persone per IR e target; senza, G4 aspetta (`hand/cap`).
- `hand list`, `hand notify`.

Stati di drift per il codice di persone: `person` (corrente), `needs-revalidation` (chiave cambiata), `in-change`, `stale`, `edited` (senza record valido).

---

## 7. La generazione

### 7.1 Pack, template, unit

Un **pack** è una cartella (`packs/<target>/`, copiata nel progetto con `sherpa pack install <target>` in `.sherpa/packs/<target>/`, di proprietà del progetto): `pack.yaml` (il manifest), `templates/` (Mustache), `stubs/` (scheletri per le unit di modello), `skills/` (la guida dell'implementer, la checklist del verifier di G3, guide per kind, `wire.md`, `hooks.md`), `rules/` (regole statiche), `tests/` (i generatori dei test), più gli script degli adapter. Il motore non contiene nulla di una piattaforma.

Una **unit** è un file da produrre. Ogni unit dichiarata nel manifest ha:

| Campo | Valori |
|---|---|
| `from` | `ir`, `type`, `error`, `type.invariants`, `stateMachine`, `useCase`, `screen`, `strings.language`, `app.language`, `app.icon`, `composition.feature`, `workspace` (una per albero) |
| `writer` | `template` (Mustache, byte deterministici), `data` (scritto dal motore da dati: cataloghi testi, vettori, icone), `model` (l'implementer scrive il corpo a partire dallo stub) |
| `kind` | il tipo di unit (`machine`, `screenModel`, `screenView`, `useCase`, …), che sceglie la guida |
| `test` | se l'unit è un test |
| `when` | condizioni: `usesWire`, `viewTests`, `hasHooks`, `optional`, e condizioni di progetto (form app o library, capacità…) |
| `hosted` | il file vive nel progetto dell'app (test host iOS) |

Lo slice di contesto che riceve l'implementer è costruito da programma: la parte dell'IR che l'unit implementa, gli elementi richiesti, lo stub, le guide pertinenti, gli stub delle altre unit dello stesso IR, la trace degli elementi, e il file precedente se esiste.

### 7.2 Piano, chiave di unit, lock

`sherpa generate --target <t> --plan` (RPC `generate.plan`) elenca le unit con stato e chiave, senza scrivere né chiamare. La **chiave** di un'unit:

- template: hash di `{template, scope (i dati che il template legge), versione del pack, path}`;
- model: hash di `{slice, stub, versione del pack, path, implementer (modello, effort), wire, hooks, guide}`, divisa in due metà registrate nel lock: `inputs` (ciò che cambia il significato: slice, stub, path) e `process` (ciò che cambia solo il modo: pack, modello, guide).

`generate.run` scrive solo le unit la cui chiave è cambiata; se una chiave non cambia, i byte non cambiano e nessun modello viene chiamato. La **reuse** (`sherpa generate --target <t> --reuse <cartella>`, RPC `generate.reuse`) copia da un altro albero le unit di modello la cui chiave coincide, senza chiamate (utile per un worktree o una copia).

Un lock in un formato precedente a M6a è rifiutato: non c'è migrazione (OD-30).

### 7.3 Gli stati di un'unit

Da `drift.check` e dal piano (`src/core/generator/drift.ts`):

| Stato | Significato | Che cosa succede |
|---|---|---|
| `current` | chiave e contenuto coincidono | nulla |
| `revalidate` | è cambiata solo la metà `process` della chiave (modello, guide, versione del pack) | si rieseguono i controlli sui byte esistenti senza chiamare un modello; se passano, `validatedUnder` si aggiorna e il file non cambia (D3) |
| `stale` | è cambiata la metà `inputs` | l'unit si riscrive (minimal diff: l'implementer riceve il file precedente) |
| `stub` | contiene ancora il marcatore dello stub | si scrive |
| `missing` | il file non c'è | si scrive |
| `edited` | il contenuto su disco non è quello del lock | **drift**: G3/G4 rifiutano; `--restore` lo riporta |
| `in-change`, `person`, `needs-revalidation` | codice di persone (§6.9) | |
| `unknown` | (solo drift) un file nell'albero che nessuna unit dichiara | |

`sherpa drift [--target] [--restore]`: exit 1 quando un file è modificato, mancante o sconosciuto. `--restore` rimette solo i file `edited` o `missing` che si possono ripristinare (byte di template o dalla cache delle unit).

### 7.4 Il loop di controllo e riparazione

Per ogni unit scritta da un modello:

```
implementer scrive ──► check: format ─► rules ─► lint ─► build ─► test
                          │ fallisce
                          ▼
                 triage (senza consumare tentativi): l'errore è dell'unit?
                          │
                          ▼
     repair: implementer (limits.implementerAttempts = 3)
           ──► escalationImplementer (limits.escalationAttempts = 2)
           ogni sessione al più limits.implementerTurns (30) turni con gli strumenti
           read_file · write_unit · check · report_spec_gap · report_test_defect
```

`rules` comprende: marcatore dello stub rimasto, header, le regole statiche del pack, gli import consentiti (`deps/allowlist`), origine e contratto dei nomi pubblici, i commenti di traccia `// sherpa:<id>`. Esiti:

- tutte passano → l'unit è scritta e il lock aggiornato;
- l'implementer dichiara una **lacuna della specifica** (`report_spec_gap`, o `gapElement` nella risposta) o un **difetto di un test** (`report_test_defect`) → `generate` esce con 3 (l'IR aspetta una persona);
- tentativi esauriti → escalation, exit 3.

Report: `.sherpa/reports/generate-<target>.yaml` (per unit: stato, tentativi, chi l'ha riparata).

### 7.5 Generazione a freddo e prova a freddo

- `generate --cold` lavora in una copia temporanea, senza cache delle chiamate né delle unit: dice se un modello riproduce oggi il codice da zero.
- `generate --cold --proof [--k <n>] [--units <a,b>]` (RPC `generate.coldProof`): sceglie `k` unit di modello (di default **3**, come vuole la decisione 0073; vedi Appendice A, voce 4) tra i kind `machine`, `screenModel`, `useCase` con una `call`, `screenView`, preferendo quelle più riparate; le rigenera a freddo e controlla che passino gli stessi test. Esito `holds`; report `.sherpa/reports/cold-proof-<target>.yaml`. È la misura di D2.

### 7.6 Build e test

Ogni pack dichiara **adapter** (comandi) per `format`, `lint`, `build`, `test`, e per le fasi di progetto e consegna (`build-app`, `package`, `check`, `declared`, `library-*`). Un comando è una stringa con segnaposti: `{root}` (l'albero generato), `{work}` (`.sherpa/cache/build/<target>`), `{pack}`, `{node}`, `{files}`, `{fileList}`, `{module}`, e le impostazioni del target (`{destination}`, `{gradle}`, `{sdk}`, …). Un segreto arriva solo nell'ambiente, `{secret:<field>}`; un segreto in argv è rifiutato (`pack/secret-in-argv`). Timeout di default 900 s. Le uscite sono lette da righe di protocollo che i test stampano:

| Riga | Chi la stampa | Chi la legge |
|---|---|---|
| `SHERPA-OBSERVED {suite, scenario, step, observed}` | test end-to-end degli scenari | G4 parity |
| `SHERPA-VIEW {suite, scenario, step, tree}` | test di view | G3 `view/*` |
| `SHERPA-CONTRACT …` | test di contratto del port | G3 `contract/*` |
| `SHERPA-DECLARED …` | build dell'app o della libreria | G4 `project/*`, `library/*` |
| `SHERPA-CHECK …` | controlli locali di rilascio | G5 `local/*` |
| `SHERPA-ARTIFACT {path}` | `package` | G5 `g5/package` |

**Strumenti.** Il pack Android scarica Gradle **8.11.1** con sha256 fissato (`sherpa tools ensure`), in una cache `SHERPA_CACHE` o `~/.cache/sherpa`; l'SDK Android e Xcode sono impostazioni di macchina.

**Le versioni dei pack 0.3.0:**

| | iOS | Android |
|---|---|---|
| Piattaforma | iOS 17.0 | minSdk 26, compileSdk 35, targetSdk 36 |
| Linguaggio | Swift 6.0 | Kotlin 2.0.21, AGP 8.9.1, JVM 17 |
| Tool | Xcode 27.1 | Gradle 8.11.1 |
| UI | SwiftUI | Jetpack Compose |

### 7.7 I test di view

Con `viewTests: true` (o una lista di target), i pack generano test che leggono l'**albero di accessibilità reale** dell'UI e lo confrontano con ciò che l'interprete calcola (`ir.views`): nodi visibili, etichette, stato abilitato, ordine.

- **iOS**: i test girano **ospitati** nel progetto dell'app, in un test host (`App/TestHost/<Module>ViewTests/`: `ViewTests.swift`, `views.json`, `vectors.json`). Per leggere l'albero, il test host abilita l'automazione di accessibilità con `_AXSSetAutomationEnabled` caricata da `libAccessibility`: è un'**API privata**, ammessa solo nel test host (le unit sono marcate `hostOnly`). G4 `project/private-api` scansiona sorgenti e prodotto dell'app e rifiuta l'API fuori dal test host.
- **Android**: Robolectric, in `src/test` del modulo della feature.
- Entrambi stampano `SHERPA-VIEW {suite, scenario, step, tree}`; G3 deriva `view/missing`, `view/hidden`, `view/label`, `view/enabled`, `view/order`, `view/extra`, `view/unobserved`, e `view/host` quando il target non ha dove ospitarli (una libreria iOS).

Misura: sui 5 difetti di vista seminati (in `test/`), i test di view li trovano tutti e 5 su entrambi i target (§11).

### 7.8 Che cosa dichiara un pack

Il manifest (`pack.yaml`, schema `schemas/pack.schema.json`; riferimento `docs/packs.md`, ora allineato: vedi Appendice A, voce 19) dichiara:

- `target`, `version`, `platform` (versioni minime, linguaggio, tool);
- `units` (§7.1), `modules` (come si chiamano i moduli per IR), `layout`;
- `adapters` (comandi, §7.6), `settings` (i campi del target con scope, §8.1), `release` (`checks`, floors), `deliver` (le forme offerte: `app`, `library` con `shape` e i suoi check), `floors` (regole datate);
- `profiles` (come abbassa ogni regola di lowering dei profili), `capabilities` e `data` (come abbassa ogni capacità e tipo di dato: chiavi di Info.plist o permessi del manifest, dichiarazioni di privacy), `icon`;
- `marks` (lo schema dei mark L3), `names` (i pattern di nomi di API di piattaforma vietati in L0), `deps` (import consentiti), `guides` per kind, `viewTests` (`host`, `hostOnly`), `hostIds`;
- la sua versione entra nelle chiavi di unit e nel fingerprint G0.

---

## 8. Target, impostazioni, segreti, rilascio

### 8.1 Gli scope delle impostazioni

Ogni campo di un target ha uno **scope** dichiarato dal pack, che dice dove vive (decisione 0153, M16):

| Scope | Dove vive | Esempio | Chi lo scrive |
|---|---|---|---|
| `identity` | il release record firmato (`.sherpa/release/<app>/`) | team, app ID, certificato di upload | `target link` con firma di un owner |
| `project` | `config.settings.<target>` (nel repo) | dispositivi supportati | `target link --per-project` |
| `machine` | `~/.config/sherpa/machine.yaml`, o `projects/<hash del root>.yaml` | simulatore, SDK, Gradle, keystore | `target link` |
| `person` | `settings.yaml`, `targets.<t>.<field>` | ID della chiave App Store Connect | `target link` |
| `secret` | solo un riferimento (`keychain:`, `env:`, `file:`) nelle impostazioni della persona | password del keystore | `target secret` |

Ogni campo si può anche dare con una variabile d'ambiente `SHERPA_<TARGET>_<FIELD>[_<ENV>]`. Un campo può variare per ambiente (`perEnv`, `--set appId@debug=…`), essere fornito da un tool (`provide: tool`, come Gradle) o avere un default. Un valore nello scope sbagliato è rifiutato (`settings/out-of-scope`); un campo che il pack non dichiara pure (`settings/unknown`). Il release record vince su tutto il resto per l'identità, salvo `SHERPA_IDENTITY_OVERRIDE=1`. Per un campo di scope `project` (un input della generazione, come `devices`) la variabile conta solo se il comando gira con `--allow-env` (anche `sherpa serve --allow-env`), e `target show` la segna come `override`: senza, vale solo `.sherpa/config.yaml`, così una variabile rimasta in una shell non riscrive il codice generato (S0-10, OD-19).

**Campi iOS** (pack 0.3.0): `destination` (machine), `team` (identity), `signing` (identity), `appId` (identity, perEnv), `devices` (project), `profile` (machine), `signingIdentity` (machine), `ascKey` (secret), `ascKeyId` (person), `ascIssuer` (person).

**Campi Android**: `sdk` (machine), `gradle` (machine, fornito dal tool), `appId` (identity), `uploadCert` (identity), `keystore` (machine), `keyAlias` (machine), `keystorePassword` (secret), `keyPassword` (secret).

Comandi:

- `sherpa target show [<t>] [--app] [--env] [--group]`: i valori risolti, con fonte e scope (i segreti appaiono solo come riferimento);
- `sherpa target link <t> --set <field>[@<env>]=<value> … [--app] [--per-project] [--key]`: scrive ogni campo nel suo scope; se tocca un campo `identity`, scrive una nuova versione del release record firmata (exit con `{written, record?}`);
- `sherpa target unlink <t> <field>[@<env>] …`;
- `sherpa target secret <t> <field> (--ref <ref> | --prompt)`: registra il riferimento; con `--prompt` (solo CLI) chiede il valore e lo salva nel portachiavi; via RPC solo `ref`;
- `sherpa target check [<t>] [--app] [--env debug|release] [--online]`: verifica che ogni campo richiesto sia risolto e i controlli locali passino (exit 0/1/3).

### 8.2 I segreti

- Un segreto non è mai un valore nel repo, nella config, in un parametro RPC o in un log. È un **riferimento**: `keychain:<servizio>/<account>`, `env:<VARIABILE>`, `file:<percorso>`.
- Al momento di eseguire un tool, il motore risolve il riferimento e passa il valore **solo nell'ambiente** del processo figlio. Il redattore registra il valore come segreto, così non può comparire in un prompt (la chiamata a modello sarebbe rifiutata) né in un evento.

### 8.3 Il release record

`.sherpa/release/<composition>/NNNN.yaml`, una catena firmata da una persona del file degli approvatori (namespace `sherpa-release`):

Forma (schematica, non un file del sample, che non ha record):

```yaml
version: 3
previous: sha256:…               # hash della versione precedente
app: notes.app
release: {version: 1.2.0, build: 14, surface?: …}    # surface: solo libreria
targets:
  ios:     {team: …, signing: …, appId: {release: …, debug: …}}
  android: {appId: …, uploadCert: …}
signedBy: <fingerprint>
signature: …
```

Ogni versione contiene lo stato intero. Il numero di build è monotono (al più 2.1e9: il massimo di Android). Senza record l'identità è un segnaposto (`local.sherpa.<slug>`, versione 0.0.0) che compila in debug e non passa G5 (`release/unlinked`).

- `sherpa release cut <app> <version> [--key]`: una nuova versione con build +1;
- `sherpa release propose [<app>]` (solo libreria): la versione minima dalla superficie pubblica (`api.json`) confrontata con l'ultima rilasciata: un elemento tolto o cambiato è major, uno nuovo minor;
- `sherpa release show [<app>]`: testa, storia e problemi.

### 8.4 G5 e le soglie degli store

G5 è descritto in §5.7. Le **soglie** (floors) dei pack 0.3.0:

| Pack | Soglia | Dal |
|---|---|---|
| iOS | `sdk-27` (build con l'SDK di iOS 27) | 2027-04-01 |
| iOS | `min-ios-13` (iOS 13 o successivo) | 2026-01-01 |
| Android | `target-api-36` | 2026-08-31 |
| Android | `target-api-37` | 2027-08-31 |

Controlli locali (`release.checks`): iOS `signing` (lo script `check-signing.mjs` del pack, con `{signing}` e `{team}`); Android `upload-key` (`check-keystore.mjs` legge il keystore con la password passata nell'ambiente come `SHERPA_STORE_PASSWORD`, e ciò che stampa deve essere uguale al campo d'identità `uploadCert`: `equals: uploadCert`). Il controllo periodico del server avvisa quando una soglia scade entro 90 giorni o un materiale di firma entro 30 (§9.9).

### 8.5 Consegna: app o libreria (M17)

Un target consegna o un'**app** (default) o una **libreria** che un'altra app consuma. La forma si decide in ordine: `config.delivery.<target>`, poi il `delivery` del brief (approvato a G1), poi `app`. Se config e brief non coincidono: `delivery/mismatch` (G4). Se il pack non offre la forma: `delivery/unsupported`. `sherpa delivery show [<app>]` dice per ogni target `{form, source, offered, brief?, config?}`.

| | iOS | Android |
|---|---|---|
| Forme di libreria | `spm` (pacchetto Swift sorgente): **funziona**; `xcframework`: dichiarata ma **non funziona** (mancano la swiftinterface e il privacy manifest nel pacchetto) | `maven` (AAR in un repository Maven locale): **funziona** |
| Superficie | `api.json`: moduli e dichiarazioni pubbliche (`sherpa library surface <app> --target <t>`) | idem |
| G3 | `g3/build-library`, `library/extra-public`, `library/missing-public` | idem |
| G4 layer 5 | `consumer`: un'app consumer generata compila solo contro la libreria impacchettata; dichiarazioni; sostituzione di un port (`library/override`) | idem |
| G5 | variante libreria: `release/semver`, `release/surface`, `deliver.library.checks`, pacchetto | idem |

Limiti attuali: il confine pubblico/interno **non è imposto dal compilatore** (la superficie si controlla dopo, con `library/*`); nessun test di view su una libreria iOS (`view/host`, non c'è un'app dove ospitarli); la versione dei pack non è stata portata a 0.4.0 come promettevano le decisioni 0156/0157.

---

## 9. Il server e il protocollo

Riferimento completo: `docs/protocol.md` (protocollo **1.1.0**; le tabelle di metodi, eventi ed errori sono generate da `src/server/rpc.ts` con `scripts/protocol.ts`, e `test/protocol.test.ts` fallisce se divergono).

### 9.1 Trasporto

JSON-RPC 2.0: un messaggio per riga su stdio, o un messaggio per frame di testo su WebSocket. I batch sono accettati; una notifica (senza `id`) non riceve risposta.

| | stdio | WebSocket |
|---|---|---|
| Avvio | `sherpa serve --root <progetto>` | `sherpa serve --root <progetto> --port 0 --json --token-file <file>` |
| Indirizzo | stdin/stdout del processo | `ws://127.0.0.1:<port>/?token=<token>`, scritto nel file (mode 0600) e su stderr come `{"url", "port", "token"}` |
| Chi si connette | chi ha avviato il processo | chi presenta il token (`?token=` o `Authorization: Bearer <token>`); token sbagliato o assente: HTTP 401; `Origin` di un altro sito: HTTP 403; una richiesta HTTP normale: 426 |
| Può firmare | sì | solo da loopback (127.0.0.1, ::1) |
| Termina | quando l'input finisce e ogni chiamata ha risposta | SIGINT o SIGTERM |

Opzioni: `--host` (127.0.0.1 di default), `--token` (16 byte casuali in esadecimale di default), `--watch <secondi>` (controllo periodico, 30 di default, 0 per nessuno). Frame di al più 16 MiB.

**Dove si trova il comando `sherpa`.** Il pacchetto è `private: true` (non è pubblicato su npm) e il suo eseguibile è `dist/cli/main.js`, che esiste solo dopo `npm run build` nel repository del motore. Un comando `sherpa` nel `PATH` o in `node_modules/.bin` di un progetto esiste solo se qualcuno ha fatto `npm link` o un'installazione globale dal repository. I modi garantiti di avviare il server sono quindi: `node <repo>/dist/cli/main.js serve --root <progetto>` (dopo il build) e `npx tsx <repo>/src/cli/main.ts serve --root <progetto>` (dai sorgenti, con le dipendenze installate nel repository; è ciò che fa `npm run sherpa`). Il progetto servito (`--root`) può stare fuori dal repository del motore.

### 9.2 Handshake e `rpc.describe`

La prima chiamata di ogni connessione è `rpc.hello`; qualsiasi altra prima riceve `-32002`.

```json
→ {"jsonrpc": "2.0", "id": 0, "method": "rpc.hello", "params": {"protocol": "1.1", "client": {"name": "my-ide", "version": "0.1.0"}}}
← {"jsonrpc": "2.0", "id": 0, "result": {"protocol": "1.1.0", "engine": {"name": "sherpa", "version": "0.0.0"}, "root": "/work/notes",
     "methods": ["approvals.ratify", "…"], "events": ["stage", "progress", "finding", "approval", "waiting", "workspace", "inbox", "release", "log"],
     "reserved": {"methods": {}, "events": {}, "params": {"change": "a later minor version"}},
     "capabilities": {"cancel": true, "progress": true, "versions": true, "signing": "local", "watchSeconds": 30}}}
```

- Il server accetta un client con la **stessa major** e una **minor non superiore** alla sua; altrimenti `-32003` con `data.server`.
- Una minor aggiunge metodi, eventi, parametri opzionali o campi di risultato; una major toglie o cambia. Un client ignora i campi che non conosce.
- `events` in `rpc.hello` filtra i tipi di evento che la connessione riceve.
- `capabilities.signing` è `local` o `none` (connessione non loopback).
- `rpc.describe` restituisce tutta la tabella come dato: metodi con parametri (tipo, obbligatorietà, enum), flag (legge, scrive, lunga, firma, deprecato con `replacedBy`), comando CLI e regole di exit, eventi, errori, nomi riservati. Un client può costruirsi i binding da lì. `rpc.methods` dà solo i nomi.
- **Nomi riservati**: un metodo riservato riceve `-32601` con `data.reserved` (la milestone in cui arriva). Oggi è riservato solo il parametro `change` su ogni metodo che non lo dichiara (per far servire a un solo server anche il worktree di un flusso, in una minor futura).

### 9.3 Chiamate, coda, concorrenza, versioni

- Un metodo che **legge** risponde subito, anche mentre una scrittura gira.
- Un metodo che **scrive** aspetta in **una sola coda** e gira dopo la chiamata precedente, nell'ordine di arrivo; una chiamata fallita non ferma la successiva.
- Parametri nominati come le opzioni del comando; un parametro mancante, del tipo sbagliato, fuori dai valori ammessi o sconosciuto riceve `-32602` con il nome. I percorsi relativi sono relativi al root del progetto.
- **Versioni e scritture stale.** La versione di un artefatto è `sha256:` del suo file (YAML di un IR, brief, record di una Change). `workspace.state`, `ir.read` e `file.read` danno le versioni. Una scrittura che dichiara `base` prende la versione che il client ha letto; quando arriva il suo turno nella coda il server la confronta con quella viva e, se differiscono, rifiuta con `-32001` e `data: {artifact, base, live}` (exit 5) senza scrivere nulla. Con due client (due finestre, un terminale e un editor) è così che uno scopre di essere rimasto indietro.
- **Che cosa è cambiato.** Dopo ogni scrittura, e a ogni controllo periodico, il server confronta i file che sorveglia (`.sherpa/`, tranne `cache/` e `runs/`) e invia `workspace` con i percorsi cambiati, la nuova versione e `by`: l'ID della chiamata o `outside` (un cambio fatto da fuori, per esempio la CLI in un terminale). Il codice generato non è sorvegliato.
- `file.read` legge qualsiasi file del progetto tranne `.git/`, `.sherpa/cache/` e link che escono dal root, al più 4 MiB; un file non di testo arriva in base64.

### 9.4 Annullamento e progresso

- Ogni chiamata riceve un ID di server `c<n>`, che ogni suo evento nomina come `call`; alla connessione che l'ha fatta gli eventi portano anche `request`.
- `rpc.cancel {id: <id della richiesta>}` annulla una chiamata della propria connessione; `rpc.cancel {call: "c7"}` qualsiasi chiamata. Risposta `{call, state}` con `queued`, `running` o `done`.
  - in coda: non parte mai; risposta `-32800` con `data.started: false`;
  - in esecuzione: si ferma alla prossima chiamata a modello, al prossimo tool (un tool in corso riceve SIGTERM), o appena una chiamata al provider in corso non è più attesa; `-32800` con `started: true`, stage `cancelled`;
  - un annullamento è una **pausa** (exit 4): le risposte già ricevute restano in cache e la stessa chiamata, rimandata, riparte da lì; i file già scritti restano;
  - un passo di un flusso si ferma come descritto in §6.7.
- `progress` arriva per ogni voce del run log scritta da una chiamata lunga: chiamate a modello finora, costo finora, passo (evento ed etichetta). I passi di un flusso aggiungono `change`, `step`, `done`, `of`, `what`, `at` all'inizio di ogni parte.

### 9.5 Eventi

Ogni evento è una notifica del metodo `event`, con `params.type`; va a ogni connessione (filtrato dal suo elenco `events`).

| `type` | Quando | Porta |
|---|---|---|
| `stage` | una chiamata che cambia il progetto inizia, finisce, fallisce o è annullata | `call`, `method`, `artifact?`, `phase` (`started`, `finished`, `failed`, `cancelled`), `status?`, `exit?`, `message?` |
| `progress` | una chiamata lunga scrive nel run log, o un passo di un flusso inizia una parte | `call`, `method`, `artifact?`, `calls`, `costUsd`, `step`; per un flusso anche `change`, `done`, `of`, `what`, `at` |
| `finding` | un gate trova qualcosa, o una persona risponde o decide | `gate`, `artifact`, `id`, `severity`, `status` |
| `approval` | una persona approva a un gate | `gate`, `artifact`, `approval`, `by` |
| `waiting` | una chiamata finisce perché una persona deve agire (exit 3) | `call`, `method`, `artifact?`, `reason`, `subject?`, `questions?` |
| `workspace` | file sorvegliati cambiati | `changed: [{path, version}]` (`version` null se il file è sparito), `by` |
| `inbox` | al controllo periodico, una voce dell'inbox nasce, cambia (scade, delegata, parcheggiata) o sparisce | `entries: [{change, person, subject, question, status, due?, delegated?, text}]` |
| `release` | una chiamata `target.*`/`release.*` ha cambiato un'impostazione o il record; o, al controllo periodico, una soglia scade entro 90 giorni o un materiale di firma entro 30 | dopo una chiamata: `call`, `method`, `target?`, `app?`, `exit`; al controllo: `entries: [{kind: floor\|signing, target?, artifact?, rule?, expires?, message}]` |
| `log` | una voce scritta nel run log | `entry` |

Non esiste un evento `flow`: il client rilegge `flow.status` dopo ogni chiamata e su `stage`, `waiting` e `workspace`.

### 9.6 Errori e codici d'uscita

Ogni errore porta `data.exit`, il codice che la CLI darebbe.

| Codice | Nome | Quando | Exit CLI | `data` |
|---|---|---|---|---|
| -32700 | parse | il messaggio non è JSON | 2 | — |
| -32600 | request | non è una richiesta JSON-RPC 2.0 | 2 | — |
| -32601 | method | metodo inesistente | 2 | `reserved` |
| -32602 | params | parametro mancante, di tipo sbagliato, fuori dai valori o sconosciuto | 2 | `exit` |
| -32000 | engine | il motore ha rifiutato o fallito | 1; 3 se una persona deve agire (`waiting`); 4 in pausa (`paused: true`); 5 rifiutato (`stop`, `rule`) | `exit`, `stop`, `paused`, `waiting`, `subject`, `questions`, `rule` |
| -32001 | conflict | `base` non è la versione viva | 5 | `exit`, `artifact`, `base`, `live` |
| -32002 | hello | chiamata prima di `rpc.hello` | 2 | `exit` |
| -32003 | protocol | versione di protocollo non parlata | 2 | `exit`, `server` |
| -32004 | remote | metodo che firma da una connessione non locale | 5 | `exit` |
| -32800 | cancelled | annullata con `rpc.cancel` | 4 | `exit`, `cancelled`, `call`, `started` |

**Exit della CLI** (gli stessi ovunque): 0 fatto o passato; 1 fallito; 2 uso sbagliato; 3 aspetta una persona; 4 in pausa (budget, provider non disponibile, annullamento); 5 rifiutato (redazione, `model-mismatch`, `g0-blocked`, `unpinned-model`, timeout, conflitto, firma remota, rinomina rifiutata…).

### 9.7 Attese per una persona e controllo periodico

Una chiamata che finisce perché una persona deve agire ha exit 3: o un risultato `needs-human`, o un errore con `data.waiting`. Il server invia allora `waiting`. Il **controllo periodico** (`--watch`, ogni 30 s) fa tre cose: invia `workspace` con `by: "outside"` per i cambi fatti da altri; invia `inbox` quando una voce nasce, scade, è delegata o parcheggiata; invia `release` quando una soglia di store o un materiale di firma sta per scadere.

### 9.8 Firme sul filo

Un'approvazione, una risposta o una decisione è firmata con la chiave SSH della persona, **dal server, sulla macchina del server**. La chiave privata non attraversa mai il filo:

- `key` è un **percorso** sulla macchina del server: una chiave privata, o la pubblica di una chiave tenuta da `ssh-agent`. Senza `key`, la chiave delle impostazioni della persona. Un `key` che contiene materiale di chiave (un a capo, `BEGIN`, `PRIVATE KEY`, una riga di chiave pubblica) è rifiutato con `-32602` prima di eseguire.
- Il flusso sicuro: la chiave in `ssh-agent` con conferma (`ssh-add -c ~/.ssh/id_ed25519`) e `key` come percorso della pubblica: l'agente chiede conferma a ogni firma, e nessun file aperto dal server contiene un segreto.
- Una connessione non loopback non può firmare: `-32004`.
- Il parametro `by` (e l'opzione `--by` della CLI) è **rifiutato**: chi firma è determinato dalla chiave, non dichiarato.
- Ogni messaggio in uscita passa un'ultima guardia: un messaggio che porterebbe l'armatura di una chiave privata non viene inviato, e un errore lo dice.
- Un'approvazione è valida solo con la firma di una persona del file degli approvatori fidato, con il ruolo richiesto, sull'hash del packet mostrato; altrimenti `-32000`.

### 9.9 Che cosa il motore si aspetta da un client (contratto)

- Mandare `rpc.hello` prima di tutto e rispettare la versione.
- **Non scrivere mai file del progetto**: IR, brief, record, codice generato, approvazioni. Ogni cambiamento passa da un metodo.
- Passare `base` sulle scritture che lo dichiarano, per non sovrascrivere il lavoro di un altro client.
- Mostrare a una persona il packet, in parole, prima di chiedere la firma, e firmare con l'hash di ciò che ha mostrato.
- Non inventare l'ordine dei passi di un flusso: leggere `flow.status` e fare `flow.next` o l'atto indicato da `waiting.act`.
- Mostrare ogni domanda con le sue opzioni e il default; ammettere una risposta libera.
- Trattare exit 3 come "aspetta una persona", 4 come "in pausa, riprendibile", 5 come "rifiutato, non riprovare uguale".
- Non passare mai materiale di chiave o valori di segreti.

### 9.10 Worktree: un secondo server

Un flusso B avviato con `worktree: <dir>` vive in un git worktree. I passi successivi vanno a **un secondo `sherpa serve --root <dir>`**: un server serve un solo root. Il parametro riservato `change` permetterà in futuro a un solo server di servire entrambe le cartelle.

### 9.11 Tutti i metodi

125 metodi: i 104 qui sotto più i 21 alias deprecati `change.*` (§6.8). **Tipo**: L legge (risposta immediata), S scrive (in coda); "lunga" = annullabile, con progresso. **Firma**: il metodo firma con `key` (solo da loopback). Parametri con `?` sono opzionali; `key` e `base` sono omessi dalla colonna (ogni metodo che firma accetta `key`; le scritture su un artefatto versionato accettano `base`). I risultati sono quelli del protocollo; i dettagli dei campi in `docs/protocol.md` §12.

| Metodo | Scopo | Parametri (oltre `key`/`base`) | Risultato | Tipo | Firma |
|---|---|---|---|---|---|
| `app.facts` | i fatti neutri di un'app su un target (capacità, dati, port, icona, lingue) | `app`, `target` | i fatti dell'app | L |  |
| `approvers.list` | chi può approvare e se il file degli approvatori regge | — | `{ok, people, versions, problems}` | L |  |
| `approvers.sign` | firma una nuova versione del file degli approvatori | `people` | `{path, version, root?}` | S | sì |
| `approvers.simulate` | firmatario simulato `simulated-owner` (solo copie; mette `signing: ssh`) | — | `{key, person, ratified}` | S | sì |
| `approvers.trust` | aggiunge la versione 1 alle radici fidate della persona | — | `{root, settings}` | S |  |
| `decision.add` | aggiunge una voce firmata al decision log | `log`, `decision`, `supersedes?`, `rejected?`, `side?`, `touches?`, `change?` | `{id}` | S | sì |
| `delivery.show` | forma di consegna per target e da dove viene | `app?` | `{app, targets: {<t>: {form, source, offered, brief?, config?}}}` | L |  |
| `drift.check` | stato di ogni file generato | `target?` | `{entries}` | L |  |
| `drift.restore` | ripristina i file modificati o mancanti | `target?` | `{restored, left}` | S |  |
| `eval.blocked` | ruoli bloccati da G0 e perché | — | ruolo → che cosa è cambiato | L |  |
| `eval.canary` | esecuzione canary dei casi dei giudici | `cases?`, `keep?` | `{canary, path}` | S lunga |  |
| `eval.check` | che cosa è cambiato dal baseline | — | `{ok, changed, baseline}` | L |  |
| `eval.run` | esegue G0; con `accept` firma il baseline | `cases?`, `keep?`, `accept?` | `{status, cases, summary, baseline, regressed, accepted?}` | S lunga | sì |
| `expect.check` | esegue scenari dati su un IR congelato | `ir`, `scenarios` | `{ir, version, results}` | L |  |
| `expect.transcribe` | trascrive un'attesa in parole in scenari | `ir`, `text` | `{scenarios, refused}` | S lunga |  |
| `file.read` | legge un file del progetto con la sua versione | `path` | `{path, version, size, encoding, text}` | L |  |
| `finding.answer` | l'autore accetta o rifiuta un finding | `gate`, `artifact`, `target?`, `id`, `action`, `evidence?` | il finding | S |  |
| `finding.decide` | una persona conferma o respinge un finding escalato | `gate`, `artifact`, `target?`, `id`, `action`, `reason` | il finding | S | sì |
| `finding.list` | i finding di un gate su un artefatto | `gate`, `artifact`, `target?` | `{findings}` | L |  |
| `flow.answer` | risponde a una domanda del flusso | `id`, `answer`, `question?` | lo stato del flusso | S |  |
| `flow.confirm` | conferma ciò che il flusso mostra: il brief a G1 o gli scenari di un giro (una risposta, 0183) | `id`, `packet` | lo stato del flusso | S | sì |
| `flow.greenLight` | la luce verde del flusso, la sua unica approvazione (0183): freeze, codice, G3, G4, solo programmi | `id`, `packet`, `fate?`, `reason?` | lo stato del flusso | S lunga | sì |
| `flow.check` | (avanzato) controlli sul codice della persona, C1–C3 | `id` | il record | S lunga |  |
| `flow.cost` | i tre numeri | `id` | `{change, costUsd, machineMinutes, people}` | L |  |
| `flow.count` | decisioni, interazioni, minuti umani | `id` | `{decisions, interactions, humanMinutes, items}` | L |  |
| `flow.decide` | decisione su un exception packet | `id`, `choice` | il record | S | sì |
| `flow.intent` | scrive l'intento (firmato) | `id`, `text`, `neutral?` | il record | S | sì |
| `flow.next` | esegue il prossimo passo macchina | `id`, `fate?`, `reason?` | `{ran, result?, status}` | S lunga |  |
| `flow.open` | (avanzato) apre un flusso B | `target`, `diff?`, `diffFile?`, `intent?`, `blind?`, `ir?` | il record | S |  |
| `flow.packet` | il packet degli scenari da confermare | `id` | `{text, hash, problems}` | L |  |
| `flow.packetText` | il testo esatto di un packet mostrato e conservato (S1-12) | `id`, `hash` | `{hash, text, ...}` | L |  |
| `flow.preview` | cosa farebbe un refactor, fatto in una copia; non scrive niente (S1-18) | `ir`, `refactor` | `{ir, versions, changed, prose, derived}` | L |  |
| `flow.read` | (avanzato) il diff reader | `id` | `{kept, refused}` | S lunga |  |
| `flow.ready` | (avanzato) G4 e chiusura | `id` | `{change, g4, count}` | S lunga |  |
| `flow.rebase` | riprende la nuova base | `id` | il record | S |  |
| `flow.resolve` | risponde a una divergenza | `id`, `question`, `answer` | il record | S |  |
| `flow.resume` | riprende un flusso parcheggiato (S1-14) | `id` | lo stato del flusso | S |  |
| `flow.greenLightPacket` | prepara il packet della luce verde in una copia | `id`, `fate?`, `reason?` | `{text, hash, result, problems}` | S lunga |  |
| `flow.revise` | (avanzato) il reviser | `id` | `{answers, questions, refused, applied, ok}` | S lunga |  |
| `flow.scenarios` | (avanzato) lo scenario writer con C1 | `id` | `{added, dropped, refused, status}` | S lunga |  |
| `flow.show` | legge uno o tutti i record | `id?` | lista di record | L |  |
| `flow.start` | avvia un flusso (create, spec, code) | `mode?`, `brief?`, `request?`, `irs?`, `target?`, `diff?`, `diffFile?`, `ir?`, `refactor?`, `intent?`, `blind?`, `branch?`, `worktree?`, `id?` | il record | S | sì |
| `flow.status` | fase, passo, chi aspetta e su che cosa | `id` | `{id, mode, flow, entry, phase, step, waiting, next, change, behind?, count}` | L |  |
| `flow.verify` | (avanzato) Verify sui draft | `id` | `{at, hash, ok, blocking, advisory, machineMs}` | S lunga |  |
| `gate.approve` | riesegue il gate e registra l'approvazione | `gate`, `artifact`, `target?`, `packet` | `{result, approval}` | S lunga | sì |
| `gate.packet` | il packet da mostrare e il suo hash | `gate`, `artifact`, `target?` | `{result, packet, packetHash, text?}` | S lunga |  |
| `gate.run` | esegue un gate | `gate`, `artifact`, `target?` | The gate's result: `{gate, artifact, status, layers, packet?, approval?}` | S lunga |  |
| `generate.coldProof` | prova a freddo su k unit | `target`, `k?`, `units?` | `{target, k, chosen, runs, holds, report}` | S lunga |  |
| `generate.plan` | piano delle unit senza scrivere | `target` | `{root, units, waiting}` | L |  |
| `generate.reuse` | riusa unit di modello da un altro albero | `from` | `{taken, skipped}` | S |  |
| `generate.run` | genera un target | `target`, `ir?`, `cold?` | `{ok, root, written, irs, waiting}` | S lunga |  |
| `hand.adopt` | adotta codice di persone (seed o unit) | `target`, `path`, `rung`, `reason?`, `owner?` | il record del codice di persone | S lunga | sì |
| `hand.cap` | accetta più unit di persone del tetto | `target`, `ir` | `{ir, target, count, by}` | S | sì |
| `hand.decide` | keep, accept o adapt su un'escalation | `target`, `path`, `choice` | `{choice, check}` | S lunga | sì |
| `hand.declare` | dichiara una modifica in corso | `target`, `path`, `note?` | `{path, state}` | S |  |
| `hand.list` | i record del codice di persone | — | `{records, counts}` | L |  |
| `hand.notify` | notifica le escalation | — | `{command, events, failed}` | S |  |
| `hook.install` | installa l'hook git di pre-commit | — | `{path}` | S |  |
| `inbox.list` | ciò che aspetta ogni persona | — | `{entries, questions}` | L |  |
| `inbox.notify` | esegue il comando di notifica | — | `{command, events, failed}` | S |  |
| `inbox.reopen` | riapre un soggetto parcheggiato | `subject`, `question` | `{decision, due}` | S | sì |
| `interview.run` | un turno d'intervista o il brief | `brief`, `fixture?`, `request?`, `answers?` | `{question}` o `{brief, diagnostics}` | S lunga |  |
| `ir.bump` | apre la versione successiva di un IR congelato | `id`, `level` | `{version, impact, report}` | S |  |
| `ir.check` | controlli deterministici di tutti i file | — | `{ok, files, diagnostics}` | L |  |
| `ir.graph` | grafo Mermaid | `id?` | `{ok, graphs, problems}` | L |  |
| `ir.link` | ricopia gli snapshot dei `requires` | — | `{changed}` | S |  |
| `ir.read` | un IR in YAML o in vista Markdown | `id`, `view?` | `{id, kind, version, status, path, fileVersion, view, shown, text, frozenVersions}` | L |  |
| `ir.refs` | dove un elemento è nominato | `id`, `element` | `{ir, element, declaration, references}` | L |  |
| `ir.replay` | riapplica le operazioni e confronta i byte | `id?` | `{ok, files}` | L |  |
| `ir.revise` | il reviser sui finding di G2 | `id` | `{ok, answers, questions, refused, applied, diagnostics}` | S lunga |  |
| `ir.vectors` | i vettori calcolati | `id` | i vettori | L |  |
| `ir.view` | scrive le viste Markdown | — | `{ok, written, problems}` | S |  |
| `ir.views` | l'albero di accessibilità atteso | `id` | `{ir, scenarios}` | L |  |
| `ir.write` | l'IR writer dal brief | `brief` | `{ok, attempts, files, diagnostics}` | S lunga |  |
| `library.surface` | la superficie pubblica di una libreria | `app`, `target` | la superficie | L |  |
| `metrics` | metriche dei run | `run?` | le metriche | L |  |
| `pack.install` | installa un pack nel progetto | `target`, `force?` | `{path, files}` | S |  |
| `policy.show` | verdetti della policy G2 | `ir`, `version?` | lista di verdetti | L |  |
| `policy.showG3` | verdetti della policy G3 | `ir`, `target?` | lista di verdetti | L |  |
| `question.close` | chiude una domanda con risposta firmata | `brief`, `question`, `answer?`, `convention?` | `{decision, convention?}` | S | sì |
| `release.cut` | nuova versione di rilascio (build +1) | `app`, `version` | `{app, version, build, record}` | S | sì |
| `release.propose` | versione minima dalla superficie (libreria) | `app?` | la versione minima e le ragioni | L |  |
| `release.show` | il release record | `app?` | `{app, head?, history, problems}` | L |  |
| `replay.run` | replay D1 del progetto | — | `{ok, targets, drift, provenance}` | L |  |
| `rpc.cancel` | annulla una chiamata | `id?`, `call?` | `{call, state}` | L |  |
| `rpc.describe` | la tabella dei metodi come dato | — | `{protocol, methods, events, reserved}` | L |  |
| `rpc.hello` | handshake | `protocol`, `client?`, `events?` | `{protocol, engine, root, methods, events, reserved, capabilities}` | L |  |
| `rpc.methods` | nomi di metodi ed eventi | — | `{methods, events}` | L |  |
| `scenario.propose` | lo scenario writer su un IR | `ir`, `intent?` | `{added, runs, refused}` | S lunga |  |
| `status` | stato del progetto | — | `{problems, briefs, irs, targets, g4, models}` | L |  |
| `target.check` | impostazioni e controlli locali | `target?`, `app?`, `env?`, `online?` | `{status, targets: [{target, status, diagnostics, missing}]}` | S lunga |  |
| `target.link` | scrive impostazioni nel loro scope | `target`, `set`, `app?`, `perProject?` | `{written, record?}` | S | sì |
| `target.secret` | registra il riferimento di un segreto | `target`, `field`, `ref` | `{field, reference, path}` | S |  |
| `target.show` | impostazioni risolte con fonte | `target?`, `app?`, `env?`, `group?` | `{targets: [{target, settings}], problems}` | L |  |
| `target.unlink` | toglie impostazioni | `target`, `fields`, `app?`, `perProject?` | `{removed, record?}` | S | sì |
| `tools.ensure` | scarica i tool fissati | `target?`, `tool?` | `{tools: [{target, name, path, version, downloaded}]}` | S lunga |  |
| `vectors.write` | riscrive i vettori (cambio d'oracolo) | `id` | `{ir, file, changed, records}` | S |  |
| `walks.write` | riscrive i cammini | `id` | `{ir, file, changed, records}` | S |  |
| `workspace.state` | istantanea del progetto con versione | — | `{root, version, briefs, irs, gates, findings, approvals, changes, inbox, hand, targets, g4, models}` | L |  |

Note sui gruppi:

- **rpc**: protocollo. **status / workspace.state / file.read / metrics**: lettura del progetto.
- **ir**: lettura e scrittura dell'IR; solo `ir.bump`, `ir.revise`, `ir.write`, `ir.link` e i passi dei flussi (il freeze è nella luce verde) cambiano file IR, sempre con operazioni registrate. Una persona propone una rinomina con `flow.preview` e `flow.start {refactor}` (S1-18); i rifiuti hanno `data.rule` tra `rename/collision`, `rename/ambiguous`, `rename/not-element`, `rename/name`, `rename/breaks`, `rename/not-derived`, `rename/draft`.
- **gate / finding / approvals / approvers / decision / question / inbox / policy**: gate, revisione e persone.
- **flow**: i flussi (§6); `flow.status`, `flow.next` e gli atti di persona bastano a un client; i passi marcati "(avanzato)" restano per gli script.
- **generate / drift / lock / replay / hand / hook / vectors / walks**: codice.
- **target / release / tools / delivery / library / app.facts / pack.install**: target e rilascio.
- **eval / e1.table / expect / scenario.propose**: valutazione e scenari.

### 9.12 Equivalenti CLI

Ogni metodo (tranne `rpc.*`) ha un comando; le opzioni globali sono `--root <dir>`, `--json` (risultato come JSON su stdout), `--run <id>` (raggruppa il run log) e, sui comandi che firmano, `--key <file>`. `--by` è rifiutato.

| Metodo | Comando |
|---|---|
| `app.facts` | `sherpa app facts <composition> --target <target>` |
| `approvers.list` | `sherpa approvers list` |
| `approvers.sign` | `sherpa approvers sign <people.yaml> [--key <file>]` |
| `approvers.simulate` | `sherpa approvers simulate` |
| `approvers.trust` | `sherpa approvers trust` |
| `decision.add` | `sherpa decision add <log> <text> [--supersedes <D-n>] [--side spec\|code] [--touches <a,b>] [--key <file>]` |
| `delivery.show` | `sherpa delivery show [<app>]` |
| `drift.check` | `sherpa drift [--target <target>]` |
| `drift.restore` | `sherpa drift [--target <target>] --restore` |
| `eval.blocked` | `sherpa eval --blocked` |
| `eval.canary` | `sherpa eval --canary [--case <ids>] [--keep]` |
| `eval.check` | `sherpa eval --check` |
| `eval.run` | `sherpa eval [--case <id,...>] [--keep] [--accept [--key <file>]]` |
| `expect.check` | `sherpa expect check <IR> <file>` |
| `expect.transcribe` | `sherpa expect transcribe <IR> <file>` |
| `file.read` | `sherpa file read <path>` |
| `finding.answer` | `sherpa finding accept\|reject <gate> <artifact> <id> [--evidence <text>]` |
| `finding.decide` | `sherpa finding uphold\|dismiss <gate> <artifact> <id> --reason <text> [--key <file>]` |
| `finding.list` | `sherpa finding list <G1\|G2\|G3> <artifact>` |
| `flow.answer` | `sherpa flow answer <CH-n> <answer> [--question <Q>]` |
| `flow.confirm` | `sherpa flow confirm <CH-n> <hash> [--key <file>]` |
| `flow.greenLight` | `sherpa flow green-light <CH-n> <hash> [--fate absorbed\|discarded\|platform-only] [--reason <text>] [--key <file>]` |
| `flow.check` | `sherpa flow check <CH-n>` |
| `flow.cost` | `sherpa flow cost <CH-n>` |
| `flow.count` | `sherpa flow count <CH-n>` |
| `flow.decide` | `sherpa flow decide <CH-n> freeze\|close\|park [--key <file>]` |
| `flow.intent` | `sherpa flow intent <CH-n> <text> [--neutral] [--key <file>]` |
| `flow.next` | `sherpa flow next <CH-n>` |
| `flow.open` | `sherpa flow open <target> <patch>\|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]` |
| `flow.packet` | `sherpa flow packet <CH-n>` |
| `flow.packetText` | `sherpa flow packet-text <CH-n> <hash>` |
| `flow.preview` | `sherpa flow preview --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]` |
| `flow.read` | `sherpa flow read <CH-n>` |
| `flow.ready` | `sherpa flow ready <CH-n>` |
| `flow.rebase` | `sherpa flow rebase <CH-n>` |
| `flow.resolve` | `sherpa flow resolve <CH-n> <Q> code\|intent\|platform` |
| `flow.resume` | `sherpa flow resume <CH-n>` |
| `flow.greenLightPacket` | `sherpa flow green-light-packet <CH-n> [--fate absorbed\|discarded\|platform-only] [--reason <text>]` |
| `flow.revise` | `sherpa flow revise <CH-n>` |
| `flow.scenarios` | `sherpa flow scenarios <CH-n>` |
| `flow.show` | `sherpa flow show [<CH-n>]` |
| `flow.start` | `sherpa flow create <brief> --request <text>`<br>`sherpa flow create --irs <a,b>`<br>`sherpa flow spec <intent> --ir <IR> [--key <file>]`<br>`sherpa flow spec --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]`<br>`sherpa flow spec <request> --brief <brief>`<br>`sherpa flow code <target> <patch>\|--diff-file <file> [--intent <text>] [--blind] [--ir <id>] [--branch] [--worktree <dir>]` |
| `flow.status` | `sherpa flow status <CH-n>` |
| `flow.verify` | `sherpa flow verify <CH-n>` |
| `gate.approve` | `sherpa gate approve <G1\|G2\|G3> <artifact> [--target <target>] --packet <hash> [--key <file>]` |
| `gate.packet` | `sherpa gate packet <G1\|G2\|G3> <artifact> [--target <target>]` |
| `gate.run` | `sherpa gate run <G1\|G2\|G3\|G4> <artifact> [--target <target>]` |
| `generate.coldProof` | `sherpa generate --target <target> --cold --proof [--k <n>] [--units <a,b>]` |
| `generate.plan` | `sherpa generate --target <target> --plan` |
| `generate.reuse` | `sherpa generate --target <target> --reuse <folder>` |
| `generate.run` | `sherpa generate [<IR>] --target <target> [--cold]` |
| `hand.adopt` | `sherpa hand adopt <file> --target <target> --rung <seed\|unit> [--reason <reason>] [--owner <person>] [--key <file>]` |
| `hand.cap` | `sherpa hand cap <IR> --target <target> [--key <file>]` |
| `hand.decide` | `sherpa hand decide <file> <keep\|accept\|adapt> --target <target> [--key <file>]` |
| `hand.declare` | `sherpa hand declare <file> --target <target> [--note <text>]` |
| `hand.list` | `sherpa hand list` |
| `hand.notify` | `sherpa hand notify` |
| `hook.install` | `sherpa hook install` |
| `inbox.list` | `sherpa inbox list` |
| `inbox.notify` | `sherpa inbox notify` |
| `inbox.reopen` | `sherpa inbox reopen <brief\|IR> <id> [--key <file>]` |
| `interview.run` | `sherpa interview <brief> [--request <text>] [--answer <text>] [--fixture <file>]` |
| `ir.bump` | `sherpa ir bump <IR> <patch\|minor\|major>` |
| `ir.check` | `sherpa ir check` |
| `ir.graph` | `sherpa ir graph [<IR>]` |
| `ir.link` | `sherpa ir link` |
| `ir.read` | `sherpa ir read <IR> [--view yaml\|markdown]` |
| `ir.refs` | `sherpa ir refs <IR> <element>` |
| `ir.replay` | `sherpa ir replay [<IR>]` |
| `ir.revise` | `sherpa ir revise <IR>` |
| `ir.vectors` | `sherpa ir vectors <IR>` |
| `ir.view` | `sherpa ir view` |
| `ir.views` | `sherpa ir views <IR>` |
| `ir.write` | `sherpa ir write <brief>` |
| `library.surface` | `sherpa library surface <app> --target <t>` |
| `metrics` | `sherpa metrics [--run <run>]` |
| `pack.install` | `sherpa pack install <target> [--force]` |
| `policy.show` | `sherpa policy show <IR> [--version <v>]` |
| `policy.showG3` | `sherpa policy show <IR> --gate G3 [--target <target>]` |
| `question.close` | `sherpa question close <brief\|IR> <id> [--answer <text>] [--convention <text>] [--key <file>]` |
| `release.cut` | `sherpa release cut <app> <version> [--key <file>]` |
| `release.propose` | `sherpa release propose [<app>]` |
| `release.show` | `sherpa release show [<app>]` |
| `replay.run` | `sherpa replay` |
| `scenario.propose` | `sherpa scenario propose <IR> [--intent <text>]` |
| `status` | `sherpa status` |
| `target.check` | `sherpa target check [<target>] [--app <composition>] [--env <env>] [--online]` |
| `target.link` | `sherpa target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--per-project] [--key <file>]` |
| `target.secret` | `sherpa target secret <target> <field> (--ref <ref> \| --prompt)` |
| `target.show` | `sherpa target show [<target>] [--app <composition>] [--env <env>] [--group <g>]` |
| `target.unlink` | `sherpa target unlink <target> <field>[@<env>] ... [--app <composition>] [--per-project] [--key <file>]` |
| `tools.ensure` | `sherpa tools ensure [<target>] [--tool <name>]` |
| `vectors.write` | `sherpa vectors write <IR>` |
| `walks.write` | `sherpa walks write <IR>` |
| `workspace.state` | `sherpa workspace` |

---

## 10. Valutazione e misura

### 10.1 G0: tipi di caso e casi

Un caso G0 è un YAML con un tipo, i ruoli che esercita, gli input e le attese (etichette), con soglie opzionali. Tipi e ruoli (`src/core/eval/`):

| Tipo | Ruolo misurato | Che cosa misura |
|---|---|---|
| `generate` | implementer, escalationImplementer | il codice scritto passa i controlli e i test |
| `verifier` | verifier | accordo con etichette note (finding attesi e assenti) |
| `probe` | implementerProxy | recall sui difetti seminati |
| `revise` | irReviser | la patch risolve il finding senza rompere i controlli |
| `scenario` | scenarioWriter | gli scenari ciechi distinguono il comportamento (recall, validità) |
| `skill` | verifier | la checklist del pack su codice seminato |
| `risk` | highRiskReviewer | recall sui rischi seminati, assenza di quelli non presenti |
| `write` | irWriter | l'IR scritto da un brief golden passa i controlli |
| `repair` | escalationImplementer | riparazione di un'unit seminata |
| `interview` | interviewer | un'intervista vaga diventa un brief che regge |
| `diff` | diffReader | domande pertinenti su un diff, senza falsi allarmi |
| `delta` | interviewer + irWriter | intervista incrementale e proposta accanto ai file congelati |

I 24 casi del motore (`evals/cases/`):

| Caso | Soglie dichiarate |
|---|---|
| `notes-brief-merge-stable` | — |
| `notes-diff-questions` | recall 1, falseAlarms 0 |
| `notes-generate` | — |
| `notes-interview-delta` | — |
| `notes-interview-vague` | — |
| `notes-ir-propose-beside-frozen` | — |
| `notes-probe-seeded` | recall 0.5 |
| `notes-repair-seeded` | — |
| `notes-revise-seeded` | — |
| `notes-risk-cancel-while-saving` | recall 1 |
| `notes-risk-double-submit` | recall 1 |
| `notes-risk-lifecycle-bypass` | recall 1 |
| `notes-risk-list-order` | recall 1 |
| `notes-risk-port-id-not-kept` | recall 1 |
| `notes-risk-port-status-not-kept` | recall 1 |
| `notes-risk-port-stores-drafts` | recall 1 |
| `notes-risk-port-timeout-stores` | recall 1 |
| `notes-risk-seeded` | recall 1 |
| `notes-risk-storage-claim` | recall 1 |
| `notes-risk-wait-forever` | recall 1 |
| `notes-scenario-blind` | recall 1, valid 0.5 |
| `notes-verifier-labels` | — |
| `notes-verify-skill-seeded` | — |
| `notes-write-golden` | — |

I casi `risk` (S0-06) seminano un difetto che si vede solo leggendo un file insieme a quelli che richiede, e passano il layer 1: `test/risk-cases.test.ts` applica le loro modifiche, rende bozza il file modificato e verifica che `ir check` non trovi nulla. Le etichette sono scritte, non ancora misurate (E7).

Ogni caso gira su una copia del sample. `sherpa eval [--case <id,…>] [--keep] [--accept]`; il risultato confronta ogni caso con il baseline (`regressed`).

### 10.2 Il canary

`sherpa eval --canary [--case] [--keep]` (RPC `eval.canary`) riesegue i casi dei giudici (tipi `verifier`, `probe`, `revise`, `scenario`, `skill`, `risk`) e confronta con il baseline con cadute ammesse (accordo 0.15, recall 0.34, …). Scrive `.sherpa/evals/canary/<stamp>.yaml`. Non accetta nulla e non blocca nulla: serve a vedere se un modello fissato è cambiato sotto lo stesso ID. La condizione P7 della policy lo legge.

### 10.3 L'harness dei giudici

`scripts/judges.ts <base> <suite> [--readings 3] [--parallel 3] [--only …] [--out <cartella>] [--layered]` (decisione 0108) esegue la catena dei giudici di G2 (verifier e probe su ogni file, revisore del rischio sui file ad alto rischio) su una suite di file IR, in copie nuove (nessuna risposta dalla cache), più volte. Ogni lettura lascia un record (S0-03, `scripts/judges-lib.ts`) in `<out>/judges/<run>/<caso>.json` (default `.judges/`, ignorata da git): ogni flag di ogni giudice, cosa ne ha fatto `settle` (tenuto, scartato per evidenza vuota, unito a un altro) e perché non ha bloccato, la risposta grezza di ogni chiamata e il costo per giudice; con `--layered` anche dove si sarebbe fermata G2 eseguendo i layer in ordine. Un caso held-out non ha record: solo conteggi e tallies per motivo in `held-out.json`. Misura:

- **found** (il difetto è bloccato) e **seen** (un finding qualsiasi sull'elemento giusto);
- recall proprio e **marginale** di ogni giudice (ciò che solo lui trova);
- **stable** (stesso verdetto in tutte le letture);
- **falseBlocks** sui file sani: totale, congelati, varianti, per file;
- `costByJudge`.

Una suite è `<suite>/cases/*.yaml` più `split.yaml`. L'insieme sano è fatto dai 4 file congelati del sample resi draft senza modifiche e da 16 varianti generate da programma (stile riscritto, un ID locale rinominato, o entrambi).

### 10.4 I dataset ciechi

I dataset di misura **non stanno nel repository** e sono preparati da stream separati, perché chi scrive il motore non li veda:

- **stream F**: 40 file IR con un difetto seminato ciascuno, divisi in 25 di *tuning* e 15 *held-out*. Degli held-out si riportano solo i conteggi: nessun report li nomina, cita o ricostruisce;
- **stream G**: 10 modifiche al codice per E1 (il flusso B), con le attese tenute da parte.

Questo documento non ne descrive il contenuto.

### 10.5 I contatori della policy e della calibrazione

- I verdetti della policy (`.sherpa/policy/`) e la calibrazione dei guess (`.sherpa/calibration/guesses.yaml`) sono i dati con cui un giorno si deciderà se la policy può attestare (piano R5–R6).
- `sherpa metrics [--run]` riassume i run log (chiamate, cache, costo per ruolo, tempi).
- `sherpa e1 table` costruisce la tabella delle misure di E1 dalle Change (`.sherpa/reports/e1.yaml`, `e1.md`), con le misure aggiunte a mano in `.sherpa/changes/CH-n/measures.yaml`.

---

## 11. Lo stato attuale, onestamente

> **In corso (dal 2026-12-14).** Le decisioni del proprietario del 2026-12-14 (P-A…P-G: un solo via libera, flussi riprendibili, nessun ruolo, firme facoltative, un valutatore indipendente, livelli di modello, piattaforma prima di tutto macOS; decisione 0173) sono in corso di realizzazione secondo `docs/followup/plan.md`. Dove questo documento descrive ruoli, più firme per flusso o approvatori come obiettivo, descrive il motore di oggi, non quello verso cui va.

### 11.1 Misurato

- **Il sample compila e passa i test su entrambi i target**, dal progetto generato (app e librerie), con 48 unit iOS (30 template, 8 dati, 10 modello) e 53 Android (37, 6, 10), tutte `current`; `drift` pulito; la suite del motore ha 613 test verdi.
- **Test di view**: sui 5 difetti seminati (decisioni 0100, 0105, 0109) trovano **5 su 5** su entrambi i target, senza falsi finding sullo schermo pulito. Su iOS ci è voluto il test host generato e una rigenerazione delle due viste scritte da modello.
- **G0** è passato e accettato **su copie** del sample, con il firmatario simulato (M7, M9).
- **E0** (M7): i quattro file del sample scritti, rivisti e congelati da zero su una copia: 1.975 chiamate (1.411 in cache), $10.55 lato IR; il port ha richiesto 18 revisioni perché nulla fermava il ciclo (da qui la regola d'uscita di §5.4). La policy in shadow ha rifiutato tutti e quattro i file (P4 per i falsi allarmi del tracciatore; P2 perché il reviser poteva modificare uno scenario).
- **Catena dei giudici** (M9, 60 file × 3 letture), run 3: **22/40** difetti trovati (13/25 tuning, 9/15 held-out; 35/40 visti), recall marginale verifier 2, probe 13, revisore del rischio 0; stabilità 41/60; **falsi blocchi 8/20** sui file sani (dominio e port in ogni lettura, feature e composition mai). Il criterio di M9 (≥ 36/40, ≤ 2/20 falsi blocchi) **non è raggiunto**.

### 11.2 Debole

- I giudici: il recall è lontano dal criterio, e la differenza tra visti e trovati (35 contro 22) dice che spesso un giudice nomina l'elemento giusto senza bloccare. Il revisore del rischio costa più di metà della catena con recall marginale 0.
- La policy non ha mai attestato nulla: è solo in shadow, e su E0 ha rifiutato tutto.
- I falsi blocchi residui sul dominio e sul port vengono da lacune reali del sample (A1–A3 del report M9), che solo un nuovo freeze del sample toglie.
- Il confine pubblico di una libreria non è imposto dal compilatore.
- Il codice generato dipende da modelli fissati che possono cambiare sotto lo stesso ID: il canary c'è, ma va eseguito.

### 11.3 Mancante

- **Chiavi reali.** Nessuna firma del sample è di una persona: le 15 approvazioni committate (G1, 6 di G2, 8 di G3) sono pre-M6a, non firmate, con una stringa di nome nel campo `by`, e non ratificate; il baseline G0 del sample non è firmato. Di conseguenza `eval --blocked` blocca tutti e dieci i ruoli sul sample, e `approvers list` dice che non c'è un file degli approvatori. Ogni lavoro con firme avviene su copie con `approvers simulate`. Il follow-up (`docs/followups.md`) deve decidere come una persona ottiene una chiave, se esiste una modalità "solo", poi firmare approvatori, ratificare, rifare G0 con `--accept`, ridare G3 su entrambi i target e rispondere a `Q-1` del brief (altrimenti il sample viene parcheggiato dal 2026-12-24).
- **Lo stato del sample**: `status` riporta G1 e G3 senza approvazione valida, G4 incompleto, `Q-1` aperta; finding aperti: 4 sull'app, 33 sulla feature.
- **Il freeze del sample, non ancora applicato**: la proposta `docs/m9/sample-freeze-proposal.md` (draft in `docs/m9/proposal/`) porta tutti e quattro i file a una patch (domain 0.1.1, port 0.1.1, feature 0.2.1, app 0.2.1) con 5 chiarimenti nei testi. Il proprietario l'ha approvata (0165); il freeze vero nel sample avviene più avanti (OD-4, S5-08 di `docs/followup/plan.md`). Finché non avviene, il sample resta com'è e i chiarimenti esistono solo nella copia preparata dal firmatario simulato.
- **Misure sul campo**: M8 E1 (le 10 modifiche al codice dello stream G con il flusso B), M10 (un secondo progetto, il pilota `examples/steps`, oggi solo config, decisioni, regole e fixture dell'intervista), M11: non eseguite.
- **`xcframework`**: dichiarata ma non funziona (mancano swiftinterface e privacy manifest).
- **Test di view su librerie iOS**: non esistono (nessuna app che li ospiti).
- **Pack 0.4.0**: il bump promesso da 0156/0157 non è stato fatto.
- **Piattaforme del motore.** La CI (`.github/workflows/ci.yml`) gira su `macos-latest`, la piattaforma di riferimento (OD-13, S0-14), e su `ubuntu-latest` come segnale di portabilità; le persone usano il motore su macOS. Su **Windows** il motore non è mai stato eseguito: firme e verifiche dipendono da `ssh-keygen -Y` e i flussi con branch o worktree da `git`, entrambi da trovare nel `PATH`.

### 11.4 Costi osservati

Prezzi fissati nella config (per milione di token, input/output): Opus 4/20, Sonnet 2/10, Haiku 0.1/0.5, Fable 8/40. Con il provider `claude-code` la spesa passa dall'abbonamento; i costi sono calcolati ai prezzi della config.

| Che cosa | Costo |
|---|---|
| M7 in tutto (caso G0 dello scenario writer, sei G0, E0) | circa $17.5 |
| E0 lato IR (quattro file da zero) | $10.55: reviser $6.55, writer $1.91, revisore rischio $0.89, probe $0.65, scenario writer $0.30, verifier $0.25 |
| un G0 completo | $0.77 (M7) – circa $2.4–3.1 (M9, con i casi nuovi) |
| una revisione di G2 (verifier e probe) | $0.015–0.05, più circa $0.08 per il revisore del rischio |
| una chiamata del reviser | $0.12–0.40 |
| una Change tipica di un giro, non ad alto rischio | circa $0.75–1.00 (stima del piano $1.27) |
| catena dei giudici, 60 file × 3 letture (run 3) | $18.69: revisore rischio $10.82, probe $5.17, verifier $2.70 |
| M9 in tutto | circa $22.2 |

Non ci sono tetti di spesa attivi sulle esecuzioni di misura per istruzione del proprietario; `budgets` della config resta valido per i comandi.

---

## 12. Glossario

| Termine | Significato |
|---|---|
| **absorbed** | destino del codice a mano in un backport pronto: i byte della persona diventano il punto di partenza della rigenerazione |
| **adapter** | (pack) comando che esegue format, lint, build, test, package…; (provider) l'implementazione di un provider di modelli |
| **advisory** | finding che non blocca e va nel packet |
| **approvatori (file degli)** | `.sherpa/approvers/NNNN.yaml`, la catena firmata delle persone che possono firmare (solo con `signing: ssh`) |
| **asset** | file L2 nominato dall'IR con hash: token, catalogo testi, icone, animazioni |
| **baseline** | il risultato G0 accettato e firmato, con il fingerprint |
| **behind** | un flusso la cui base (IR congelati o branch) si è mossa |
| **Behavior packet** | il packet in parole del comportamento (scenari, cambiamenti, assunzioni…): confermato in un flusso, mostrato nella luce verde |
| **brief** | il documento d'intento scritto dall'intervista, approvato a G1 |
| **C1, C2, C3** | controlli del flusso B: scenario discriminante; scenari nuovi sul codice della persona; scenari esistenti |
| **canary** | riesecuzione dei casi dei giudici per vedere se un modello è cambiato |
| **CEL** | Common Expression Language, il linguaggio delle espressioni dell'IR |
| **Change, `CH-n`** | il record di sessione di un flusso |
| **cold proof** | rigenerazione a freddo di k unit di modello che devono passare gli stessi test |
| **composition** | il file IR del guscio dell'app |
| **convenzione `C-nnn`** | una risposta firmata a una domanda del brief, letta dagli autori dell'IR |
| **D1, D2, D3** | i tre livelli di determinismo: replay, comportamento, processo |
| **decision log** | registro append-only delle decisioni `D-n` |
| **delivery** | forma di consegna di un target: app o libreria |
| **discretion** | zona in cui l'implementer può scegliere |
| **divergenza** | passo in cui il codice della persona e l'IR in bozza osservano cose diverse |
| **domain** | il file IR dei concetti di business |
| **drift** | il codice generato non è quello del lock |
| **escalated** | finding passato a una persona dopo i giri o per regola |
| **exception packet** | packet che un flusso B emette quando esce dal ciclo; deciso da una persona |
| **feature** | il file IR di una feature verticale |
| **fingerprint** | gli hash di prompt, schemi, profili, casi, regole, pack, modelli registrati nel baseline |
| **finding** | ciò che un layer di gate trova, con evidenza e stato |
| **floor** | soglia datata di uno store o registry |
| **freeze** | il passaggio di un draft a frozen, dopo G2 e firma |
| **G0–G5** | eval, brief, IR, codice per target, composition, rilascio |
| **guess** | `g2.guess`: un punto in cui l'implementer dovrebbe indovinare; sempre una domanda a una persona |
| **hook** | punto neutro in cui il codice di persone aggiunge aspetto, animazione, accessibilità o prestazioni |
| **identity** | scope delle impostazioni che vivono nel release record |
| **IR** | rappresentazione intermedia: i file YAML domain, port, feature, composition |
| **ladder** | (IR) la scala L0–L4 degli elementi; (flusso B) i gradini token, platform-only, backport, seed, unit |
| **lock** | `sherpa.lock.json`, la mappa file → unit, chiave e hash |
| **Luce verde** | l'unica approvazione di un flusso (0183): dopo, solo programmi congelano, generano ed eseguono G3 |
| **mutation score** | frazione delle mutazioni di una feature che gli scenari notano |
| **oracolo** | `vectors.json` e `walks.json`, calcolati dall'interprete e memorizzati |
| **owner** | ruolo di approvazione principale fino a 0178; oggi non ci sono ruoli di persone |
| **pack** | la cartella che contiene tutto ciò che riguarda una piattaforma |
| **packet** | ciò che una persona approva, generato da programma, identificato da un hash |
| **packet/language** | il lint che tiene un packet in parole |
| **park** | un soggetto senza risposta oltre `changeWaitDays`, o la decisione di chiudere un flusso |
| **platform-expert** | ruolo tolto da 0178: ogni persona può approvare ogni atto |
| **platform-only** | destino di una modifica neutra che resta su una sola piattaforma come unit di persone |
| **policy** | il verdetto P1–P8 (G2) e Q1–Q8 (G3), in shadow |
| **port** | il file IR di una capacità di piattaforma, implementata da un modulo scritto da persone |
| **port-owner** | ruolo che solo può approvare G2 di un port |
| **probe** | lo `implementerProxy` che legge un IR come lo leggerebbe l'implementer |
| **profilo** | estensione L1 che annota elementi senza cambiarne il comportamento |
| **ratifica** | accettazione una tantum di approvazioni e baseline pre-M6a |
| **release record** | catena firmata dell'identità e delle versioni di un'app |
| **revalidate** | stato di un'unit il cui solo processo è cambiato: controlli senza riscrittura |
| **run log** | `.sherpa/runs/<run>.jsonl` |
| **scenario** | sequenza di eventi e attese di una feature, scritta dallo scenario writer e bloccata al freeze |
| **seed** | codice di persone tenuto finché passa i controlli dell'IR |
| **shadow** | calcolato e registrato, senza effetto |
| **snapshot** | copia, fatta dal motore, della firma degli elementi richiesti |
| **stale** | unit i cui input sono cambiati |
| **target** | una piattaforma (`ios`, `android`) come la nomina un pack |
| **token rung** | rotta del flusso B per una modifica che cambia solo valori di token |
| **unit** | un file generato, da template, dati o modello; o (scala) codice di persone tenuto con motivo |
| **upheld / dismissed** | finding confermato / respinto da una persona |
| **variance** | differenza di comportamento tra target dichiarata nell'IR |
| **vettori** | i record calcolati dall'interprete per ogni scenario |
| **Verify** | il controllo dei draft di un flusso prima della luce verde |
| **walks** | 30 cammini casuali per feature, in `walks.json` |
| **waiting** | in `flow.status`, chi deve agire, su che cosa e con quale metodo |
| **worktree** | git worktree in cui può vivere un flusso B, servito da un secondo server |

---

## Appendice A: dove codice e documenti divergono

Trovate verificando il documento contro il codice al commit `459cb29`. Vale il codice. **Stato al 2026-12-14:** i documenti sono stati allineati al codice; la colonna "Stato" dice dove. Il comportamento non è cambiato, tranne il tipo della voce 24 e le correzioni dei comportamenti sospetti 2 e 3 (sotto). Ciò che resta al proprietario è segnato **proprietario**.

| # | Documento | Che cosa diceva | Che cosa fa il codice | Stato |
|---|---|---|---|---|
| 1 | `README.md:158` | i test di view sono spenti e il sample non li accende | il sample ha `viewTests: true` | corretto (README) |
| 2 | `README.md:55` | i valori di macchina stanno sotto `adapters` nella config | la config del sample non ha `adapters`; i valori di macchina sono nelle impostazioni della persona (§8.1); `adapters` è deprecato | corretto (README) |
| 3 | `README.md:176` | `delivery show` dice anche spm, xcframework o maven | dice solo la forma (`app`/`library`) e da dove viene; `xcframework` non funziona | corretto (README) |
| 4 | `docs/protocol.md`, `src/server/rpc.ts:429` | `k` della prova a freddo vale 5 se assente | `src/core/api.ts:971` usa `options.k ?? 3` | corretto: il valore voluto è **3** (decisione 0073, M9: "the plan's k = 3 on 3 units"; il 5 veniva dallo studio `docs/m9/study-m9.md`); testo del parametro in `rpc.ts`, protocollo rigenerato; codice invariato |
| 5 | `docs/ide-guide.md:92,123`, doc del parametro in `rpc.ts:274` | le domande del lettore sono `Q-n` | sono `Q1`, `Q2`… senza trattino (`reader.ts:113`); `Q-n` sono le domande del brief | corretto (`rpc.ts`, protocollo rigenerato, IDE guide) |
| 6 | `docs/ide-guide.md:98` | il destino platform-only si sceglie al momento dell'approvazione | va scelto sul `flow.next` che prepara il Result packet (parametri `fate`, `reason`); una volta impostato `asked`, `flow.next` non esegue più nulla e aspetta la firma | corretto (IDE guide; testo del parametro `fate` in `rpc.ts`) |
| 7 | decisioni 0062/0114, `README.md` ("4 paused (budget)"), `docs/ide-guide.md:149` | i tetti di budget mettono in pausa con exit 4, controllati ovunque | `budgets.change` dà exit 3 con `waiting`; `changeBudget` (prima di read/scenari/revise) ignora i tetti high-risk, `changeCaps` (prima di Verify/Result) li usa; solo `run`/`ir`/`gate` danno exit 4 | corretto (README, IDE guide, note in 0062 e 0114); **proprietario**: se `changeBudget` debba leggere anche la coppia high-risk |
| 8 | `docs/ide-guide.md:148` | quando un flusso resta indietro "le sue firme non contano più" | annulla Behavior, Result e `asked`, **non** l'approvazione G1 del brief | corretto (IDE guide) |
| 9 | decisione 0113 | i finding advisory non arrivano alla Result | la Result li conta e li riporta come note (cambiato da 0170) | corretto (nota in 0113) |
| 10 | `docs/ide-guide.md:147`, `docs/protocol.md` §4 | ogni passo di un flusso si ferma tra le parti e la chiamata al modello in corso finisce prima | lo stop tra le parti (`Steps`) vale solo per Verify, Result packet, Result e ready; il motore smette di attendere la chiamata in corso invece di farla finire | corretto (protocollo §4, IDE guide, nota in 0114) |
| 11 | `README.md:18` | G4 ha quattro layer, con un'approvazione | G4 ha cinque layer (`drift`, `integrated`, `parity`, `pipeline`, `project`/`consumer`) e nessuna approvazione propria | corretto (README) |
| 12 | `README.md:189` | G5 ha i layer record, floors, local, package, approval | ha sette layer: anche `g4` e `online` | corretto (README) |
| 13 | `README.md:135` | ragioni dell'exception packet: major, high risk, port | anche rischio abbassato, capacità nuova o con testo d'uso cambiato, uso di dati nuovo | corretto (README) |
| 14 | descrizioni di `packet/language` | rifiuta ogni ID IR | rifiuta solo gli ID con forma da identificatore; le righe che iniziano con `**` sono esenti dal controllo YAML | corretto (README) |
| 15 | regola dei ruoli di G2 su un port | solo il port-owner agisce su un port | solo il port-owner **approva**, ma un owner può decidere (uphold/dismiss) i finding di G2 di un port | corretto (README) |
| 16 | `docs/ide-guide.md:15,123` | ogni guess dei giudici va a una persona | vale per i guess del probe (`g2.guess`); gli altri giudici seguono la regola ordinaria | corretto (IDE guide, protocollo §11, nota in 0170) |
| 17 | piano / README (regola del rischio abbassato) | un rischio abbassato attiva la revisione del rischio | vale a G2; G3 attiva il revisore solo con `risk.level: high` | corretto nel README; **proprietario**: il piano chiede il revisore anche a G3 per un rischio abbassato, il codice no |
| 18 | `docs/protocol.md` | le stringhe di comando di `gate.packet` e `gate.approve` elencano `G1\|G2\|G3`, quella di `gate.run` `G1–G4` | i parametri accettano anche G5 (e G4 per `gate.run`) | corretto (stringhe in `rpc.ts`, protocollo rigenerato; §6 del protocollo) |
| 19 | `docs/packs.md` | descrive il manifest | è indietro: mancano `viewTests.host`/`hostOnly`, `hosted`, `hostIds`, le guide per kind, `from: app.language`/`app.icon`, l'elenco completo degli adapter | corretto (`docs/packs.md`, che ora rimanda allo schema per il resto) |
| 20 | decisioni 0153/0157, messaggio d'errore in `src/core/targets.ts:223` | `release cut --version <v>` | la versione è posizionale: `release cut <app> <version>` | corretto (note in 0153 e 0157; i due messaggi in `targets.ts`, solo testo) |
| 21 | decisioni 0156/0157 | i pack passano a 0.4.0 con M17 | i pack sono ancora 0.3.0 | annotato in 0156 e 0157; **proprietario**: il bump a 0.4.0 e la rigenerazione del sample non sono fatti |
| 22 | `README.md:125`, `README.md:187` | scenarioWriter e diffReader "usati da M7/M8"; il canary non prende casi | sono in uso; il canary accetta `--case` | corretto (README) |
| 23 | descrizioni del fingerprint | `profiles` copre i profili | copre solo i profili del motore, non `.sherpa/profiles/` del progetto | corretto (README, `docs/profiles.md`); **proprietario**: se i profili del progetto debbano entrare nel fingerprint |
| 24 | `ChangeRecord.route` (`change.ts`) | union `token\|platform-only\|backport\|neutral` | `result.ts:405` scrive anche `"create"`, fuori dall'union | corretto nel tipo (`"create"` aggiunto all'union; solo il tipo) |
| 25 | testo di `flow.decide` | `park` parcheggia il flusso | `close` e `park` portano entrambi lo stato a `closed` (cambia solo il testo dell'esito) | corretto nei testi (`rpc.ts`, protocollo rigenerato, README; il CLI suggerisce `flow decide`); **proprietario**: se `park` debba essere uno stato distinto |
| 26 | decisioni del flusso | "al più due decisioni" per un flusso semplice | non è imposto dal codice: è un esito atteso, non un controllo | corretto (README, nota in 0170) |
| 27 | `docs/ide-guide.md` §3 | `question.close {subject, id, answer?, key?}` | i parametri sono `brief` (il soggetto: brief o IR) e `question`; `convention` è un testo (`src/server/rpc.ts`, `question.close`) | corretto (IDE guide, §2.10 e §6.2 qui) |
| 28 | `docs/ide-guide.md` §4 e §8 | i metodi `flow.<step>` avanzati sono solo per script | `flow.packet` e `flow.resultPacket` sono anche il modo previsto per mostrare i packet di Behavior e della Result; il testo di un packet non è nel record (`change.asked.packet` è l'hash) | corretto (IDE guide, §6.2 qui) |
| 29 | `docs/ide-guide.md` §3, testo del parametro `diff` di `flow.start` | il diff "della modifica" | senza worktree il diff non viene applicato: i controlli leggono i byte su disco, che la persona deve aver già scritto; i percorsi sono relativi alla radice del target; con worktree il diff è applicato su `HEAD` | corretto (IDE guide, §6.4 qui); testo del parametro in `rpc.ts` invariato |
| 30 | `src/server/rpc.ts`, `policy.show` | — | il metodo legge soltanto, ma non è marcato `reads: true`, quindi aspetta nella coda delle scritture (`policy.showG3` lo è) | **chiuso** (S0-16, decisione 0176): `policy.show` ora è `reads: true` e risponde subito, anche durante una scrittura |
| 31 | README, `docs/ide-guide.md` §3 | `sherpa serve …` | il pacchetto è privato; il comando è `dist/cli/main.js` dopo il build o `npx tsx src/cli/main.ts` | corretto (IDE guide, §9.1 qui) |

**Tre comportamenti sospetti**, trovati in sola lettura del codice, ora verificati con un test ciascuno in `test/change.test.ts` ("three behaviours suspected by reading the code"), con lo stand-in e i tool finti, senza modelli:

1. **Un flusso spec da intento resta fermo se lo scenario writer non tiene alcuno scenario.** Riprodotto. `proposeForChange` porta il flusso a `behavior` senza draft (il percorso del neutro di B); `flow.status` dice `revise`, il reviser rifiuta l'IR congelato, poi ogni `flow.next` fallisce a Verify ("has no draft to verify") con `waiting: null`: nessun draft si apre e nessuna domanda arriva. **Non corretto: proprietario.** La correzione è una scelta (chiedere di nuovo l'intento in un nuovo round, riproporre fino al limite, o aprire un exception packet), e `setIntent` rifiuta un flusso a `behavior`: non è un cambio locale. Il test è `it.skip` con la nota, e asserisce ciò che dovrebbe accadere (il flusso aspetta una persona).
2. **Una Result fermata a metà fa risultare il flusso `behind` per gli IR che ha già congelato.** Riprodotto (nel progetto, non in una copia: la copia è solo lo staging). `signResult` registrava in `made` le versioni congelate solo a Result completa; fermata dopo le freeze, il flusso cadeva `behind` per le sue stesse freeze, perdeva la firma di Behavior e spostava in `voided` le approvazioni G2 delle IR appena congelate. **Corretto, in parte:** `signResult` raccoglie in `made` ciò che congela man mano, ma **in memoria**: lo scrive nel record del flusso (`made` e `result.frozen`) solo alla fine o nel `catch` (`src/core/change/result.ts`). Un processo che muore a metà perde quindi le freeze già fatte, da cui il difetto C-4 dell'audit; S1-03 di `docs/followup/plan.md` lo rende vero scrivendo ogni freeze man mano. Per il resto: `flow.approve` lascia cadere il packet firmato (che non descrive più ciò che resta) e `flow.next` ne prepara uno nuovo, che la persona firma. Ogni approvazione resta legata a un packet firmato.
3. **`flow.revise` su un flusso B `neutral` può tentare di rivedere un IR congelato.** Riprodotto. Dopo un intento neutro (nessun draft), `flow.status` diceva `revise`; `changeRevise` contava una revisione e poi falliva sull'IR congelato; il flusso proseguiva a `check` solo al passo dopo. **Corretto:** a `behavior` senza draft `flow.status` porta a `check` (C2/C3 e le walk decidono, come per il neutro), e `changeRevise` rifiuta un IR congelato prima di contare la revisione.
