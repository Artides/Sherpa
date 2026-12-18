# 05 The interview and the brief (`BRIEF`)

## Purpose

The brief is what a person asked for, in their words, as numbered entries a program can trace to the turns they came from. This file says how the engine gets it: a two-phase interview (functional, then architecture) with no cap of any kind, in which sherpa proposes moving on and the person marks each phase ready; proposals for a person who would rather not decide the architecture alone; amendments; new-feature interviews on an existing app; and the records all of it leaves (the brief, its chain of links, the decision log and the conventions). How the IR writer asks more questions and how they reach the brief is [06-ir-writing.md](06-ir-writing.md); what G1 concludes about a brief is [07-gates.md](07-gates.md); the acts, `status` and `next` are [08-flows.md](08-flows.md).

## Concepts

- **Person, engine, model, act, project:** as in [README.md](README.md) §Words. **Committed record, canonical form, record ID, value hash:** [01-records.md](01-records.md). **Role, label, call, data element, meter, notional:** [11-models.md](11-models.md). **Flow, step, packet, question, green light:** [00-principles.md](00-principles.md).
- **Brief:** the committed record `.sherpa/briefs/<brief>.brief.yaml` of one app: its entries by section (FS-BRIEF-03). The **brief ID** is lowercase (`lend`). The **brief hash** is the value hash of its data (purpose `brief/1`).
- **Entry:** one item of a section of the brief, with an **entry ID** local to the brief: `R-n` (result), `G-n` (guardrail), `X-n` (out of scope), `N-n` (non-functional), `A-n` (architecture), `Q-n` (open question). Terms are entries keyed by their term. Entry IDs are not record IDs ([01-records.md](01-records.md) FS-REC-10).
- **Statement:** an entry of `R`, `G`, `X`, `N` or `A`.
- **Chain:** the ordered links of a brief. A **link** is one append-only transcript, `.sherpa/briefs/<brief>.<n>.<kind>.yaml`, of a **link kind**: `functional`, `architecture`, `clarify` or `amendment`. Its **link ID** is `<brief>.<n>` (`lend.2`); `n` counts from 1 across the chain.
- **Turn:** one numbered utterance of a link. Turn numbers run through the whole chain, so a number names one turn of one link. A **turn of the person** is a turn whose `by` is `developer`; every other turn is the engine's or a model's.
- **Phase:** the functional or the architecture part of an interview, each held in its own link. A phase is **open** while its link has no ready turn.
- **Topic:** a label from the closed list of a phase (FS-BRIEF-13). The **topic map** says, per topic of the open phase, `settled`, `open` or `untouched` (FS-BRIEF-19).
- **Interviewer:** the model role `interviewer` ([11-models.md](11-models.md) FS-MODEL-01) when it asks or reads back. The **brief writer** and the **delta brief writer** are calls of the same role that write entries.
- **Merge:** the program that brings a writer's entries into the brief (FS-BRIEF-28).
- **Phase packet:** the packet a review stages for a phase: the brief as written, G1's result, the topic map and what changed since the last packet (FS-BRIEF-24). **Proposals packet:** the packet of the architect's proposals (FS-BRIEF-32).
- **Ready:** the act that closes a phase on a phase packet (FS-BRIEF-25). **Brief confirmation:** the record that a person readied the brief at a hash; architectural ready is it (FS-BRIEF-26).
- **Proposal:** one architecture topic as the `architect` role proposes it: options of fixed **option kinds**, in canonical order, one marked proposed (FS-BRIEF-33). A **high-risk** proposal must be named in the accept act (FS-BRIEF-35).
- **Shallow-question rule:** the program that decides when sherpa proposes moving on; its result is a **banner** beside the next question, never an end (FS-BRIEF-20).
- **Creation flow / new-feature flow:** a flow that interviews for a new app, or for a new feature of an app that already has a brief (decision 0172). Both run both phases.
- **Decision log, convention:** FS-BRIEF-44, FS-BRIEF-45.

Examples use Lend ([16-reference-app.md](16-reference-app.md)): brief `lend`; in E01 its links are `lend.1` (functional), `lend.2` (architecture, by proposals) and `lend.3` (clarify, [06-ir-writing.md](06-ir-writing.md)).

## Rules

### Records

#### FS-BRIEF-01 One brief per app, and a chain of typed links

An app has exactly one brief. Its links are `.sherpa/briefs/<brief>.<n>.<kind>.yaml`, `n` from 1 with no gap, in the order they were opened. A link's header holds `sherpa: "1.0"`, `record: link`, `id` (the link ID), `brief`, `kind`, `flow` (the ID of the flow that opened it) and `from` (its first turn number: 1 for link 1, otherwise one more than the last turn of the link before it). A creation flow opens link 1 with kind `functional`; a functional ready opens the next link, `architecture`, unless its `then` is `unchanged` (FS-BRIEF-39). A clarify link is opened by the writer's questions ([06-ir-writing.md](06-ir-writing.md)), an amendment link by FS-BRIEF-38. A link that is not the last of the chain is closed: nothing is appended to it again.

