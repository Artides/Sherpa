# 15 Diagrams (`UML`)

> **SP-D, drafted 2026-12-18; recommendations taken under decision 0210.** Every open question below is answered by its recommendation so that M9 can be built; the owner reviews them before M11. The questions, each marked "Decided 2026-12-18 (0210): the recommendation.":
>
> - **Q-UML-1** Node and member IDs are built from element IDs, not list positions (the M3 diagrams use positions; their goldens change).
> - **Q-UML-2** Diagram, node and edge hashes are purpose-tagged value hashes, like every other hash (the M3 diagrams hash untagged JSON).
> - **Q-UML-3** Positions a person moves are written by a plain write, `diagram.layout`, not a signed act.
> - **Q-UML-4** The package diagram belongs to the composition; the trace diagram belongs to the brief, with the ID `brief:<name>#trace`.
> - **Q-UML-5** Sequence diagrams are listed for written scenarios; a walk's is served by ID on request.
> - **Q-UML-6** A composition's storyboard fills the screens and states its features' own runs never reach from its journeys.
> - **Q-UML-7** The Markdown view record `.sherpa/views/<id>.md` is written with every write of its IR file, drafts included.
> - **Q-UML-8** The use-case diagram is drawn per feature, with the person and the owners of third-party and platform ports as its only actors (plan Q8, applied).

## Purpose

The engine serves the IR to people as typed diagrams, an outline and a storyboard, so that a client (the IDE first) draws UML views of the specification without reading YAML or parsing text. This file fixes the diagram model and its stable IDs and hashes, the mapping of each IR kind to its UML diagrams (D1 to D11 of plan §7.2), the PlantUML and Mermaid exports, the read methods and their wire, the outline, the storyboard of a feature and across features, and the two records under `.sherpa/views/`. Layout is never the engine's: it serves structure; the client places it.

## Concepts