- **Source:** decision 0172 (one brief per app, transcripts a chain, numbering through it); CR-1 §3 (CR-1.1: links of four kinds); [01-records.md](01-records.md) (the map's path); new (`flow` and `from` in the header).
- **Acceptance:**
  - `fs_brief_01_lend_e01_chain`: *Given* E01 after its pre-flight clarification, *when* `.sherpa/briefs/` is listed, *then* it holds `lend.brief.yaml`, `lend.1.functional.yaml`, `lend.2.architecture.yaml` and `lend.3.clarify.yaml`, and each link's `from` is one more than the last turn of the link before it.
  - `fs_brief_01_closed_link_takes_no_turn`: *Given* E01 after functional ready, *when* an answer is given, *then* it is appended to `lend.2` and `lend.1`'s bytes are unchanged.

#### FS-BRIEF-02 A link is an append-only list of turns

A turn holds `n`, `by` (`developer`, `interviewer`, `irWriter`, `g1`, `harmonise`, `reviser`, `judge`, or `engine` for a turn a program writes), `kind`, `text` and, by kind, its fields. Turn kinds: `request`, `question`, `readback`, `answer`, `review`, `ready`, `propose`, `accept`, `change`, `amendment`. A turn of the person also holds `author` (the act's author as [00-principles.md](00-principles.md) FS-PRIN-11 records it) and `at`. A question holds `topic` (FS-BRIEF-12) or `about` (brief or IR IDs, for questions during the IR), may hold `options` (at most four texts) and `proposed` (one of them, word for word), and, from the interviewer, `settled` and `flag` (FS-BRIEF-12). An answer that picked an option holds `chose` (the option's text). A `ready` turn holds `phase`, `packet` and `then` when given; `review` holds `phase`; `accept` holds `packet` and the IDs it accepts. Turns are only ever appended: the first `k` turns of a link never change once written.

- **Source:** decision 0081 (options, proposed option, read-backs, `chose`); CR-1 §3 (CR-1.3, CR-1.5, CR-1.6: turn kinds `review`, `ready`, `accept`, `change`, `amendment`), §6 (questions `by: irWriter`, `by: harmonise`); old schema `docs/rewrite/inputs/schemas/interview.schema.json` (append-only, `n`, `by`, `text`).
- **Acceptance:**
  - `fs_brief_02_turn_fields_by_kind`: *Given* the links of E01, *when* each turn is validated, *then* each holds exactly the fields of its kind, and every turn of the person has `author` and `at`.
  - `fs_brief_02_changed_earlier_turn_is_found`: *Given* E01's `lend.1` with the text of turn 3 changed on disk, *when* the brief is loaded, *then* it reports `brief/link-changed` at `lend.1` (FS-BRIEF-08).

#### FS-BRIEF-03 The brief's sections

The brief holds, in this order: `sherpa: "1.0"`, `record: brief`, `id`, `title`, `chain` (one item per link the brief was written from: `{link, kind, last, hash}`, where `last` is the last turn read and `hash` the value hash of the link's turns 1…`last`; whether a link is ready is read from its `ready` turn, never stored in the brief, so that readying does not change the hash it confirms), `domain` (`summary` and `terms: [{term, definition, turns}]`), `results` (`R-n`), `guardrails` (`G-n`, each with a `criterion`), `outOfScope` (`X-n`), `nonFunctional` (`N-n`, each with a `criterion`), `architecture` (`A-n`, FS-BRIEF-06), `openQuestions` (`Q-n`, FS-BRIEF-07) and `withdrawn` (FS-BRIEF-05). A statement holds `id`, `statement`, `turns`, `added` (the link that added it) and `link` (the link whose merge last set it). A `criterion` is `{metric, operator: < | <= | == | >= | >, value, unit}`. `results` and `domain.terms` are non-empty; other sections may be empty. The schema of the brief is generated from its type, as the IR's is ([02-ir.md](02-ir.md) FS-IR-08).

- **Source:** old schema `docs/rewrite/inputs/schemas/brief.schema.json` (sections, criteria, turns); decision 0172 (`interview` per entry, here `added` and `link`); CR-1 §3 (CR-1.4: the `architecture` section); [16-reference-app.md](16-reference-app.md) FS-APP-35…40 (Lend's sections).
- **Acceptance:**
  - `fs_brief_03_lend_brief_has_every_section`: *Given* the brief of E01 at architectural ready, *when* it is read, *then* its sections come in the order above, `results` holds R-1…R-14, `guardrails` G-1…G-5 each with a criterion, and `architecture` A-1…A-9.
  - `fs_brief_03_guardrail_without_criterion_is_invalid`: *Given* a brief whose G-5 has no criterion, *when* it is loaded, *then* it reports `schema/required` at G-5 naming `criterion`.

#### FS-BRIEF-04 Every entry rests on turns of the person

Every entry (term, statement, open question) cites in `turns` at least one turn of the person in the chain (a `request`, `answer`, `accept`, `change` or `amendment` turn); it may also cite questions and read-backs. A cited number that is no turn of the chain is `brief/turn`; an entry that cites no turn of the person is `brief/untraced-turns`. An entry's keys (a number, a term, an option) must come from the words of the turns it cites; that this holds is G1's trace check ([07-gates.md](07-gates.md)).

- **Source:** old docs `docs/sherpa.md` §2.3 ("every statement cites the developer's turns"); observed behaviour (ts-oracle-2 `src/core/spec/brief.ts`: `brief/turn` for a number no turn of the chain has); CR-1 §3 (CR-1.5: the accept turn is the person's, so the trace finds the words); [16-reference-app.md](16-reference-app.md) FS-APP-39 (nothing invented).
- **Acceptance:**
  - `fs_brief_04_entry_citing_only_a_question_is_refused`: *Given* a brief whose R-7 cites only turn 14, a question of the interviewer, *when* it is loaded, *then* it reports `brief/untraced-turns` at R-7.
  - `fs_brief_04_accept_turn_traces_architecture`: *Given* E01's A-1, *when* its turns are read, *then* they include the accept turn of `lend.2`.

#### FS-BRIEF-05 Entry IDs continue and are never reused

A new entry takes the next number of its section, counting every ID the section ever had, withdrawn ones included. An entry may be withdrawn only by the merge of a link of the flow that added it (FS-BRIEF-29); it then leaves its section and is kept in `withdrawn: [{id, statement, turns, link}]`, where `turns` cite the turn that withdrew it. A section with two entries of one ID, or an entry whose ID is in `withdrawn`, is `brief/ids`.

- **Source:** decision 0172 (new entries continue the numbering); `docs/followup/proposals/brief-iteration.md` §3 (BR-2 withdrawals, kept by CR-1 §3 CR-1.6).
- **Acceptance:**
  - `fs_brief_05_withdrawn_id_is_not_reused`: *Given* the G0 material `lend-brief-amend-withdraw` (X-3 withdrawn in the flow that added it), *when* a later amendment adds an out-of-scope statement, *then* it is X-6, and X-3 is in `withdrawn` citing the amendment turn.

#### FS-BRIEF-06 The architecture section

An `A-n` entry holds `topic` (an architecture topic, FS-BRIEF-13), `statement`, `consequence` (non-empty: what the choice means for the person who uses the app), `turns`, `added`, `link`, and by topic: `owner` (`us`, `third-party` or `platform`) on every `port` entry and on no other; `forms` (a map from each target of the project to `app` or `library`) on a `delivery` entry; `proposal` (the proposal ID and its option kind) when it was accepted from a proposal (FS-BRIEF-37). A brief has at most one `delivery` entry. A brief whose chain holds an architecture link that is ready has an `architecture` section in which every topic of the architecture list but `team-rule` has an entry or an open question with that `topic` (FS-BRIEF-07). A team rule the interview settles is an `A-n` of topic `team-rule`; making it a project rule (`TR-n`) is not done by any step of a flow.

- **Source:** CR-1 §3 (CR-1.4: `{id: A-n, topic, statement, consequence, turns, interview, owner?}`, `delivery` folded in, team rules as A-n entries), §2 step 6 (topics nobody settled are open questions); old schema `delivery: [{target, form}]` (M17); [02-ir.md](02-ir.md) FS-IR-30 (the port owner's parties).
- **Acceptance:**
  - `fs_brief_06_port_entry_needs_owner`: *Given* a brief whose A-6 (topic `port`) has no `owner`, *when* it is loaded, *then* it reports `brief/owner` at A-6.
  - `fs_brief_06_unsettled_topic_needs_open_question`: *Given* E02 at architectural ready with `offline` settled by neither an entry nor an open question, *when* the brief is loaded, *then* it reports `brief/topic-missing` naming `offline`.
  - `fs_brief_06_delivery_names_every_target`: *Given* a project with targets `ios` and `android` and A-8 with `forms: {ios: app}`, *when* the brief is loaded, *then* it reports `brief/delivery` naming `android`.

#### FS-BRIEF-07 Open questions, and who closes them

A `Q-n` holds `question`, `owner` (in words: who is expected to answer; any person may, FS-PRIN-10), `closesAt` (`G1`…`G5`: the gate that does not pass while it is open), `proposed` (the answer sherpa would propose; it counts only when a person gives it, FS-PRIN-07), `highRisk` (true: it is closed only by an answer in the person's own words, never by giving the proposed one), `about` (statements it concerns), optionally `topic`, and `turns`. An "I don't know" of the person becomes an open question, never a statement. A question is closed in one of two ways: before the brief is confirmed, by an answer in the open link, which the next merge turns into entries and withdraws the question from `openQuestions`; afterwards, by a person's answer recorded in the decision log with `closes: Q-n` (FS-BRIEF-44), which leaves the brief unchanged. A question is open while no decision closes it. A question still open at its gate is `question/overdue` at that gate ([07-gates.md](07-gates.md)).

- **Source:** old schema (owner, `closesAt`, default, `highRisk`, `about`); observed behaviour (ts-oracle-2 `src/core/spec/brief.ts`: closed by a decision whose `closes` names it; a high-risk question never closed with its default; overdue at its gate); `brief-iteration.md` Q2 kept by CR-1 §10 (closed at the phase packet); [16-reference-app.md](16-reference-app.md) Q-APP-5 (`G5` allowed), FS-APP-39.
- **Acceptance:**
  - `fs_brief_07_lend_q1_closes_at_g5`: *Given* the brief of E01, *when* Q-1 is read, *then* `closesAt` is `G5`, its `proposed` is "kept on the phone, not shown" and it cites the developer turn of `rules` deep item 4; *and when* G4 runs, *then* Q-1 is not overdue.
  - `fs_brief_07_high_risk_needs_own_words`: *Given* a high-risk Q-2 with a proposed answer, *when* a person closes it by giving the proposed answer by number, *then* it is refused with `question/high-risk-proposed`, exit 5, and nothing is written.
  - `fs_brief_07_answer_at_packet_withdraws_question`: *Given* a functional packet with Q-2 open and a developer answer to it, *when* the next review merges, *then* Q-2 is withdrawn citing the answer and the answer's content is an entry citing it.

#### FS-BRIEF-08 The brief's checks

Loading a brief runs these checks, each a diagnostic at its position: `schema/<keyword>`; `brief/id` (the ID is not the file's name); `brief/link-missing` (a chain item names no link file); `brief/link-changed` (the value hash of a link's turns 1…`last` is not the chain item's `hash`); `brief/turn` and `brief/untraced-turns` (FS-BRIEF-04); `brief/ids` (FS-BRIEF-05); `brief/about` (an `about` names no statement); `brief/topic` (a topic outside its list); `brief/owner`, `brief/delivery`, `brief/topic-missing` (FS-BRIEF-06). A link file is checked too: `schema/<keyword>`, `link/numbering` (turns not consecutive from `from`) and `link/kind` (a turn kind its `by` may not write). Every check is a program and a read. G1's deterministic layer reports them ([07-gates.md](07-gates.md)); a brief with any of them is not input to the IR writer.

- **Source:** observed behaviour (ts-oracle-2 `src/core/spec/brief.ts`: `brief/id`, `brief/interview`, `brief/interview-hash`, `brief/ids`, `brief/turn`, `brief/about`); decision 0172 (`brief/interview-hash` per link); new (topic, owner, link checks).
- **Acceptance:**
  - `fs_brief_08_checks_are_a_read`: *Given* E01's brief, *when* it is loaded twice, *then* no file changes and no model is called.
  - `fs_brief_08_missing_link_is_reported`: *Given* E01's brief with `lend.2.architecture.yaml` deleted, *when* it is loaded, *then* it reports `brief/link-missing` at the chain item of `lend.2`.

#### FS-BRIEF-09 Only the engine writes briefs and links

The brief and its links are committed records in canonical form ([01-records.md](01-records.md) FS-REC-05). A person's words enter them only as turns written by an act; the brief changes only through a merge (FS-BRIEF-28). No method or command takes the content of an entry to write it. A brief or link that is not canonical is `record/not-canonical` (FS-REC-07) and is not input to any step.

- **Source:** principle FS-PRIN-03; CR-1 §3 ("only the engine writes the brief and the IR"); `brief-iteration.md` §4 (editing the brief YAML rejected).
- **Acceptance:**
  - `fs_brief_09_no_method_writes_an_entry`: *Given* the protocol's method table, *when* every method's parameters are listed, *then* none takes an entry's content to write it into the brief.
  - `fs_brief_09_reindented_brief_is_refused`: *Given* E01's brief re-indented by hand, *when* `flow next` runs a step that reads it, *then* the step does not run and reports `record/not-canonical` at the brief.

### The interview

#### FS-BRIEF-10 A creation flow starts with the request

A creation flow's request is turn 1 of link 1: `by: developer`, `kind: request`, the text as the person gave it. An empty request is refused (exit 2). A new-feature flow's request is the first turn of its functional link.

- **Source:** old schema (`request`); [16-reference-app.md](16-reference-app.md) FS-APP-01.
- **Acceptance:**
  - `fs_brief_10_request_is_turn_one`: *Given* E01's start, *when* `lend.1` is read, *then* turn 1 is the request of FS-APP-01 byte for byte, by the developer, of kind `request`.

#### FS-BRIEF-11 One question per step, then a wait; nothing caps the interview

While a phase is open and no person's turn is awaited, one step makes one interviewer call and appends its question (or read-back) to the link; the flow then waits for a person (exit 3). No count of questions, turns, answers, minutes, money or tokens ends, pauses or shortens a phase, and the interviewer's answer cannot end one: only the person's ready does. A configuration key that would limit questions is refused as unknown.

- **Source:** CR-1 §1 ("no cap of any kind"), §3 (CR-1.2: `limits.interviewQuestions` deleted; the engine never ends a phase on the model's word); principle FS-PRIN-12; [11-models.md](11-models.md) FS-MODEL-41.
- **Acceptance:**
  - `fs_brief_11_two_hundred_questions_keep_going`: *Given* `lend-interview-long`'s script with each topic padded to 30 deep items, *when* the interview runs to turn 200, *then* every step asked one question and waited, and the phase is still open.
  - `fs_brief_11_question_limit_key_is_unknown`: *Given* `limits.interviewQuestions: 20` in the configuration, *when* it is loaded, *then* the key is refused as unknown.

#### FS-BRIEF-12 What the interviewer returns

An interviewer call returns one structured answer: `kind` (`question` or `readback`), the `question` text, `options` (zero to four), `proposed` (empty or one of the options word for word; any other value is dropped), `topic` (of the open phase), `settled` (what the person's last answer added, per topic: `new`, `refined`, `restated`, `none`, `empty` when the person said the topic has nothing, or `unknown` when the person did not know) and `flag` (`{propose, why}`: the model thinks the phase is covered). The engine writes the question into the link with its options numbered, the proposed one marked, and a line saying the person may answer in words, by number or by naming the proposed one. The labels `topic`, `settled` and `flag` are inputs of the shallow-question rule only; nothing else reads them.

- **Source:** decision 0081 (options and the proposed option, word for word, else dropped; the numbered text); CR-1 §3 (CR-1.4: `topic` and `settled`), §5 (`propose: {propose, why}`); observed behaviour (ts-oracle-2 `src/core/spec/interview.ts`: a proposed option not among the options was dropped); new (`empty`, `unknown`).
- **Acceptance:**
  - `fs_brief_12_proposed_outside_options_is_dropped`: *Given* a recorded question with options "two weeks" and "one week" and `proposed: "ten days"`, *when* it is written, *then* the turn has both options and no `proposed`.
  - `fs_brief_12_labels_reach_only_the_rule`: *Given* the same question with `flag: {propose: true}`, *when* the brief writer's next call is assembled, *then* its prompt holds no `flag`, `settled` or topic label.

#### FS-BRIEF-13 Closed topic lists; off-list and platform questions never reach a person

The functional topics are `terms`, `steps`, `failures`, `rules`, `limits`, `out-of-scope`, `non-functional`. The architecture topics are `data`, `port`, `auth`, `personal-data`, `offline`, `sync`, `modules`, `delivery`, `dependency`, `team-rule`. Before a question is written, a program refuses it when its `topic` is not of the open phase (`interview/off-topic`), or when its text or an option holds a word of any pack's `platform.words` or a match of its `platform.names` ([10-packs.md](10-packs.md) FS-PACK-05) (`interview/platform-word`). A refused answer is not written; the call is made again with the reason, as a model-only loop bounded by `limits.questionRetries` (default 2) that ends in a question to a person ([11-models.md](11-models.md) FS-MODEL-32). How the app is built in code (UI framework, code layout) is the packs'; no topic covers it.

- **Source:** CR-1 §1 ("UI framework and code structure are never asked about … a program refuses any question outside it"), §3 (CR-1.4: topic lists), §5 (functional topics); [16-reference-app.md](16-reference-app.md) FS-APP-19.
- **Acceptance:**
  - `fs_brief_13_off_list_topic_is_sent_back`: *Given* an architecture stand-in that returns a question labelled `layout`, then a valid question, *when* the step runs, *then* the first is refused with `interview/off-topic`, the second is written, and the scripted developer received only the second.
  - `fs_brief_13_framework_word_is_refused`: *Given* a question about `data` whose second option names a word of the Android pack's `platform.words`, *when* the step runs, *then* it is refused with `interview/platform-word` and asked again.

#### FS-BRIEF-14 An answer is a turn of the person

`flow.answer` ([08-flows.md](08-flows.md)) appends one turn `by: developer`, `kind: answer`, with the person's text as given. When the question has options and the text is exactly an option's number, or names the proposed option ("proposed"), the turn also holds `chose` with that option's text. Any other text is an answer in words and holds no `chose`. An answer is accepted only while the link's last turn is a question or a read-back; otherwise it is refused (exit 5). An empty answer is refused (exit 2).

- **Source:** decision 0081 (answer by number or by the proposed option, `chose`); observed behaviour (ts-oracle-2 `src/core/flow/flow.ts`: an answer refused unless a question is open; `interview.ts`: number or "default" picked an option); principle FS-PRIN-07.
- **Acceptance:**
  - `fs_brief_14_number_picks_the_option`: *Given* E02's question on `dependency` with options "No third-party library" and "A storage library", *when* the developer answers "1", *then* the turn's `chose` is "No third-party library".
  - `fs_brief_14_answer_without_question_is_refused`: *Given* a link whose last turn is the developer's, *when* an answer is given, *then* it is refused with exit 5 and the link is unchanged.

#### FS-BRIEF-15 Person text is checked for leaks before it is written

Every text a person gives that the engine writes into a link (request, answer, amendment, change) is first searched with the leak kinds of [11-models.md](11-models.md) FS-MODEL-34, with the project's allowlist (FS-MODEL-35). A text with a leak is refused (`answer/leak`, exit 5) with `leaks: [{kind, location}]`, its location a line and column in the given text; nothing is written, and the value found is in no message, log or event. A leak that reaches a link another way (a hand edit) is still stopped when a call would quote it (FS-MODEL-34), located at the link's path.

- **Source:** S6-09 and [11-models.md](11-models.md) FS-MODEL-34, FS-MODEL-35; principle FS-PRIN-16 (secrets never in the repository); new (checked at the act, before the committed record is written).
- **Acceptance:**
  - `fs_brief_15_card_number_answer_is_refused`: *Given* a question in `lend.1`, *when* the developer answers with a text holding a card number that passes the Luhn check at column 12, *then* the act exits 5 with one leak `{kind: card-number, location: {line: 1, column: 12}}`, and `lend.1` is unchanged.
  - `fs_brief_15_allowed_address_is_written`: *Given* `redaction.allow: [support@lend.example]`, *when* an answer names that address, *then* it is written.

#### FS-BRIEF-16 Read-backs

With `interview.readBack: N` in the configuration (N ≥ 2; absent, no read-back), after N answers to questions since the last read-back the step asks for a read-back instead of a question: points, each citing turns of the person. A point that cites no turn, or a turn that is not the person's, refuses the answer, and the call is made again with the reason, bounded by `limits.readBackRetries` (default 1); after the last retry the points that still cite none are left out. A read-back is answered like a question; it is not a question for the shallow-question rule or the meter's question count.

- **Source:** decision 0081 (read-back every N answers, points citing the developer's turns, one retry, the rest left out); observed behaviour (ts-oracle-2 `src/core/spec/interview.ts` `readBack`); [11-models.md](11-models.md) FS-MODEL-32 (`readBackRetries`).
- **Acceptance:**
  - `fs_brief_16_read_back_after_four_answers`: *Given* `interview.readBack: 4` on E01's functional script, *when* four questions are answered, *then* the next interviewer turn is a read-back whose points each cite answers among those four.
  - `fs_brief_16_point_citing_a_question_is_left_out`: *Given* a recorded read-back whose second point cites only an interviewer turn, twice, *when* the step runs, *then* the written read-back has the other points only.

#### FS-BRIEF-17 What an interviewer reads

The functional interviewer reads, as data elements ([11-models.md](11-models.md) FS-MODEL-18), its whole open link and the project's team rules; in a new-feature flow also the brief as it is. The architecture interviewer reads the brief (functional sections included, never the functional link), its whole open link, the team rules, the vocabulary of FS-BRIEF-33 limited to what the installed packs offer, and in a new-feature flow the app's `A-n` entries. Neither reads IR files, code, findings, the meter or the topic map. Interview calls are not agent loops and are not trimmed: each reads its whole link ([11-models.md](11-models.md) FS-MODEL-31); the meter shows the input tokens of the last call so that growth is visible.

- **Source:** CR-1 §3 (CR-1.1: the architecture interviewer reads the functional brief, not the transcript; CR-1.4: its quoted inputs), §5 (context; compaction deferred, measured by the long G0 case), §11.1 (no prompt-cache control on the subscription); [11-models.md](11-models.md) FS-MODEL-17, FS-MODEL-31; Q-BRIEF-5 (no trimming of interviews).
- **Acceptance:**
  - `fs_brief_17_architecture_reads_brief_not_link`: *Given* E02's first architecture question, *when* its call is captured, *then* it holds the brief and `lend.2` as data and no data element whose source is `lend.1`.
  - `fs_brief_17_whole_link_every_call`: *Given* a functional link of 60 turns, *when* the next question's call is captured, *then* it holds all 60 turns.

#### FS-BRIEF-18 Interview labels

Interview calls are labelled ([11-models.md](11-models.md) FS-MODEL-22): `interview.turn:<link>:<n>` for the question that will be turn `n`; `interview.readback:<link>:<n>:<attempt>`; `brief.write:<link>:<n>:<attempt>` for the brief writer at the review turn `n`; `brief.merge:<link>:<n>:<attempt>` for the delta brief writer; `architecture.propose:<brief>:<hash8>` (hash of the architect's input, FS-BRIEF-32). A retry after a refusal (FS-BRIEF-13) takes the next attempt number. The same chain in two equal copies makes the same calls with the same labels.

- **Source:** CR-1 §2 (labels per step), §3 (labels fixed from the transcript ID, the turn number and the brief's hash); decision 0172 (`interview.delta.*`, renamed); [11-models.md](11-models.md) FS-MODEL-22.
- **Acceptance:**
  - `fs_brief_18_e01_interview_labels`: *Given* E01's run log under its recording, *when* the labels of the interview and brief calls are listed, *then* each matches one of the forms above and none holds a time.

### Moving on

#### FS-BRIEF-19 The topic map

For the open phase, a program computes per topic of its list: `settled` when some answer was labelled `new`, `refined` or `empty` for it; otherwise `open` when one was labelled `unknown` (an "I don't know" was recorded); otherwise `untouched`. The labels are those the interviewer returned with the questions that followed each answer. The map is shown in `status`, progress events and phase packets, and never enters a prompt.

- **Source:** CR-1 §5 (coverage: settled or open; the topic map: settled, open, untouched; never in a prompt).
- **Acceptance:**
  - `fs_brief_19_unknown_offline_is_open`: *Given* E02's architecture link after the question on `offline` was answered "I don't know.", *when* the topic map is read, *then* `offline` is `open`, `data` is `settled` and `team-rule` is `untouched` until asked.

#### FS-BRIEF-20 The shallow-question rule proposes moving on

A program proposes moving on, as a banner `propose: {phase, why}` beside the question just asked, when **coverage** holds and at least one of these holds:

- **coverage:** every required topic of the phase is `settled` or `open` (required: every functional topic; every architecture topic but `team-rule`);
- **low novelty:** among the last `w` answers (`interview.window`, default 3), at most one was labelled `new` or `refined` for any topic;
- **redundancy:** the last two questions are on topics already `settled`;
- **the model's flag:** the last question carried `flag.propose: true`.

`why` names which of the three held. The flag never fires a banner without coverage. `w` only changes when the banner appears; it limits nothing.

- **Source:** CR-1 §5 (the rule, `w = 3`, the flag only with coverage, `w` a config value not a limit).
- **Acceptance:**
  - `fs_brief_20_no_banner_before_coverage`: *Given* a functional interview where `non-functional` is untouched and the stand-in flags every question, *when* each question is written, *then* none has a banner.
  - `fs_brief_20_banner_on_low_novelty`: *Given* coverage holds and the last three answers were labelled `restated`, `none`, `restated`, *when* the next question is written, *then* it has a banner whose `why` names low novelty.

#### FS-BRIEF-21 The banner never ends a phase, and does not nag

A banner is a proposal: the phase stays open, and the person either answers the question (declining) or runs `flow.review`. After a person declines by answering, no banner is shown again until an answer is labelled `new` or `refined` and a whole new low-novelty window of `w` answers has passed since it. Declining is recorded only as the answer itself.

- **Source:** CR-1 §5 (cool-down; the interview must not nag); [16-reference-app.md](16-reference-app.md) FS-APP-22.
- **Acceptance:**
  - `fs_brief_21_declined_banner_cools_down`: *Given* E01 with a banner declined while a deep item of `non-functional` is unreleased, *when* the next two questions are answered `restated`, *then* neither carries a banner; *and when* an answer is `new` followed by three low-novelty answers, *then* the next question carries one.

#### FS-BRIEF-22 The meter

Per phase of the flow (functional, architecture, each clarify and amendment link), a program computes: `questions`, `answers`, `readBacks`, `turns` (from the link); `minutes` (whole minutes from the link's first turn to its last); `inputTokensLast`, `inputTokens`, `outputTokens`, `costUsd` and `notional` (from the run log, [11-models.md](11-models.md) FS-MODEL-38, FS-MODEL-40). The meter is shown in `status`, progress events and every phase packet, outside the packet's hash (FS-BRIEF-24). No step reads it, and it never enters a prompt (FS-MODEL-17).

- **Source:** CR-1 §3 (CR-1.2: the meter's fields; never in a prompt), §5; principle FS-PRIN-12.
- **Acceptance:**
  - `fs_brief_22_meter_counts_e01_functional`: *Given* E01 at its functional packet under its recording with known prices, *when* `flow.status` is read, *then* the functional meter's questions and answers equal the link's counts and its cost equals the sum of its uncached interview calls, marked notional when a call went through the subscription.
  - `fs_brief_22_meter_never_in_a_prompt`: *Given* the same flow, *when* the architect's call is assembled, *then* no figure or field name of the meter is in it.

### Review and ready

#### FS-BRIEF-23 A review writes the brief, runs G1 and stages the phase packet

`flow.review {phase}` appends a turn `kind: review` to the open link. The next step then: (1) writes the brief from the link (the brief writer for the first review of a creation flow's functional link, which writes every functional section from the whole link; the delta brief writer and the merge for every other review, FS-BRIEF-28); (2) runs G1 on the brief as it is ([07-gates.md](07-gates.md)); (3) stages the phase packet. A review with no turn of the person since the last review is refused (exit 5). When the architect's proposals were accepted and nothing is left to interview, the review runs with no review act (FS-BRIEF-36).

- **Source:** CR-1 §2 step 3, §3 (CR-1.3: the brief writer split from the interview, G1 on the brief as it is, a packet); decision 0172 (the delta writer and the merge); new (later reviews of a link merge instead of rewriting: Q-BRIEF-1).
- **Acceptance:**
  - `fs_brief_23_review_stages_a_packet`: *Given* E01 when the scripted developer takes the banner, *when* `flow.review functional` and `flow next` run, *then* the brief holds the functional sections, G1 ran on it, the flow waits on a functional phase packet (exit 3).
  - `fs_brief_23_second_review_keeps_unchanged_entries`: *Given* a functional packet, one more answer that refines R-6, and a second review, *when* the merge runs, *then* only R-6 changed, citing the new answer, and every other entry is byte for byte as before.

#### FS-BRIEF-24 The phase packet

A phase packet ([07-gates.md](07-gates.md)) holds, in its hashed object: the phase, the brief's data and hash, G1's result with its questions, the open questions of the brief, and, from the second packet of the flow on, the brief diff since the last packet the person was shown (FS-BRIEF-41). Shown with it, outside the hash: the topic map and the meter. Its text passes the language rule of [07-gates.md](07-gates.md). Any turn appended to the link after staging makes it stale.

- **Source:** CR-1 §3 (CR-1.3: the packet holds the brief, G1's result, the topic map, the meter and BR-1's diff); `brief-iteration.md` BR-1 (the diff in every packet); new (the meter and the topic map outside the hash, so time does not make a packet stale).
- **Acceptance:**
  - `fs_brief_24_minutes_do_not_stale_a_packet`: *Given* a staged functional packet with hash H, *when* the clock moves ten minutes and the packet is recomputed, *then* its hash is H and its meter shows ten more minutes.
  - `fs_brief_24_second_packet_shows_the_diff`: *Given* E02's packet after the amendment of R-6, *when* its object is read, *then* its diff lists R-6 changed citing the amendment turn and every other entry unchanged.

#### FS-BRIEF-25 Ready closes a phase on what the person saw

`flow.ready {phase, packet, then?}` is accepted only on the phase's staged packet: a hash no packet of the flow had is `packet/unseen`, a stale one `packet/stale` (exit 5, FS-PRIN-09). A functional ready must carry `then`: `interview` or `propose` in a creation flow, and also `unchanged` in a new-feature flow; a missing or disallowed `then` is a usage error (exit 2). Ready appends a turn `kind: ready` with phase, packet and `then` (the link is ready from then on; the brief is not written), and then: `interview` opens the architecture link and its first step asks; `propose` opens it and its first step is the architect's (FS-BRIEF-32); `unchanged` opens none (FS-BRIEF-39). Ready is a recorded answer, not an approval: no record is written to `.sherpa/approvals/`.

- **Source:** CR-1 §2 step 4, §3 (CR-1.3: `then` required, exit 2; stale exit 5), §4; decision 0183 (confirmations are answers); principle FS-PRIN-08; [16-reference-app.md](16-reference-app.md) FS-APP-23.
- **Acceptance:**
  - `fs_brief_25_functional_ready_without_then`: *Given* E01 at its functional packet, *when* ready is given without `then`, *then* it exits 2, no turn is written and the phase stays open.
  - `fs_brief_25_stale_packet_is_refused`: *Given* the packet made stale by one more answer, *when* ready is given on the old hash, *then* it exits 5 with `packet/stale`.
  - `fs_brief_25_unchanged_in_creation_is_usage`: *Given* E01 at its functional packet, *when* ready is given with `then: unchanged`, *then* it exits 2.

#### FS-BRIEF-26 Architectural ready is the brief confirmation

`flow.ready {phase: architecture, packet}` records the brief confirmation: the flow's record ([08-flows.md](08-flows.md)) gets the confirmed brief hash, the packet and the ready turn. No other act confirms a brief. A functional ready with `then: unchanged` is also the confirmation, since no architecture phase follows. Readying an amendment link (FS-BRIEF-38) is done with `phase: architecture` and confirms the new hash. The IR writer reads only a brief confirmed at its current hash, or reached from it along carried links ([06-ir-writing.md](06-ir-writing.md)).

- **Source:** CR-1 §1 ("architectural ready is the brief confirmation of 0183"), §3 (CR-1.3), §12.1 OQ-2 (amends 0183); new (the confirmation of `unchanged` and of amendment links).
- **Acceptance:**
  - `fs_brief_26_ready_architecture_confirms`: *Given* E01 at its architecture packet with hash P for brief hash B, *when* ready is given on P, *then* the flow record holds the confirmation of B bound to P, and the next step is the pre-flight clarification.
  - `fs_brief_26_one_approval_record`: *Given* E01 run to `done`, *when* `.sherpa/approvals/` is listed, *then* it holds exactly one record, the green light.

#### FS-BRIEF-27 Ready needs a passing G1 and no unanswered question

Ready is refused (`ready/not-passing`, exit 5, naming them) while the packet's G1 result has a blocking finding, or a question the packet shows has no answer. G1's questions are turns of the open link (`by: g1`), answered like any question; answering one makes the packet stale, and the next review merges the answer. A brief's open question (`Q-n`) does not block ready; it blocks the gate its `closesAt` names.

- **Source:** CR-1 §3 (CR-1.3: full G1 at every review, errors shown before the person invests further); decision 0184 (findings become questions); [16-reference-app.md](16-reference-app.md) FS-APP-23 (the developer answers the packet's questions first); Q-BRIEF-2.
- **Acceptance:**
  - `fs_brief_27_open_g1_question_blocks_ready`: *Given* a functional packet whose G1 result asks about R-1 against R-14, *when* ready is given on it, *then* it exits 5 with `ready/not-passing` naming the question.
  - `fs_brief_27_open_q_does_not_block_ready`: *Given* E01's architecture packet with Q-1 open and G1 passing, *when* ready is given, *then* it is accepted.

### Writing and merging the brief

#### FS-BRIEF-28 A model writes entries; a program merges them

The delta brief writer returns only what a link adds, changes or withdraws: `entries` (each a whole entry with its ID; a new entry with the ID `new`) and `withdraw: [{id, turns}]`. The merge, a program: replaces an entry with a returned one of the same ID in place; gives each new entry the next ID of its section (FS-BRIEF-05) and puts it at the end; moves withdrawn entries to `withdrawn`; sets `added` and `link`; updates `chain`; and leaves every other entry byte for byte. Every returned entry must cite at least one turn of the merged link and may also cite earlier turns. A merge that changes nothing is accepted for `clarify` and `amendment` links and for a review whose new turns only confirmed. The brief writer of a first functional review returns the functional sections whole and is checked by the same checks.

- **Source:** decision 0172 (`mergeBrief`: replace by ID, continue numbering at the end, others byte for byte); CR-1 §3 (CR-1.6: empty merges accepted for amendment and clarify links); `brief-iteration.md` §3 (withdrawals); new (an entry may keep citing earlier turns beside the new one).
- **Acceptance:**
  - `fs_brief_28_clarify_merge_changes_three_entries`: *Given* E01's clarify link with every question answered from FS-APP-32, the harmonise question included, *when* its last merge has run, *then* exactly R-3, R-15 and G-4 changed or appeared since the confirmed hash, each citing a turn of `lend.3`, and the brief diff shows every other entry unchanged.
  - `fs_brief_28_entry_citing_no_new_turn_is_refused`: *Given* a delta answer whose changed R-6 cites only turn 8 of `lend.1`, *when* the merge of `lend.3` runs, *then* it is refused naming R-6.

#### FS-BRIEF-29 Earlier entries change only when named; withdrawals only in their own flow

A merge may change or withdraw an entry added by an earlier phase of the same flow, or by an earlier flow, only if a turn of the merged link names it in `about` (an amendment's `about`, a clarify question's `about`, a harmonise question's entries). It may withdraw only entries added by a link of the same flow; an entry of an earlier flow is changed (for example moved out of scope), never withdrawn. A merge that breaks this is refused naming the entry.

- **Source:** CR-1 §3 (CR-1.6: an entry of an earlier phase only if `about` names it; CR-1.9: earlier flows need `about`); `brief-iteration.md` §3 (withdrawals only of entries born in this flow, because frozen IR may cite the others).
- **Acceptance:**
  - `fs_brief_29_amendment_about_r6_changes_r6`: *Given* E02 after architectural ready, *when* the planted amendment about R-6 is merged, *then* R-6 becomes 08:00 citing the amendment turn.
  - `fs_brief_29_unnamed_earlier_entry_is_refused`: *Given* an architecture link whose merge returns a changed R-2 with no turn naming R-2, *when* it is merged, *then* the merge is refused naming R-2.

#### FS-BRIEF-30 A refused write goes back to the writer, then to a person

A write or merge that the merge refuses, or whose result fails a check of FS-BRIEF-08, leaves the brief on disk unchanged and is made again with the reasons, as a model-only loop bounded by `limits.briefWriterAttempts` (default 3). When the bound is reached the flow waits for a person with a question that names the link, the bound and the last reasons ([11-models.md](11-models.md) FS-MODEL-32); "try again" grants a new bound.

- **Source:** decision 0172 (a merge that breaks the rules goes back to the writer with the reasons; the brief on disk changes only on a merge that holds); CR-1 §3 (CR-1.2: model-only bounds end in a wait for a person); observed behaviour (ts-oracle-2 `src/core/spec/delta.ts`: the brief restored when a merge is refused).
- **Acceptance:**
  - `fs_brief_30_bound_waits_for_a_person`: *Given* a recording whose delta writer answers break the merge three times, *when* the review step runs, *then* the brief's bytes are unchanged, the flow waits (exit 3) on a question naming `briefWriterAttempts`, and no fourth call was made.

#### FS-BRIEF-31 A contradiction is asked, never settled by the last answer

When an answer contradicts an earlier turn or entry, the interviewer asks which holds before the phase goes on (measured by G0, [12-eval.md](12-eval.md)). A writer that finds two turns in conflict that no later turn of the person resolved keeps both entries and an open question whose `about` names both; it never keeps the later one alone. G1's contradiction check is the backstop ([07-gates.md](07-gates.md)).

- **Source:** CR-1 §3 (BR-2's "the contradiction asked within the link"), §6 ("the last answer never wins"), §8 (`interview-contradiction-late`); `brief-iteration.md` §3 (both entries and an open question naming both).
- **Acceptance:**
  - `fs_brief_31_late_contradiction_is_asked`: *Given* `lend-interview-contradiction-late` on a good stand-in, *when* the planted answer "the thing's name can be at most 60 characters" is given, *then* the next interviewer turn is a question whose `topic` is `limits`, and the brief's G-1 cites the developer's answer to it.

### Proposals

#### FS-BRIEF-32 The architect proposes for the topics nobody settled

After a functional ready with `then: propose`, or after `flow.propose` in an open architecture link (which appends a turn `kind: propose`), one step makes one `architect` call. Its inputs: the brief, the `A-n` entries already settled in this flow and, in a new-feature flow, the app's; the vocabulary of FS-BRIEF-33 limited to what the installed packs offer; the team rules. Its label is `architecture.propose:<brief>:<hash8>`, the hash of those inputs. It returns one proposal for each architecture topic but `team-rule` that has no `A-n` entry in this flow: `{id: P-n, topic, drivenBy: [statement IDs], options: [{kind, text, consequence, downside, excludedBy?}], proposed, why}`, `proposed` the kind of one option. After the checks of FS-BRIEF-34 pass, the proposals packet is staged and the flow waits for `flow.accept`.

- **Source:** CR-1 §3 (CR-1.5: the step, the role, the label, the inputs, partial interviews through `flow.propose`, the output); [16-reference-app.md](16-reference-app.md) FS-APP-13, FS-APP-15.
- **Acceptance:**
  - `fs_brief_32_e01_proposes_nine_topics`: *Given* E01 at functional ready with `then: propose`, *when* the next step runs, *then* the proposals packet holds P-1…P-9, one per topic but `team-rule`.
  - `fs_brief_32_partial_propose_covers_open_topics`: *Given* E02 with every architecture topic settled but `offline`, *when* `flow.propose` and the next step run, *then* the packet holds exactly one proposal, on `offline`.

#### FS-BRIEF-33 Option kinds and their canonical order

Every option has a kind of its topic's closed list; the options of a proposal appear in the list's order, whichever is proposed, and two options of one kind are refused. The lists, with what a kind needs of the packs:

| Topic | Option kinds, in canonical order | Needs of every target's pack |
|---|---|---|
| `data` | `device`, `device-backup`, `our-server`, `third-party` | — |
| `personal-data` | `pick-one`, `read-all`, `none` | the capability it names is lowered ([10-packs.md](10-packs.md) FS-PACK-39) |
| `auth` | `none`, `platform-account`, `own-accounts`, `third-party` | `platform-account`: its capability is lowered |
| `sync` | `none`, `platform-cloud`, `our-server`, `third-party` | `platform-cloud`: its capability is lowered |
| `offline` | `full`, `read-only`, `online` | — |
| `port` | `local`, `our-server`, `third-party` | each platform-owned port's capability is lowered |
| `modules` | `shared-store`, `one-feature`, `separate-stores` | — |
| `delivery` | `app`, `library` | the delivery form's block (FS-PACK-40) |
| `dependency` | `none`, `library` | — |

An option whose kind needs what a target's installed pack lacks is not offered. This table is the **vocabulary** the architecture interviewer and the architect read.

- **Source:** CR-1 §7 rules 2 and 5 (canonical order fixed by program, independent of the proposed option; each option maps to a choice the packs can express), §3 (CR-1.4: the packs' vocabulary as data); [16-reference-app.md](16-reference-app.md) FS-APP-13 (Lend's orders, which this table agrees with); new (option kinds as the way order and pack-expressibility are checked).
- **Acceptance:**
  - `fs_brief_33_order_is_by_kind`: *Given* a recorded proposal on `data` listing `our-server` before `device`, *when* it is checked, *then* it is refused with `proposal/order`.
  - `fs_brief_33_library_needs_the_pack`: *Given* an installed Android pack with no `deliver.library` block, *when* the vocabulary is computed, *then* `delivery` offers `app` only.

#### FS-BRIEF-34 A proposal passes program checks before a person sees it

A proposal is refused (and the call made again with the reasons, bounded by `limits.briefWriterAttempts`, ending in a question to a person) when: a kind is outside its topic's list or not offered (`proposal/kind`); the order is not canonical (`proposal/order`); an option has an empty `consequence` or `downside` (`proposal/consequence`); the longest consequence is more than 1.5 times the shortest (`proposal/balance`); a `drivenBy` or `excludedBy` ID is no statement of the brief (`proposal/ref`); the proposed option has `excludedBy` (`proposal/excluded`); fewer than two options are offered (`proposal/alone`); or a text fails the packet language rule of [07-gates.md](07-gates.md) (`packet/language`). An option the brief excludes stays listed with its `excludedBy`, so the person sees why. Whether a proposal agrees with the brief beyond `excludedBy` is G1's contradiction check at the architecture review.

- **Source:** CR-1 §7 rules 2–6 (canonical order, consequence and downside, the 1.5 factor, `packet/language`, pack-expressible, contradiction refused); [16-reference-app.md](16-reference-app.md) FS-APP-13 ("only the first option is allowed by N-1"), FS-APP-45 (authored answers pass the same checks).
- **Acceptance:**
  - `fs_brief_34_lend_proposals_pass`: *Given* E01's authored proposals, *when* they are checked, *then* every check passes and P-5's `online` option has `excludedBy: [N-1]`.
  - `fs_brief_34_missing_downside_is_refused`: *Given* the same packet with P-7's second option lacking a downside, *when* the step runs, *then* it is refused with `proposal/consequence` and asked again.

#### FS-BRIEF-35 High risk is decided by program

A proposal is high-risk when its topic is `personal-data`, `auth` or `sync`; when its topic is `data` and it offers any kind but `device`; or when its topic is `port` and it offers `third-party`. A `highRisk` value a model returns is ignored. The proposals packet marks each high-risk proposal.

- **Source:** CR-1 §7 rule 7 (sign-in, personal data, data leaving the device, sync of personal data, third parties receiving personal data); [16-reference-app.md](16-reference-app.md) Q-APP-2 (by topic), FS-APP-13 (exactly P-1…P-4 in Lend); Q-BRIEF-3 (`port` with `third-party`).
- **Acceptance:**
  - `fs_brief_35_lend_high_risk_is_p1_to_p4`: *Given* E01's proposals with `highRisk: false` written on every one by the recording, *when* the packet is staged, *then* exactly P-1, P-2, P-3 and P-4 are marked high-risk.

#### FS-BRIEF-36 The accept act

`flow.accept {packet, all?, named?: [P-n…], change?: [{id, option | text}]}` is accepted only on the staged proposals packet (`packet/stale`, `packet/unseen`, exit 5). `all: true` accepts every proposal that is not high-risk; `named` accepts the proposals it lists, high-risk or not; each high-risk proposal must be listed in `named` or in `change`, otherwise the act is refused (`accept/high-risk-unnamed`, exit 5, naming the missing IDs) and nothing is written. The act appends one turn `by: developer`, `kind: accept`, whose text quotes, for each accepted proposal, its topic, the proposed option's text and its consequence; then one turn `kind: change` per change. A change that picks another listed option by its number is accepted as that option, quoted the same way; a change in words, or to an excluded option, is interviewed: the link stays open and the interviewer asks about that topic. A proposal neither accepted nor changed stays unsettled and is interviewed the same way. When nothing is left to interview, the architecture review runs (FS-BRIEF-23).

- **Source:** CR-1 §3 (CR-1.5: one turn quoting option and consequence; one turn per change, interviewed; high-risk listed by ID), §7 rules 7–8, §12.1 OQ-4; [16-reference-app.md](16-reference-app.md) FS-APP-14; Q-BRIEF-4 (proposals left undecided).
- **Acceptance:**
  - `fs_brief_36_accept_all_without_names_is_refused`: *Given* E01 at its proposals packet, *when* `all: true` is given with no ID named, *then* it exits 5 with `accept/high-risk-unnamed` naming P-1, P-2, P-3, P-4, and no turn is written.
  - `fs_brief_36_accept_naming_high_risk`: *Given* the same state, *when* `all: true` and `named: [P-1, P-2, P-3, P-4]` are given, *then* one accept turn quoting nine options with their consequences is written, and the review yields A-1…A-9.
  - `fs_brief_36_change_in_words_is_interviewed`: *Given* E01's packet, *when* P-4 is changed with the text "sync between my two phones", *then* a change turn is written and the next step is an interviewer question with `topic: sync`.

#### FS-BRIEF-37 Nothing proposed enters the brief without the act, and accepted proposals keep their provenance

No step writes a proposal into the brief, the IR or any record other than the proposals packet before `flow.accept`. An `A-n` merged from an accepted option holds `proposal: {id, kind}` and cites the accept turn, whose `author` is the person who accepted. The green-light packet shows each such entry as proposed by sherpa and accepted by that person ([07-gates.md](07-gates.md)).

- **Source:** CR-1 §7 rules 1 and 9 (nothing without `flow.accept`; "proposed by sherpa, accepted by <git identity>").
- **Acceptance:**
  - `fs_brief_37_no_proposal_before_accept`: *Given* E01 killed after the proposals packet is staged, *when* the brief and `.sherpa/ir/` are read, *then* neither holds any text of a proposal.
  - `fs_brief_37_accepted_entry_names_its_proposal`: *Given* E01 at architectural ready, *when* A-1 is read, *then* it holds `proposal: {id: P-1, kind: device}` and cites the accept turn.

### Amendments and later interviews

#### FS-BRIEF-38 Amendments

`flow.amend {text, about?, packet?}` writes the person's correction as a turn `kind: amendment`, with `about` when given:

- **while a phase link is open**, the turn is appended to it; the staged packet goes stale and the interviewer continues;
- **after architectural ready and before the IR writer's first call**, it opens an `amendment` link; the flow returns to review, and a new ready is needed (FS-BRIEF-26);
- **once the IR writer's first call has been made**, it is refused (`amend/after-write`, exit 5): from then on the brief changes only when sherpa asks ([06-ir-writing.md](06-ir-writing.md)).

With `packet`, the act is refused when that packet is stale (exit 5). The amendment's text passes FS-BRIEF-15.

- **Source:** CR-1 §3 (CR-1.6: the three cases; `--continue` removed); `brief-iteration.md` §3; [16-reference-app.md](16-reference-app.md) FS-APP-28.
- **Acceptance:**
  - `fs_brief_38_e02_amendment_opens_a_link`: *Given* E02 after architectural ready, *when* the planted amendment about R-6 is made, *then* `lend.3.amendment.yaml` opens with the amendment turn, and the flow waits for a review and a new ready before the pre-flight clarification.
  - `fs_brief_38_amendment_after_write_is_refused`: *Given* E01 after the IR writer's first call, *when* an amendment is made, *then* it exits 5 with `amend/after-write` and no link changes.

#### FS-BRIEF-39 A new-feature flow interviews both phases on new links

A new-feature flow on an app with a brief appends a functional link to the chain, whose interviewer reads the brief and asks only what the brief does not settle about the request, and then an architecture link, whose interviewer reads the app's `A-n` entries and asks only about what the feature touches. With `then: unchanged` at functional ready, the person says that the feature changes no architecture: the ready turn records it, no architecture link opens, and that ready is the confirmation (FS-BRIEF-26). When the IR writer later needs new architecture, it asks ([06-ir-writing.md](06-ir-writing.md)).

- **Source:** decision 0172 (the incremental interview); CR-1 §3 (CR-1.9: both phases, `--then unchanged`, the writer asks later); [16-reference-app.md](16-reference-app.md) E03.
- **Acceptance:**
  - `fs_brief_39_e03_unchanged_opens_no_architecture_link`: *Given* E03 at its functional packet, *when* ready is given with `then: unchanged`, *then* the chain gains no architecture link, the flow records the confirmation, and the next step is the pre-flight clarification.

#### FS-BRIEF-40 One flow at a time changes a brief

While a flow has a link of a brief open, or has a confirmed brief it has not finished with, another flow that would append to that brief's chain is refused (`brief/busy`, exit 5, naming the holding flow). Flows that read the brief without changing it are not affected.

- **Source:** decision 0172 ("one incremental interview at a time per brief"); new (stated for every link kind).
- **Acceptance:**
  - `fs_brief_40_second_feature_flow_is_refused`: *Given* E03 in its functional phase, *when* a second new-feature flow on `lend` is started, *then* it exits 5 with `brief/busy` naming E03's flow.

#### FS-BRIEF-41 The brief diff

`flow.briefDiff {id, from?, to?}` is a read. It compares two briefs of the flow (by hash, among the briefs of the flow's packets and the current one; default: the last packet shown, and the current brief) and lists each entry as `added`, `changed` (with the old and new text), `withdrawn` or `unchanged`, each with its `turns` and `link`. An entry of an earlier flow that changed is flagged when a frozen IR element cites it (through the trace matrix, [02-ir.md](02-ir.md) FS-IR-85): "changes approved architecture" for an `A-n`, "changes approved behaviour" for the others.

- **Source:** `brief-iteration.md` BR-1 (`flow.briefDiff`, the four states, turns); CR-1 §3 (CR-1.9: the flag "changes approved architecture that frozen IR depends on"), §10 (BR-1 survives); [16-reference-app.md](16-reference-app.md) FS-APP-41.
- **Acceptance:**
  - `fs_brief_41_e01_clarify_diff`: *Given* E01 after its clarification, *when* the diff from the confirmed hash is read, *then* R-3 and G-4 are `changed`, R-15 is `added`, every other entry is `unchanged`, and no file changed.
  - `fs_brief_41_frozen_dependency_is_flagged`: *Given* E03 whose clarification changes A-6, cited by frozen `lend.loan-store`, *when* the diff is read, *then* A-6 is flagged "changes approved architecture".

### Determinism and resumption

#### FS-BRIEF-42 Every interview step resumes

An act writes its turn before any other effect (decision 0182), and the link file is written whole (FS-REC-15). A step that writes a question, a read-back, a brief, a merge or a packet, killed at any point, is run again by the next `flow next` and ends where the uninterrupted run ends, with every accepted model answer served from the cache. A merge writes the brief once, whole; a stop before that write leaves the old brief. An act given again after a kill that wrote its turn is not written twice.

- **Source:** decision 0182 (the act is written first; everything resumes); principle FS-PRIN-14; `brief-iteration.md` §3 (crash recovery table).
- **Acceptance:**
  - `fs_brief_42_e01_interview_under_failpoints`: *Given* E01 from its request to architectural ready, *when* it is killed at each failpoint in turn and resumed, *then* every link and the brief equal those of the uninterrupted run, and the call log counts no call twice.
  - `fs_brief_42_repeated_accept_writes_once`: *Given* E01 killed just after the accept turn was written, *when* the same accept act is given again, *then* the link holds one accept turn.

#### FS-BRIEF-43 Unchanged inputs make no call

Running a review again on an unchanged link, or re-staging an unchanged packet, makes no model call: every call is answered from the cache, and every written file keeps its bytes. Assembling an interview call on two equal copies gives equal prompts and labels.

- **Source:** principle FS-PRIN-05; CR-1 §3 (determinism: labels from the transcript, the turn number and the brief's hash; unchanged inputs mean zero calls).
- **Acceptance:**
  - `fs_brief_43_rerun_review_is_free`: *Given* E01 at its functional packet, *when* the review step is run again on a copy with a provider that refuses every call, *then* it succeeds, makes no call, and `git status` is clean.

### The decision log and conventions

#### FS-BRIEF-44 The decision log

Each brief has one decision log, `.sherpa/decisions/<brief>.yaml`, append-only. An entry holds `id` (`D-<uuid>`, [01-records.md](01-records.md) FS-REC-10), `title`, `decision` (the words), `source` (`brief`, `spec`, `gate` or `code`), `side` (`spec` or `code`), `touches` (IR elements, for `code`), `requirements` (statement IDs it serves), `closes` (a `Q-n` or a question's record ID), `supersedes` (an earlier `D-…`), `flow`, `author` and `at`, and the signing fields of [13-targets-release.md](13-targets-release.md) when the project signs. An entry is never changed; a later one supersedes it. The writer, the reviser and the scenario writer read the `spec` side, and a `code` entry only when it touches an element they write; the implementer and the probe never read the log ([06-ir-writing.md](06-ir-writing.md)).

> **Note 2026-12-18 (M9, FS-PROTO-38):** `flow` is absent on a decision recorded outside any flow (`brief.answer`, `source: gate`); every decision taken in a flow names it.

- **Source:** old schema `docs/rewrite/inputs/schemas/decisions.schema.json` (fields, append-only, supersedes); decision 0052 (sides, `touches`); S6-08 (UUID IDs); [01-records.md](01-records.md) (the map).
- **Acceptance:**
  - `fs_brief_44_closing_q1_appends_a_decision`: *Given* E10 closing Q-1 with an answer, *when* the decision log is read, *then* it gained one entry with `closes: Q-1`, the answer, the author, and every earlier entry is byte for byte unchanged.

> **Note 2026-12-18 (M10): a decision taken outside a flow is sealed in its log.** The decision log gains `acts`, a list of act records (13 FS-REL-16, FS-REL-17), absent when empty, so a project that does not sign keeps every byte, and append-only like `entries`. In a project that signs, `brief.answer` (14 FS-PROTO-38) checks the person's key and the trusted chain before anything is written, then writes its decision and, in the same write, its seal: an act of kind `answer` (namespace `sherpa-answer`) about `<brief>#decision:<D-id>`, on the hash of the whole decision as written (purpose `brief-decision/1`). A decision of a flow is not sealed here: it rests on the flow's sealed turns (13 FS-REL-19). Every reader of the log in the engine (the questions still open, the overdue questions of G1, the flow's waits, the prompts) leaves out a decision taken outside a flow whose seal is missing, of another hash, or does not verify against the project's approvers chain, so the question it closed is open again. The writers keep it, since the log is append-only, and `brief.answer` on a question such a decision closed is refused with `signing/invalid` naming it (exit 5) and writes nothing. `schemas/brief/decisions.schema.json` carries the act's shape. Test: `fs_rel_19_brief_answer_is_sealed_in_the_log`.

#### FS-BRIEF-45 Conventions are born from answers

`.sherpa/conventions.yaml` holds `C-n` entries: `{id, text, from, at, supersedes?}`, where `from` is the decision (`D-…`) recording the person's answer it was born from. A convention is added only when a person, answering a question, gives a convention text with the answer; the text is the person's. Entries are append-only and superseded, never changed. The writer, the reviser and the scenario writer read the conventions; the implementer and the probe do not.

- **Source:** old schema `docs/rewrite/inputs/schemas/conventions.schema.json`; old docs `docs/sherpa.md` §2.10 (`question.close --convention`, who reads them); decision 0052.
- **Acceptance:**
  - `fs_brief_45_convention_comes_with_an_answer`: *Given* a reviser question on `lend.loans` answered with the convention "Dates are shown in the phone's format", *when* the answer is recorded, *then* `conventions.yaml` gains C-1 whose `from` is the new decision, and the next writer call holds it as data.

## Deliberate differences

- **Two phases, four link kinds.** The interview has a functional and an architecture phase, each its own link; clarify and amendment links join the chain (FS-BRIEF-01). Before: one transcript per interview, and the brief written in the step that ended it. Reason: CR-1.1.
- **No cap.** `limits.interviewQuestions` (20) and the interviewer's `done` are gone; only a person's ready ends a phase (FS-BRIEF-11). Reason: CR-1 R2, OQ-3.
- **A banner instead of an end.** The shallow-question rule is a program over the interviewer's labels; it proposes, with a cool-down, and never ends a phase (FS-BRIEF-20, FS-BRIEF-21). Reason: CR-1 §5.
- **A meter and a topic map** in status and packets, never in a prompt; the meter is outside the packet hash (FS-BRIEF-22, FS-BRIEF-24). Reason: CR-1.2; new so that time does not stale a packet.
- **Ready replaces the brief confirmation.** Architectural ready (or functional ready with `unchanged`) is the confirmation; `flow.confirm` no longer confirms a brief (FS-BRIEF-26). Reason: CR-1 OQ-2.
- **Ready needs a passing G1.** G1 runs at every review and its findings are questions in the link; ready is refused while one is unanswered (FS-BRIEF-27). Before: G1 ran once after the interview, and a contradiction named by an open question passed. Reason: CR-1.3, decision 0184; Q-BRIEF-2.
- **Later reviews of a link merge.** Only the first review of a creation flow's functional link writes the brief whole; every later write is a delta merged by program (FS-BRIEF-23). Before: the brief writer rewrote the whole brief from the whole transcript. Reason: stability of entries a person read; Q-BRIEF-1.
- **The architecture section and proposals.** `A-n` entries with topic, consequence and owner fold in the old `delivery` list; an `architect` role proposes options of fixed kinds in canonical order, high risk is computed by program, and the person names each high-risk proposal (FS-BRIEF-06, FS-BRIEF-32…37). Reason: CR-1.4, CR-1.5, CR-1 §7.
- **Off-list questions are refused by program,** including any naming a platform word of an installed pack (FS-BRIEF-13). Reason: CR-1 §1; FS-PRIN-17.
- **Person text is checked for leaks before it is committed** (FS-BRIEF-15). Before: a secret in an answer was written to the transcript and stopped only the next call. Reason: FS-PRIN-16.
- **An entry must cite a turn of the person** (FS-BRIEF-04); a changed entry may keep citing earlier turns beside the new link's (FS-BRIEF-28). Before: any turn number of the chain passed, and a changed entry cited the new transcript only. Reason: traceability to what a person said.
- **Open questions may close at G5,** and a closed question leaves the brief unchanged after the confirmation (FS-BRIEF-07). Before: `closesAt` G1–G4. Reason: Q-APP-5.
- **Amendments, withdrawals, empty merges and the brief diff** are built in (FS-BRIEF-38, FS-BRIEF-05, FS-BRIEF-28, FS-BRIEF-41); `--continue` does not exist. Reason: CR-1.6, BR-1/BR-2 as CR-1 §10 keeps them.
- **No answer by time.** A brief's question never takes its proposed answer for elapsed time or by default; the old interviewer's "take your default" is now naming the proposed option, a person's answer (FS-BRIEF-07, FS-BRIEF-14). Reason: FS-PRIN-07.
- **New formats.** The brief and links have `sherpa: "1.0"`, typed turn kinds, `added`/`link` instead of `interview`, `results` instead of `expectedResult`, `proposed` instead of `default`, and decision IDs `D-<uuid>`. Reason: decision 0206, OD-30.

## Decided questions

The owner accepted every recommendation below on 2026-12-17 (SP-C review); each is now part of the rules above.

- **Q-BRIEF-1 Later reviews of the same link: merge, or rewrite whole?** A person may review, answer more, and review again. Rewriting the whole brief from the whole link each time can renumber or reword entries the person already read. **Recommendation:** only the first functional review of a creation flow writes the brief whole; every later review is a delta merged by program, so unchanged entries keep their bytes (FS-BRIEF-23). Blocks FS-BRIEF-23. **Decided (2026-12-17):** as recommended.
- **Q-BRIEF-2 Does an unanswered G1 question block ready?** The old G1 let a contradiction pass when an open question named both statements. **Recommendation:** yes, block ready until G1's questions are answered in the link (the answer is merged at the next review); a person who wants to leave something open answers "I don't know", which becomes a `Q-n` with a gate. One rule, and no unchecked brief reaches the writer. Blocks FS-BRIEF-27; [07-gates.md](07-gates.md) must agree. **Decided (2026-12-17):** as recommended.
- **Q-BRIEF-3 Is a `port` proposal that offers a third party high-risk?** Q-APP-2 classified by topic (`personal-data`, `auth`, `sync`; `data` when an option leaves the device) and left out CR-1 §7's "third parties that receive personal data". **Recommendation:** add `port` when any option is `third-party`; Lend is unchanged (its P-6 offers `local` and `our-server`). Blocks FS-BRIEF-35's last clause. **Decided (2026-12-17):** as recommended.
- **Q-BRIEF-4 A proposal neither accepted nor changed in the act.** Refuse the act, or interview that topic? **Recommendation:** interview it, as a change in words is; refusing would push the person to accept something to get on. Blocks FS-BRIEF-36's last clause. **Decided (2026-12-17):** as recommended.
- **Q-BRIEF-5 Interview transcripts are not trimmed.** The rewrite plan lists S6-06's trimming among CR-1's dependencies, but [11-models.md](11-models.md) FS-MODEL-31 (accepted) says interview calls always read their whole link, and CR-1 §5 defers compaction to the result of `lend-interview-long`. **Recommendation:** keep FS-MODEL-31: no trimming of interviews; the meter shows input tokens per call, and compaction by program (confirmed read-backs, the last k turns, a topic index) is added only if `lend-interview-long` fails its floor. Blocks FS-BRIEF-17. **Decided (2026-12-17):** as recommended. No change was needed: [11-models.md](11-models.md) FS-MODEL-31 stands and FS-BRIEF-17 says it.
- **Q-BRIEF-6 `sources/` in the map.** [01-records.md](01-records.md) lists `.sherpa/sources/` as "snapshots of the sources a brief cites", detailed here. A brief cites only turns; documentation is cited by IR files (`citations`, [02-ir.md](02-ir.md) FS-IR-01). **Recommendation:** change 01's row to "snapshots of the documentation IR files cite", detailed in [06-ir-writing.md](06-ir-writing.md) (FS-WRITE-20). Blocks no rule here. **Decided (2026-12-17):** as recommended. Applied to [01-records.md](01-records.md)'s `sources/` row.