- **IR file, element, element ID, nameable element, origin, requirement, alias, composition, journey:** [02-ir.md](02-ir.md). **Scenario, walk, record, view tree, storyboard, sequence data, stored oracle, Markdown view:** [04-semantics.md](04-semantics.md). **Trace matrix:** [02-ir.md](02-ir.md) FS-IR-85, [14-protocol.md](14-protocol.md) FS-PROTO-37. **Read, write, `base`, scoped call:** [14-protocol.md](14-protocol.md).
- **Diagram:** typed data with an ID, a kind, a title, a subject (`{ir, version, element?}`, or a brief), the files it draws from with their versions, **nodes**, **edges**, **groups**, the engine's diagnostics attached to node or edge IDs, and a hash. It holds no position, size, colour or route.
- **Node:** an ID, a kind, a name, a title, stereotypes, **compartments** of **members**, tagged values, an optional group, an optional source reference and a hash. **Edge:** an ID, a kind, two ends (a node, and optionally a member, a role, a multiplicity and whether it can be navigated to), a structured **label** (`event`, `guard`, `effect`, `text`), stereotypes, tagged values, an order (for messages), a source reference and a hash. **Group:** a package frame, a partition or a subsystem, with an ID, a name, stereotypes and a parent group.
- **Closed lists:** diagram kinds `class`, `state-machine`, `activity`, `sequence`, `navigation`, `component`, `deployment`, `package`, `use-case`, `trace`; node kinds `class`, `state`, `initial`, `final`, `entry-point`, `exit-point`, `action`, `decision`, `activity-final`, `flow-final`, `lifeline`, `component`, `interface`, `deployment-node`, `artifact`, `package`, `note`, `actor`, `use-case`, `requirement`, `scenario`; edge kinds `association`, `composition`, `dependency`, `transition`, `control-flow`, `exception-flow`, `message`, `assembly`, `delegation`, `provides`, `requires`, `deployment`, `anchor`; compartment kinds `attributes`, `operations`, `literals`, `constraints`, `entry`, `internal`, `notes`; stereotypes `entity`, `value`, `enumeration`, `error`, `signal`, `interface`, `raises`, `navigation`, `subsystem`, `component`, `navigates`, `import`, `imported`, `call`, `send`, `trace`, `verify`, `derive`. A minor protocol version may add to a list; a client treats an unknown value as a plain one.
- **Source reference:** where an element is written: the project-relative file, the IR ID, the element's JSON Pointer, the span of its value and the span of its ID.
- **ID path:** an element's path in its file where every list position is replaced by the item's ID (`/screens/LoanList/machine/states/loaded`), or, for an item with no ID, by the key the IR declares for it (a requirement's alias, a consumer's alias, an ignored pair's state and event).
- **Outline:** the tree of a file's elements with their kinds, IDs, titles and source references (FS-UML-25). **Storyboard:** one view tree per screen and state (FS-UML-26, FS-UML-27).
- **Layout:** positions a person gave to nodes of a diagram, kept in `.sherpa/views/layout.yaml` (FS-UML-30).

## Rules

### The model

#### FS-UML-01 A diagram is structure with no geometry

A diagram holds exactly the members of the Concepts, and no position, size, colour, font or edge route. Its kinds, node kinds, edge kinds, compartment kinds and stereotypes come only from the closed lists. Labels are structured: a transition's event, guard and effects are separate parts, never one string to parse. A diagram is computed in memory from the project snapshot (or a frozen copy, FS-UML-22) and is never written to the project.

- **Source:** plan §7.3 ("no geometry; layout is the client's"), §7.6 (typed diagrams only, no client-side derivation from YAML or text); M3 report.
- **Acceptance:**
  - `fs_uml_01_diagram_has_no_geometry`: *Given* every diagram of Lend as JSON, *when* their member names are collected at every depth, *then* none names a position, size, colour or route, and every kind is in its closed list.
  - `fs_uml_01_transition_label_is_structured`: *Given* the state diagram of `LoanLifecycle`, *when* the transition with a guard is read, *then* its label has the event and the guard in separate parts.

#### FS-UML-02 Which diagrams each subject has

Every IR file of the working snapshot (each draft and each current frozen version) has these diagrams, in this order, and no others:

| Subject | Diagrams (ID) |
|---|---|
| domain file | D1 class (`<ir>#class`); D3 one state machine per lifecycle (`<ir>#state/<lifecycle>`) |
| port file | D2 class as interface (`<ir>#class`); D3 its protocol (`<ir>#state/protocol`) |
| feature file | D3 one state machine per screen (`<ir>#state/<screen>`); D4 one activity per use case (`<ir>#activity/<useCase>`); D5 one sequence per written scenario (`<ir>#sequence/<scenario>`); D6 navigation (`<ir>#navigation`); D10 use cases (`<ir>#use-case`) |
| composition file | D7 components (`<ir>#component`); D8 deployment (`<ir>#deployment`); D9 packages of the whole project (`<ir>#package`) |
| brief | D11 trace (`brief:<name>#trace`) |

A file that does not load has no diagram and is listed among the `problems` of `ir.diagrams` with its diagnostics. A walk's sequence (`<ir>#sequence/<walk>`) is served on request and not listed (Q-UML-5).

- **Source:** plan §7.2 (D1–D11 and their sources), §7.5 (placement: D10, D11 and the methods in M9); observed in the M3 diagrams (`crates/sherpa-uml`, goldens of Lend); Q-UML-4, Q-UML-5.
- **Acceptance:**
  - `fs_uml_02_lend_has_every_kind`: *Given* Lend's eight files and its brief, *when* every diagram is listed, *then* each of the ten kinds occurs.
  - `fs_uml_02_lend_diagram_list`: *Given* the same project, *when* `ir.diagrams` runs, *then* the IDs, kinds and titles equal the reviewed snapshot, in the order of the table.

#### FS-UML-03 IDs are built from IR IDs and element IDs, never from positions

- A **diagram ID** is the subject (an IR ID, or `brief:<name>`), `#`, the kind's word (`class`, `state`, `activity`, `sequence`, `navigation`, `component`, `deployment`, `package`, `use-case`, `trace`), and `/<element ID>` when the diagram draws one element.
- A **node ID** of an IR element is `<ir>#<ID path>`; a node with no element of its own (an initial pseudostate, a final state, the person, a lifeline, a partition's group, a target, an artifact, a brief entry) is `<diagram ID>~<role>`, with a role built from names, never from a count.
- An **edge ID** is the node-ID form of the element it draws (a transition, a route, a wiring consumer, a requirement, a field's relation), else `<from>-><to>:<kind>:<cause>`.
- A **member ID** is its node's ID, `/`, and the member's ID path relative to the node.

Within one diagram, node IDs are unique, edge IDs are unique, and every edge's ends name nodes of the diagram. The same element has the same node ID in every diagram and in the outline (FS-UML-25). An edit that adds, removes or reorders other elements never changes an element's ID; a rename changes it ([08-flows.md](08-flows.md) FS-FLOW-20; the preview names old and new IDs).

- **Source:** plan §7.4 ("IDs depend on IR IDs and paths only, never on position"), §4.2 ("IDs are stable under unrelated edits"); Q-UML-1.
- **Acceptance:**
  - `fs_uml_03_ids_are_unique_and_edges_point_at_nodes`: *Given* every diagram of Lend, *when* its IDs are checked, *then* node and edge IDs are unique per diagram and every edge end names a node.
  - `fs_uml_03_ids_survive_an_unrelated_insertion`: *Given* `lend.domain` and a copy with a new type inserted before `Loan` and a new state inserted first in `LoanLifecycle`, *when* both class and state diagrams are computed, *then* every node, edge and member ID of the original occurs in the copy for the same element.
  - `fs_uml_03_member_id_is_relative`: *Given* the class diagram of `lend.domain`, *when* the member for `Loan`'s field `friend` is read, *then* its ID is `lend.domain#/types/Loan/fields/friend` and the node's ID is `lend.domain#/types/Loan`.

#### FS-UML-04 Every node and edge says where it is written

A node or edge that draws an IR element carries its source reference; members carry theirs. Each span lies inside its file's text, and the ID span lies inside the value span. The diagram's file list holds each file a source reference points into, with that file's version ([14-protocol.md](14-protocol.md) FS-PROTO-08), so a client knows whether its buffer still matches.

- **Source:** plan §7.3 (`SourceRef`), §7.6 ("reveal" when the buffer's hash equals the diagram's source), §4.2 ("every span lies inside its file").
- **Acceptance:**
  - `fs_uml_04_every_span_lies_in_its_file`: *Given* every diagram of Lend and generated schema-valid IR files (property), *when* each source reference is resolved against its file's text, *then* every span is inside the text and every ID span inside its value span.
  - `fs_uml_04_imported_class_names_its_file`: *Given* the class diagram of `lend.loan-store`, which draws `Loan` from `lend.domain`, *when* its file list is read, *then* it names both files with their versions.

#### FS-UML-05 Hashes say what changed, and only that

Each node and each edge has the value hash of its own members (purposes `diagram-node/1`, `diagram-edge/1`), and the diagram the value hash of all its members (`diagram/1`), as [01-records.md](01-records.md) FS-REC-13 says. Computing a diagram twice from equal inputs gives equal hashes; an edit to a file a diagram does not draw from never changes it.

- **Source:** plan §7.4 (per-node and per-edge hashes let a client redraw only what changed); [01-records.md](01-records.md) FS-REC-13; Q-UML-2.
- **Acceptance:**
  - `fs_uml_05_listing_and_lookup_agree_and_repeat`: *Given* Lend, *when* the list is computed twice and each listed diagram is fetched, *then* the two lists are equal and each fetched diagram's hash equals its listed hash.
  - `fs_uml_05_edit_elsewhere_keeps_the_hash`: *Given* Lend and a copy whose `lend.friends` has one title changed, *when* the class diagram of `lend.domain` is computed on both, *then* the hashes are equal.
  - `fs_uml_05_hashes_are_purpose_tagged`: *Given* one diagram, *when* its hash is recomputed as the `diagram/1` value hash of its other members, *then* the two are equal.

#### FS-UML-06 Labels are neutral

Diagrams name only what the IR names. No diagram names a platform, framework or tool, except the deployment diagram, whose nodes are the targets by their configured IDs. No diagram names the engine.

- **Source:** plan §7.2 ("Labels are neutral. Platform words appear only in the deployment diagram"); principles FS-PRIN-17, FS-PRIN-20.
- **Acceptance:**
  - `fs_uml_06_only_deployment_names_targets`: *Given* every diagram of Lend, *when* each name, title, label and tag is searched for the target IDs and the platform words of FS-PRIN-17's list, *then* only the deployment diagram holds target IDs and none holds a platform word.

### The mappings

#### FS-UML-07 D1: a domain file as a class diagram

Each type is a class with stereotype «entity», «value» or «enumeration»; its fields are attributes with their types, the identity field marked `{id}`; its invariants are a constraints compartment, each holding its expression verbatim; an enumeration's values are literals. Each error is a class «error» and each event a class «signal», with their fields as attributes. A field whose type names a type of the file, or of a file it requires, draws an edge from the field's member: an association to an entity, a composition to a value, a dependency to an enumeration; the far end's role is the field's ID and its multiplicity `1`, `0..1` for an optional field, `0..*` for a list, and a map adds a tagged value `qualifier` with the key type. A type of another file is drawn once, «imported», in a package group named by its alias and file.

- **Source:** plan §7.2 D1; observed in the M3 diagrams (`lend.domain#class` golden).
- **Acceptance:**
  - `fs_uml_07_class_diagram_of_the_domain`: *Given* `lend.domain`, *when* its class diagram is computed, *then* `Loan` is a class «entity» and its field `friend` draws an association to `Friend` with role `friend` and multiplicity `1`.
  - `fs_uml_07_invariant_is_a_constraint`: *Given* the same diagram, *when* `Loan`'s constraints are read, *then* the invariant citing G-4 is there with its expression verbatim.

#### FS-UML-08 D2: a port as an interface

The port is a class «interface» named by its IR ID, with its operations (`op(in: T): Out`), and tagged values `owner` (party and name) and `optional`; a notes compartment lists its capabilities with their purpose (in the project's first language) and its data uses. Its types are drawn as in D1, its errors as «error» classes and its events as «signal» classes; each operation that can fail draws a «raises» dependency to each error it maps, tagged with the error's `effect`.

- **Source:** plan §7.2 D2; [02-ir.md](02-ir.md) (port owner, optional, errors with `effect`); observed in the M3 diagrams (`lend.loan-store#class`).
- **Acceptance:**
  - `fs_uml_08_save_raises_its_timeout`: *Given* `lend.loan-store`, *when* its class diagram is computed, *then* `save` is an operation of the «interface» node, and a «raises» edge from it reaches the timeout error tagged with the effect the IR declares.

#### FS-UML-09 D3: state machines

A domain lifecycle, a port's protocol and a screen's view-state machine are each a state machine: an initial pseudostate with a transition to the initial state; one state per state, terminal states drawn as final; one transition per transition (one edge per `from` state), labelled with the event, the guard and, for a screen, the assignments and effects in words; a screen state's entry effects in an entry compartment; ignored pairs in the state's internal compartment, each with its rationale.

- **Source:** plan §7.2 D3; [02-ir.md](02-ir.md) FS-IR-19 (machines), FS-IR-36 (protocol); observed in the M3 diagrams.
- **Acceptance:**
  - `fs_uml_09_ignored_pair_is_internal`: *Given* `LoanLifecycle` with its ignored pair (`due`, `reachDue`), *when* its diagram is computed, *then* state `due` has an internal member for `reachDue` holding the rationale, and no transition edge for it.
  - `fs_uml_09_terminal_state_is_final`: *Given* the same machine, *when* the diagram is computed, *then* `returned` and `lost` are final states.

#### FS-UML-10 D4: a use case as an activity

A use case is an activity in its own partition, with one partition per port alias it calls. Steps follow one another by control flows from an initial node: `check` is a decision with an edge, labelled with its cause, to a flow-final «error» node of the error it raises; `let` and `return` are actions (`return` then reaches the activity final); `call` is an action «call» in the port's partition, with one exception flow per error it maps; `apply` is an action «send» naming the machine, event and target. Preconditions and postconditions are notes in the use case's partition.

- **Source:** plan §7.2 D4; observed in the M3 diagrams (`lend.loans#activity/lendThing`).
- **Acceptance:**
  - `fs_uml_10_call_is_in_the_port_partition`: *Given* `lendThing`, *when* its activity is computed, *then* its `call` of the store's `save` is an action «call» in the store's partition, with one exception flow per error it maps.

#### FS-UML-11 D5: a scenario as a sequence

A scenario's sequence is its run by the reference interpreter, computed in memory ([04-semantics.md](04-semantics.md) FS-SEM-47, FS-SEM-48): one lifeline per lifeline of the sequence data, in their order; one message edge per message, ordered by its number, labelled in words, and tagged with its kind and its step. A failing run is drawn up to the failing step, and the failure is a diagnostic attached to the last message (or to the person when there is none) with the step and the element.

- **Source:** plan §7.2 D5; [04-semantics.md](04-semantics.md) FS-SEM-47, FS-SEM-48; observed in the M3 diagrams.
- **Acceptance:**
  - `fs_uml_11_lifelines_follow_the_sequence_data`: *Given* `lend.loans`' scenario `lendOne`, *when* its sequence is computed, *then* its lifelines and messages equal its sequence data's, in order.
  - `fs_uml_11_failure_is_attached`: *Given* a scenario failing at step 3, *when* its sequence is computed, *then* no message is of a later step and the failure's rule is a diagnostic on the last message.

#### FS-UML-12 D6: a feature's navigation

Screens are states «navigation»; each navigation entry is an entry point with a transition to its screen; each route is a transition from its screen to its target, labelled with its ID and kind and with the event it sends on arrival, and tagged with its kind (`push`, `modal`, …); each exit is an exit point reached from its screen.

- **Source:** plan §7.2 D6; [02-ir.md](02-ir.md) (routes, `modal`, Q-IR-3); observed in the M3 diagrams.
- **Acceptance:**
  - `fs_uml_12_modal_route_is_tagged`: *Given* `lend.loans`, *when* its navigation is computed, *then* the route `openNew` to `AddLoan` is a transition tagged `kind: modal`, and the exit `openFriends` is an exit point reached from `LoanList`.

#### FS-UML-13 D7: a composition's components

The app is a group «subsystem»; each composed feature is a component «component»; each wiring is a provided interface on its port, joined to each consumer by an assembly tagged with the wiring's `scope`; the app's entry is an entry point with a delegation to the feature it opens; each navigation link is a «navigates» dependency from the exit's feature to the entry's, labelled `from → to`.

- **Source:** plan §7.2 D7; [02-ir.md](02-ir.md) FS-IR-58, FS-IR-59; observed in the M3 diagrams (`lend.app#component`).
- **Acceptance:**
  - `fs_uml_13_shared_store_has_two_consumers`: *Given* `lend.app`, *when* its components are computed, *then* the wiring `oneStore` is one interface with two assemblies, from `loans` and `friends`, each tagged `scope: app`.

#### FS-UML-14 D8: deployment on each target

Each target of the app is a deployment node; each composed feature is an artifact (tag `kind: generated`) on each; each wired port with a module on a target is an artifact (tag `kind: native`) named by its module, with its port; a required port with no module on a target and not optional carries the diagnostic `port/no-implementation` on that target's node.

- **Source:** plan §7.2 D8; [02-ir.md](02-ir.md) FS-IR-34, FS-IR-59; observed in the M3 diagrams (`lend.app#deployment`).
- **Acceptance:**
  - `fs_uml_14_missing_module_is_a_diagnostic`: *Given* `lend.app` with the contacts port's Android module removed, *when* the deployment is computed, *then* the Android node carries `port/no-implementation` naming `contacts`.

#### FS-UML-15 D9: the project's packages

One package per IR file of the working snapshot, named by its ID and tagged with its kind and version; one «import» dependency per requirement, labelled with its alias and range, from the requiring file to the required one. It is served as a diagram of the composition (Q-UML-4).

- **Source:** plan §7.2 D9; observed in the M3 diagrams (`lend.app#package`).
- **Acceptance:**
  - `fs_uml_15_every_requirement_is_an_import`: *Given* Lend, *when* the package diagram is computed, *then* it has eight packages and one «import» per requirement of every file, each with its alias and range.

#### FS-UML-16 D10: a feature's use cases

The feature is the system boundary (a group). Each use case is a use-case node. The person is one actor, associated with each use case that a screen of the feature runs. Each port the use case calls, directly or through another use case, whose owner is `third-party` or `platform` gives one secondary actor named by the owner's name and tagged with the party, associated with that use case; ports owned by `us` give none. Each brief entry an element of the use case cites in its origin (directly or by inheritance) is a requirement node, and the use case has a «trace» dependency to it. No other actor exists.

- **Source:** plan §7.2 D10, §9 Q8 ("the first": the person and port owners only); [02-ir.md](02-ir.md) FS-IR-13 (origin, inheritance), FS-IR-85; Q-UML-8.
- **Acceptance:**
  - `fs_uml_16_friends_use_cases`: *Given* `lend.friends`, *when* its use-case diagram is computed, *then* `pickContact` is associated with the person and with one secondary actor, the platform owner of the contacts port, and the store (owner `us`) gives no actor.
  - `fs_uml_16_use_case_traces_its_entries`: *Given* `lend.loans`, *when* the diagram is computed, *then* `lendThing` has a «trace» dependency to R-2.

#### FS-UML-17 D11: the trace diagram of a brief

The trace diagram draws the trace matrix ([14-protocol.md](14-protocol.md) FS-PROTO-37) of one brief: each brief statement is a requirement node; each element the matrix lists is a node in its file's group with a «trace» dependency to each entry it cites; each scenario that covers an element is a scenario node with a «verify» dependency to it; each generated unit of an element is an artifact in its target's group with a «derive» dependency to it. Entries no element cites, and top-level elements that cite none, carry the diagnostics `trace/uncited-entry` and `trace/uncited-element`.

- **Source:** plan §7.2 D11; [02-ir.md](02-ir.md) FS-IR-85; S5-04.
- **Acceptance:**
  - `fs_uml_17_r2_is_traced_to_units`: *Given* Lend after E01, *when* `brief:lend#trace` is computed, *then* R-2 is reached by `lendThing` («trace»), `lendThing` by its scenarios («verify»), and by its units on both targets («derive»).
  - `fs_uml_17_uncited_entry_is_marked`: *Given* a brief with an R-n no element cites, *when* the diagram is computed, *then* its node carries `trace/uncited-entry`.

### Text exports

#### FS-UML-18 PlantUML for every kind, Mermaid where it can, and what was lost

`ir.diagramText {diagram, format, version?, flow?}` returns `{text, lossy}`. PlantUML draws every kind. Mermaid draws class diagrams, state machines and navigation as state diagrams, and sequences; every other kind is drawn as a flowchart, and `lossy` names what was flattened (the kind, stereotypes or compartments the format cannot hold). Texts are deterministic, name nodes by short aliases in node order, and carry the diagram's title; they are exports, and nothing reads them back.

- **Source:** plan §7.5 (PlantUML covers every kind; Mermaid falls back to a flowchart; `lossy`); observed in the M3 diagrams (`text` exports and goldens).
- **Acceptance:**
  - `fs_uml_18_golden_diagrams`: *Given* Lend, *when* every diagram is computed as JSON, PlantUML and Mermaid, *then* each equals its reviewed golden.
  - `fs_uml_18_flowchart_says_lossy`: *Given* `lend.app#component`, *when* it is exported as Mermaid, *then* `lossy` says it was drawn as a flowchart; *and* as PlantUML, `lossy` is empty.

### The reads

#### FS-UML-19 `ir.diagrams` lists, `ir.diagram` fetches, and an unchanged diagram is not sent

`ir.diagrams {id?, version?, flow?}` lists the diagrams of the project, or of one subject (an IR ID or `brief:<name>`), as `{id, kind, title, subject, hash}` in FS-UML-02's order, with the `problems` of files that did not load. `ir.diagram {diagram, known?, version?, flow?}` returns the diagram, or `{unchanged: true, hash}` when `known` equals its current hash. An ID that names no diagram is refused (`diagram/unknown`, exit 2).

- **Source:** plan §7.4 (refresh), §7.5 (the methods).
- **Acceptance:**
  - `fs_uml_19_known_hash_is_unchanged`: *Given* the hash of `lend.loans#navigation` from the list, *when* `ir.diagram` is called with it as `known`, *then* it answers `unchanged: true` with that hash.
  - `fs_uml_19_unknown_diagram_is_usage`: *Given* Lend, *when* `ir.diagram {diagram: lend.loans#state/Nowhere}` is called, *then* it exits 2 with `diagram/unknown`.

#### FS-UML-20 A frozen version, and a draft beside it

With `version`, the diagram reads draw a frozen version of the file from its frozen copy ([02-ir.md](02-ir.md)), and its scenarios' sequences from its stored oracles ([04-semantics.md](04-semantics.md) FS-SEM-38); without it, the working snapshot (the draft, or the current frozen version). A version the file never had is refused (`ir/version-unknown`, exit 2). Diagrams of a frozen version and of the draft beside it use the same IDs for the same elements, so a client can compare them node by node.

- **Source:** plan §7.5 (`version?`), §7.6 ("a draft beside its last frozen version using `version?`").
- **Acceptance:**
  - `fs_uml_20_frozen_and_draft_share_ids`: *Given* E04 with `lend.loans` 0.2.0 drafted beside frozen 0.1.0, *when* `lend.loans#navigation` is read at both, *then* nodes of unchanged screens have equal IDs and equal hashes but for their source references.

#### FS-UML-21 Diagram reads are pure and quick

Every read of this file is a read of [14-protocol.md](14-protocol.md): it writes nothing, takes no lock, runs no model and no tool, and on the reference app answers within FS-PROTO-06's bound during a long write. A sequence is computed by running the interpreter in memory and is never stored. Computing any diagram, outline or storyboard twice, in two processes, gives byte-identical results.

> **Note 2026-12-18 (M9, part 3):** `fs_uml_21_same_bytes_in_two_processes` runs `sherpa ir diagram <id> --json` in two `sherpa` processes for every diagram `sherpa ir diagrams --json` lists on Lend.

- **Source:** plan §7.5 ("all are pure reads over the snapshot"); principle FS-PRIN-13; [04-semantics.md](04-semantics.md) FS-SEM-01 (M3 report: "a cross-process test comes with the CLI commands in M9").
- **Acceptance:**
  - `fs_uml_21_reads_write_nothing`: *Given* Lend in the middle of E04, *when* every diagram, its two text forms, every outline and every storyboard are read, *then* the project and settings folder are byte-identical before and after.
  - `fs_uml_21_same_bytes_in_two_processes`: *Given* Lend, *when* `sherpa ir diagram <id> --json` runs for every diagram in two separate processes, *then* each pair of outputs is byte-identical.

### What the IDE builds on

#### FS-UML-22 Everything a UML view needs is served typed

For each kind, a client can draw, select, reveal and speak the diagram from the diagram alone: every node has a name and a kind, every edge a structured label and its ends' roles and multiplicities, every element a source reference, every diagnostic a node or edge ID. A client never needs the IR's YAML or the text exports to draw a diagram, and the engine never returns geometry. The `workspace` and `flow` events ([14-protocol.md](14-protocol.md) FS-PROTO-25) tell a client when to ask again; the hashes tell it what to redraw.

- **Source:** the owner (UML visualisation of the IR in the IDE, plan §7); plan §7.6 (requirements on the IDE for diagrams: typed diagrams only, structured labels for spoken names, layout by the client).
- **Acceptance:**
  - `fs_uml_22_every_node_can_be_named_and_revealed`: *Given* every diagram of Lend, *when* each node is checked, *then* it has a non-empty name, and every node drawing an IR element has a source reference with an ID span.

#### FS-UML-23 Which methods start a change from a diagram

A diagram is read-only. A client offers changes from it only through flows: a rename through `flow.preview` and `flow.start` with entry `refactor`, any other change through `flow.start` with entry `intent` or `feature` ([08-flows.md](08-flows.md) FS-FLOW-02). No method takes a diagram, a node or an edge as content to write.

- **Source:** plan §7.6 ("read-only, with 'Propose change…' and 'Rename…' starting spec flows"); principle FS-PRIN-02.
- **Acceptance:**
  - `fs_uml_23_no_method_writes_a_diagram`: *Given* the method table, *when* every write's parameters are listed, *then* none takes a diagram, node or edge, but `diagram.layout`, which takes node IDs and positions only.

#### FS-UML-24 A rename tells a client how IDs move

`flow.preview` for a rename ([08-flows.md](08-flows.md) FS-FLOW-20) lists, for each element it renames, its node ID before and after, so a client can carry positions and selection across. The engine moves no position itself.

- **Source:** plan §7.4 ("a rename is a flow whose preview lists old and new names, so a client can carry positions over").
- **Acceptance:**
  - `fs_uml_24_preview_lists_node_ids`: *Given* E05's rename of a screen, *when* `flow.preview` runs, *then* it lists the screen's node ID before and after, and those of its states.

### The outline

#### FS-UML-25 `ir.outline` is the file's tree of elements

`ir.outline {id, version?, flow?}` returns the IR file's ID, kind, status, version and file version, and the tree of its elements in written order: each element with an ID (and each keyed item of FS-UML-03), with its kind, its ID, its title when it has one, its node ID as FS-UML-03 builds it, its source reference, and its children. Every nameable element of [02-ir.md](02-ir.md) appears, at its depth.

- **Source:** plan §7.5 (`ir.outline`: the file's elements with kinds, titles and source references), §7.1 (the old IDE parsed YAML for its outline, F-17, F-18).
- **Acceptance:**
  - `fs_uml_25_outline_of_loans`: *Given* `lend.loans`, *when* `ir.outline` runs, *then* its top level lists its use cases, errors, screens, navigation entries, routes and exits, scenarios and strings in written order, and `LoanList`'s children include its machine's states with node IDs equal to those of `lend.loans#state/LoanList`.

### The storyboard

#### FS-UML-26 A feature's storyboard

`ir.storyboard {id, version?, flow?}` on a feature returns [04-semantics.md](04-semantics.md) FS-SEM-44's frames (one per screen and state, with the view tree, the scenario or walk and the step it came from, or `unreached`), read from the stored oracles for a frozen version and computed for a draft; and the feature's navigation as data: its entries with their screens, its routes from screen to screen with their kinds, and its exits with the screens they leave from.

- **Source:** [04-semantics.md](04-semantics.md) FS-SEM-44, FS-SEM-38; plan §7.1 (the old IDE parsed YAML for its storyboard, F-23), §7.6.
- **Acceptance:**
  - `fs_uml_26_frames_and_routes`: *Given* frozen `lend.loans`, *when* `ir.storyboard` runs, *then* its frames equal FS-SEM-44's on the stored records, and its routes include the modal route `openNew` to `AddLoan`.

#### FS-UML-27 A composition's storyboard spans features

`ir.storyboard` on a composition returns, per composed feature in the composition's order, its alias, IR and frames as FS-UML-26 says; a pair the feature's own runs leave unreached takes the view tree of the first record of the composition's journeys (in written order, steps in order) whose top screen and state are that pair, marked as coming from that journey and step. It also returns the app's entry (feature and screen), and each navigation link as an edge from the screen its exit leaves to the screen its entry opens, across features, with the link's ID.

- **Source:** the owner (2026-12-16: features that reach each other; plan §5 M3+ notes: "the IDE's storyboard spans features"); [02-ir.md](02-ir.md) FS-IR-58, FS-IR-86; [04-semantics.md](04-semantics.md) FS-SEM-59; Q-UML-6.
- **Acceptance:**
  - `fs_uml_27_link_crosses_features`: *Given* `lend.app`, *when* `ir.storyboard` runs, *then* it holds the frames of `loans` and `friends`, and the link `toFriends` joins `loans.LoanList` (which its exit `openFriends` leaves) to `friends.FriendList` (which the entry `main` opens).
  - `fs_uml_27_journey_fills_an_unreached_pair`: *Given* a copy of Lend where only a journey reaches `friends.FriendList` in one of its states, *when* the composition's storyboard is read, *then* that frame's tree comes from the journey's first such record, marked with the journey and step.

### The view records

#### FS-UML-28 The Markdown view of each IR file is kept beside it

Every write that writes `.sherpa/ir/<id>.yaml` writes, in the same write or apply, `.sherpa/views/<id>.md` with exactly the Markdown view of the file's content ([04-semantics.md](04-semantics.md) FS-SEM-45); a write that removes the IR file removes its view. No gate, prompt or step reads the view record: each computes the view it needs. `check` reports a view whose bytes differ from its file's view (`view/stale`) or that has no IR file (`view/orphan`); `records.normalize` ([14-protocol.md](14-protocol.md) FS-PROTO-40) rewrites or removes it.

- **Source:** [01-records.md](01-records.md) (the map: `views/<id>.md`, detailed here); S4-09; old `ir.view` (a separate command); Q-UML-7.
- **Acceptance:**
  - `fs_uml_28_view_written_with_its_file`: *Given* E01 after its domain kind is written, *when* `.sherpa/views/lend.domain.md` is read, *then* it equals the Markdown view of the draft, byte for byte.
  - `fs_uml_28_edited_view_is_stale`: *Given* that view edited by hand, *when* `check` runs, *then* it reports `view/stale` at the view, and no gate's result changes.

#### FS-UML-29 Positions are read with `diagram.positions`

`diagram.positions {diagram}` is a read returning, for one diagram, the positions kept in `.sherpa/views/layout.yaml` for its node IDs, the file's version, and the kept node IDs the diagram no longer has (`orphans`).

- **Source:** plan §9 Q13 (positions in a project file, shared by a team).
- **Acceptance:**
  - `fs_uml_29_orphan_positions_are_listed`: *Given* positions kept for a screen node, *when* that screen is renamed by E05 and `diagram.positions` is read, *then* the old node ID is among the orphans.

#### FS-UML-30 Positions are written only by `diagram.layout`

`diagram.layout {diagram, positions: [{node, x, y}], base?}` is a write that sets the positions of nodes of one diagram in `.sherpa/views/layout.yaml` (a committed record in canonical form: diagram IDs, then node IDs, sorted; `x` and `y` numbers in the client's own units) and removes the diagram's orphans; it changes nothing else. A node ID the diagram does not have is refused (`diagram/unknown-node`, exit 2). It takes `base` ([14-protocol.md](14-protocol.md) FS-PROTO-08). The engine never reads positions for any computation, and no diagram changes with them.

> **Note 2026-12-18 (M9, part 3):** "canonically" is read as the layout record's YAML as the engine writes every record: `sherpa`, `record`, then `diagrams`, each diagram's nodes in key order whatever order `diagram.layout` was given them, each position `x` then `y`, numbers as given (an integer stays an integer). `fs_uml_30_layout_is_written_canonically` runs over the server.

- **Source:** plan §9 Q13 ("project file through an act, so a team shares them and the IDE still writes no project file"); [01-records.md](01-records.md) (the map: `views/layout.yaml`); principle FS-PRIN-03; Q-UML-3.
- **Acceptance:**
  - `fs_uml_30_layout_is_written_canonically`: *Given* Lend, *when* `diagram.layout` sets two node positions of `lend.loans#navigation`, *then* `layout.yaml` holds exactly them in canonical form and the diagram's hash is unchanged.
  - `fs_uml_30_unknown_node_is_refused`: *Given* the same diagram, *when* a position is given for a node ID it does not have, *then* it exits 2 with `diagram/unknown-node` and the file is unchanged.

## Deliberate differences

- **Typed diagrams replace `ir.graph`.** The old engine returned Mermaid text that the IDE parsed back into nodes and edges, and the IDE parsed YAML for its outline and storyboard (F-17, F-18, F-23). Now diagrams, the outline and the storyboard are typed reads; the text forms are exports only. Reason: plan §7.1.
- **Eleven UML diagrams** (D1–D11) replace seven ad hoc projections; labels are neutral and platform words appear only in the deployment diagram. Reason: plan §7.2, FS-PRIN-17.
- **IDs come from element IDs, not positions** (FS-UML-03). The M3 diagrams used JSON Pointer positions, and member IDs repeated the node's pointer; both change, and the goldens are reviewed again. Reason: plan §7.4 and §4.2 (IDs stable under unrelated edits); Q-UML-1.
- **Hashes are purpose-tagged** (FS-UML-05); the M3 diagrams hashed untagged canonical JSON. Reason: [01-records.md](01-records.md) FS-REC-13; Q-UML-2.
- **The storyboard spans features** (FS-UML-27), new. Reason: the owner, 2026-12-16 (cross-feature behaviour).
- **The Markdown view record is written with its file** (FS-UML-28), instead of by a separate `ir view` command. Reason: a command a person must remember leaves stale views in review; Q-UML-7.
- **Positions a person moves are a project record** (`views/layout.yaml`) written by the engine, instead of the IDE's own data (F-24). Reason: plan Q13.

## Open questions

All are **Decided 2026-12-18 (0210): the recommendation.** The owner reviews them before M11.

- **Q-UML-1 Node IDs from positions or from element IDs.** The M3 diagrams build node IDs from JSON Pointers with list positions (`lend.domain#/types/0/entity`), so inserting a type renames every later node; member IDs also repeat the node's pointer. **Recommendation:** ID paths from element IDs (FS-UML-03); source references keep the JSON Pointer for spans. The goldens of Lend are regenerated and reviewed. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-2 Untagged diagram hashes.** **Recommendation:** purpose-tagged `diagram/1`, `diagram-node/1`, `diagram-edge/1` (FS-UML-05), so FS-REC-13 has no exception. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-3 Positions: an act or a write.** [01-records.md](01-records.md)'s map says "written through an act (plan Q13)". A position is not a decision about the specification: binding it to a packet or signing it adds friction and no safety. **Recommendation:** a plain write, `diagram.layout`, with `base` (FS-UML-30); 01's wording is read as "through a method a person calls", and gets a dated note. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-4 Owners of project-wide diagrams.** The package diagram spans every file; the trace diagram spans a brief. **Recommendation:** the package diagram stays with the composition (as built in M3; a project without a composition has none yet), and the trace diagram belongs to the brief as `brief:<name>#trace`, since no IR links a composition to its brief (M7 report). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-5 Sequences of walks.** Lend's features have dozens of walks. **Recommendation:** list sequences of written scenarios only; serve a walk's sequence by its ID on request (FS-UML-02). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-6 Frames a feature never reaches alone.** **Recommendation:** fill them from the composition's journeys, marked as such (FS-UML-27); the feature's own storyboard is unchanged. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-7 When the Markdown view record is written.** **Recommendation:** in the same write as its IR file, drafts included, so every commit's review shows a readable diff beside the YAML (FS-UML-28). **Decided 2026-12-18 (0210): the recommendation.**
- **Q-UML-8 Actors of the use-case diagram.** Plan Q8 chose "the person and port owners only". **Recommendation:** apply it per feature: the person on use cases a screen runs, and one secondary actor per third-party or platform owner of a port the use case reaches (FS-UML-16); actors in the brief stay a later interview topic. **Decided 2026-12-18 (0210): the recommendation.**
