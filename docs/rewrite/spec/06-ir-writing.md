# 06 Writing the IR (`WRITE`)

## Purpose

This file says how the IR comes to be written from a confirmed brief: the IR writer, one kind of file at a time, its typed answers checked by [02-ir.md](02-ir.md) and repaired within a bound that ends in a question to a person; the questions the writer may ask back, which reach the person, are merged into the brief and are followed by a harmonise pass before writing goes on; the reviser, which answers findings with recorded operations; the scenario writer and the scenarios the engine proposes from surviving mutants; and what every model that writes the IR leaves behind (operations, questions, the trace from brief to elements, the slices judges read). What the gates conclude is [07-gates.md](07-gates.md); the acts and the order of steps are [08-flows.md](08-flows.md).

## Concepts

- **Brief, entry, statement, link, clarify link, turn, merge, brief confirmation, decision log, conventions:** [05-interview-brief.md](05-interview-brief.md). **IR file, kind, element, element path, origin, draft, frozen, data hash, recorded operation, chain, trace matrix:** [02-ir.md](02-ir.md). **Role, label, call, data element, slice, model-only loop, bound:** [11-models.md](11-models.md). **Mutation report, survivor, proposal (of a scenario):** [04-semantics.md](04-semantics.md).
- **IR writer:** the role `irWriter`. A **writer call** writes the files of one kind; an **attempt** is one writer call or one repair of that kind.
- **Kind order:** `domain`, `port`, `feature`, `composition`, the order in which files freeze. A **kind's turn** is the writing of every file of that kind for the brief.
- **Writer context:** what every writer call reads (FS-WRITE-02).
- **Pre-flight clarification:** the writer call that returns only questions, before any file of the brief's current hash is written (FS-WRITE-03).
- **Ask:** one question the writer puts to the person, about brief entries (FS-WRITE-04). A **pass** is the set of asks of one call, after the program filter (FS-WRITE-05).
- **Harmonise pass:** G1 run in harmonise mode on the whole brief after a clarify merge; its checks are [07-gates.md](07-gates.md)'s. A pass is **clean** when it finds nothing.
- **Carried confirmation:** the brief confirmation moved from one brief hash to the next along a verified clarify link (FS-WRITE-09).
- **Rewrite mark:** a kind whose drafts must be written again because entries they rest on changed (FS-WRITE-17).
- **Reviser:** the role `irReviser`: it answers findings with operations, a rejection a program checks, or a question (FS-WRITE-23…27).
- **Scenario writer:** the role `scenarioWriter` (FS-WRITE-28). **Vocabulary:** the parts of a file the scenario writer may read.
- **Proposed scenarios:** the scenarios the engine computes from surviving mutants with no model ([04-semantics.md](04-semantics.md) FS-SEM-49…56).

Examples use Lend ([16-reference-app.md](16-reference-app.md)).

## Rules

### Preconditions and context

#### FS-WRITE-01 The IR is written only from a confirmed brief, inside a flow

A writer call is made only as a step of a flow, and only when the brief's current hash is confirmed in that flow: confirmed by ready ([05-interview-brief.md](05-interview-brief.md) FS-BRIEF-26), or reached from a confirmed hash along carried links (FS-WRITE-09). When the flow has a clarify link, the current hash must also have passed a clean harmonise pass. Otherwise the step is refused (`write/brief-unconfirmed`, exit 5) and no call is made. No method or command writes an IR file outside a flow.

- **Source:** decision 0183 (the brief is ready for the writer when a flow confirmed it as it is now); observed behaviour (ts-oracle-2 `src/core/spec/writer.ts`: the writer refused a brief with diagnostics or not confirmed at its hash); CR-1 §6 (a clean harmonise pass), §6 "The green light" (readiness); principle FS-PRIN-02; decision 0181.
- **Acceptance:**
  - `fs_write_01_unconfirmed_brief_is_refused`: *Given* E01 at its architecture packet before ready, *when* the write step is forced, *then* it exits 5 with `write/brief-unconfirmed` and the call log is empty.
  - `fs_write_01_no_write_method_outside_a_flow`: *Given* the protocol's method table, *when* every write method is listed, *then* none writes an IR file except through a flow's step.

#### FS-WRITE-02 What the writer reads, and never reads

A writer call holds, in its system parts: the writer's and the IR semantics' prompt files; the IR schema of its kind; the profiles the project may use; the team rules of side `spec`; the capabilities, data kinds and delivery forms the installed packs offer ([10-packs.md](10-packs.md) FS-PACK-39, FS-PACK-40). As data elements ([11-models.md](11-models.md) FS-MODEL-18): the confirmed brief; the decision log's `spec` entries and the `code` entries that touch an element of the files it writes; the conventions; the list of the project's assets (ID, path, format); the files already written in this flow; and in a new-feature flow the app's IR files the brief's changed entries reach through the trace matrix. It never holds a path or a body under `generated/`, `native/` or `.sherpa/units/` (`gen/person-context`, [09-generation.md](09-generation.md) FS-GEN-38), a diff reader's output, a finding, the meter, a run log or a link of the brief: such a context is refused before the call (`write/context-refused`, exit 5).

- **Source:** observed behaviour (ts-oracle-2 `src/core/spec/writer.ts` `writerContext`: prompt, semantics, schemas, profiles, spec rules; the approved brief, its log, the conventions, the assets; `refuseHandContext`); decision 0052 (sides); decision 0090 (people's code never in a writer's context); old docs `docs/sherpa.md` §4.1 ("mai codice di persone").
- **Acceptance:**
  - `fs_write_02_writer_reads_the_brief_not_the_links`: *Given* E01's first writer call under capture, *when* its data elements are listed, *then* they include the brief, the decision log and the conventions, and no element's source is a link file.
  - `fs_write_02_native_path_is_refused`: *Given* a decision whose text names `native/ios/LoanStore.swift`, *when* the writer context is assembled, *then* it is refused with `gen/person-context` and no call is made.

### Clarification

#### FS-WRITE-03 A pre-flight call asks before anything is written

Before the first writer call on a brief hash, one call `ir.write.clarify:<brief>:<hash8>` (role `irWriter`, the writer context) returns `ask` and no file; files in its answer are refused. After the program filter, asks open a clarify link (FS-WRITE-06); no ask lets writing start. The pre-flight call is made again on every new brief hash that writing has not started from, until one returns no ask after the filter.

- **Source:** CR-1 §6 ("Pre-flight. One call, `ir.write.clarify:<brief>:<hash8>` … returns `ask` … and no files. Most questions therefore arrive before any draft exists."), §2 step 7; Q-WRITE-5 (again on each new hash).
- **Acceptance:**
  - `fs_write_03_e01_preflight_asks_two`: *Given* E01 after architectural ready, *when* the next step runs, *then* one call labelled `ir.write.clarify:lend:<hash8>` is made, the clarify link `lend.3` opens with two questions (about R-3, and about R-2 and R-5), and no IR file exists.
  - `fs_write_03_no_ask_starts_writing`: *Given* E01 after its clean harmonise pass, *when* the pre-flight on the new hash returns no ask, *then* the next step is the domain's writer call.

#### FS-WRITE-04 An ask's shape, and when to ask

An ask is `{about: [entry IDs], affects: [kinds or element names], question, options: [{text, consequence}], why}`, with zero or two to four options. The writer's prompt tells it to ask only when the options lead to different observable behaviour (different scenario steps, vectors or port calls), and never about what the conventions, the team rules or the packs already decide; that it holds is measured by G0 ([12-eval.md](12-eval.md): `lend-ir-clarify-planted`, `lend-ir-clarify-sound`). There is no third way between asking and what the brief settles: the writer never fills a gap with a guess it does not ask about (FS-WRITE-18).

- **Source:** CR-1 §6 (the ask's fields; the asking rule; "there is no third path between asking and settled"); decision 0160 (guesses go to a person); [16-reference-app.md](16-reference-app.md) FS-APP-33.
- **Acceptance:**
  - `fs_write_04_cases_run_on_stand_ins`: *Given* the G0 cases `lend-ir-clarify-planted` and `lend-ir-clarify-sound`, *when* they run on a good and a bad stand-in, *then* the good one passes both floors and the bad one fails at least one.
  - `fs_write_04_one_option_is_refused`: *Given* a recorded ask with exactly one option, *when* it is validated, *then* it stops with `model/output-invalid` at its `options`.

#### FS-WRITE-05 A program filters and orders the asks

Before a person sees anything, a program: refuses the whole answer, and makes the call again with the reason, when an ask's `about` names no entry of the brief (`ask/unknown-about`; a model-only loop bounded by `limits.writerAttempts`); drops an ask whose `about` set and `affects` set both equal those of an ask already answered in this flow, or of an earlier ask of the same pass; and orders the rest by the number of elements and kinds they affect, most first, then by their first `about` ID. The asks dropped are logged with the ask they repeat. `status` shows, per clarify link, the number of passes and of asks, and says when a pass asks more than the one before; nothing stops on it.

- **Source:** CR-1 §6 ("The program filter": refuse unknown `about`, drop duplicates, merge, order by elements affected; visibility, not a stop).
- **Acceptance:**
  - `fs_write_05_repeated_ask_is_dropped`: *Given* E01's second pre-flight whose recorded answer repeats the R-3 ask already answered, *when* it is filtered, *then* no clarify link opens and the run log names the dropped ask.
  - `fs_write_05_unknown_about_is_asked_again`: *Given* a recorded pre-flight whose ask is about `R-99`, then a valid one, *when* the step runs, *then* the first is refused with `ask/unknown-about` and the clarify link holds the second's asks.

#### FS-WRITE-06 Asks become a clarify link, and the flow waits

A pass opens the next link of the chain, `<brief>.<n>.clarify.yaml`, and appends each ask as a question turn `by: irWriter`, with `about` and its options (each option's text followed by its consequence). The flow waits on `flow.answer` ([08-flows.md](08-flows.md)), phase `ir`, step `clarify`. Answers follow [05-interview-brief.md](05-interview-brief.md) FS-BRIEF-14 and FS-BRIEF-15. A question of the link left unanswered keeps the flow waiting; nothing is answered by time or by default.

- **Source:** CR-1 §6 ("Records": the next link, `by: irWriter`; status `ir / clarify`, waiting on `flow.answer`); principle FS-PRIN-07.
- **Acceptance:**
  - `fs_write_06_flow_waits_on_clarify`: *Given* E01 after its pre-flight asked, *when* `flow.status` is read, *then* the flow is at `ir`, step `clarify`, waiting on `flow.answer` with two questions whose `about` sets are [R-3] and [R-2, R-5].

#### FS-WRITE-07 Answers are merged by program

When every question of the clarify link has an answer, a step runs the delta brief writer and the merge of [05-interview-brief.md](05-interview-brief.md) FS-BRIEF-28 on the link: every changed or added entry cites a turn of the link; entries named by a question's `about` may change; an empty merge is accepted. An answer "I don't know." becomes an open question citing the ask and the answer, and changes no entry. An answer that contradicts an entry the question did not name is not merged over it: the merge writer returns a question, appended to the same link, that quotes both (FS-BRIEF-31).

- **Source:** CR-1 §6 ("Once every question is answered, the delta brief writer and `mergeBrief` merge the answers. Every changed entry cites clarify turns. An empty merge is accepted."; "An answer that contradicts an existing entry is asked about. The last answer never wins."); [16-reference-app.md](16-reference-app.md) FS-APP-25, FS-APP-41.
- **Acceptance:**
  - `fs_write_07_e01_merge`: *Given* E01's clarify link answered from FS-APP-32, *when* the merge step runs, *then* R-3 changed, R-15 was added and the brief's other entries are byte for byte unchanged (G-4 changes only after harmonise, FS-WRITE-08).
  - `fs_write_07_unknown_stays_open`: *Given* an ask about R-13 answered "I don't know.", *when* the merge runs, *then* the brief gains an open question citing the ask and the answer, and R-13 is unchanged.

#### FS-WRITE-08 Every merge is followed by a harmonise pass; its findings are questions

After every clarify merge, the step `ir / harmonise` runs G1 in harmonise mode on the whole brief ([07-gates.md](07-gates.md)), with its model checks on another tier and model than the writer ([11-models.md](11-models.md) FS-MODEL-06). Nothing it finds is applied to the brief. A finding that sends something back to the writer (an unresolved reference) is handled as an attempt of the merge; every other finding becomes a question turn in the same clarify link, `by: harmonise`, with `about` naming the entries it concerns and quoting both. When they are answered, the merge runs again (FS-WRITE-07), then another harmonise pass. The loop ends when a pass is clean. No number of passes stops it; each pass that finds something waits for a person.

- **Source:** CR-1 §6 ("The harmonisation gate"; "Findings never rewrite an entry"; "The loop ends when a pass finds nothing. There is no cap: each pass waits for a person."); owner's answer recorded in CR-1 §12.1 (a gate re-evaluates the whole brief after the latest edits); principle FS-PRIN-12.
- **Acceptance:**
  - `fs_write_08_e01_harmonise_asks_once`: *Given* E01 after its clarify merge, *when* harmonise runs, *then* one question `by: harmonise` about R-15 and G-4 is appended to `lend.3`; *and when* it is answered from FS-APP-32 and merged, *then* G-4 is restated citing the answer and the next pass is clean.
  - `fs_write_08_finding_never_edits_the_brief`: *Given* the harmonise pass with its finding, *when* the step ends, *then* the brief's bytes equal those after the merge.

#### FS-WRITE-09 The confirmation is carried along verified clarify links

After a clean harmonise pass, the step appends `{from, to, link, changed}` to the flow's brief confirmation ([08-flows.md](08-flows.md)): `from` the hash before the link's first merge, `to` the current hash, `changed` the entry IDs the link's merges changed, added or withdrew. A brief hash H is confirmed when it is the hash readied, or the `to` of a carried item whose `from` is confirmed and which is **verified**: its link is a clarify link of the flow in the brief's chain at H; every entry in `changed` cites a turn of that link in the brief at H; and G1's harmonise verdict record for H is clean ([07-gates.md](07-gates.md)). The check reads committed records only. The carried item is written after the brief; a stop between the two is repaired by the next step, which runs the check and writes the item. An amendment link is never carried: it needs a new ready.

- **Source:** CR-1 §6 ("Ready still holds": `confirmed.brief.carried`, verified links, written after the brief, repaired by status); CR-1 §3 (CR-1.6: an amendment needs a new ready); S5-05 (gate inputs from committed records).
- **Acceptance:**
  - `fs_write_09_e01_confirmation_is_carried`: *Given* E01 after its clean harmonise pass, *when* the flow record is read, *then* its confirmation has one carried item from the readied hash to the current hash naming `lend.3` and [R-3, R-15, G-4].
  - `fs_write_09_unverified_link_is_not_carried`: *Given* a copy where R-15's turns were changed on disk to cite only turn 5, *when* the confirmation is checked, *then* the current hash is not confirmed and the write step exits 5 with `write/brief-unconfirmed`.
  - `fs_write_09_stop_before_carry_is_repaired`: *Given* E01 killed after the brief was written and before the carried item, *when* `flow next` runs, *then* the item is written and the flow goes on to the pre-flight.

#### FS-WRITE-10 Questions about the brief from the reviser and the judges go to a clarify link

A reviser question (FS-WRITE-25) or a G2 question ([07-gates.md](07-gates.md)) whose `about` names only brief entries is not recorded on the IR file: it is appended to a clarify link (the open one, or a new one), `by: reviser` or `by: judge`, and follows FS-WRITE-06…09. Its answer lands in the brief, harmonise sees it, and the drafts that rest on the changed entries are rewritten (FS-WRITE-17).

- **Source:** CR-1 §6 ("The judges' and the reviser's questions about the brief … routed to a clarify link").
- **Acceptance:**
  - `fs_write_10_brief_question_from_reviser_is_routed`: *Given* a recorded reviser answer with `needs-intent` about [R-6] only, *when* it is recorded, *then* a clarify link holds it `by: reviser`, and `questions/lend.loans.yaml` is unchanged.

#### FS-WRITE-11 No clarification after the green light

Clarify links open only between the brief confirmation and the green light. After it, no step asks about the brief; a failure after the green light is a question of its own ([08-flows.md](08-flows.md), decision 0187).

- **Source:** CR-1 §6 ("Where it sits … It never happens after the green light: a failure there is handled by 0187.").
- **Acceptance:**
  - `fs_write_11_spec_gap_after_green_light_opens_no_link`: *Given* E08's flow after its green light, with an implementer spec gap on `lend.loan-store`, *when* the step runs, *then* no clarify link opens and the flow waits on the failure's question.

### Writing

#### FS-WRITE-12 One kind at a time, in kind order

The writer writes the brief's IR files one kind at a time, in kind order: one writer call per kind and attempt, labelled `ir.write:<brief>:<hash8>:<kind>:<attempt>` (`hash8` of the brief's current hash). Each call writes only files of its kind and sees the files of the earlier kinds as they are. A kind the brief does not need may return no file; a creation flow whose writing ends with no file at all is `write/empty`. A kind's turn ends when its files check (FS-WRITE-16); the next kind then starts.

- **Source:** decision 0056 (per kind, in freeze order; label; each call sees the files written so far; a kind may return nothing; `writer/empty`); observed behaviour (ts-oracle-2 `src/core/spec/writer.ts`).
- **Acceptance:**
  - `fs_write_12_e01_four_calls_in_order`: *Given* E01 after its clarification, *when* writing runs, *then* the writer calls are, in order, `ir.write:lend:<h>:domain:1`, `…:port:1`, `…:feature:1`, `…:composition:1`, and the feature call holds the domain and port files and not the composition.

#### FS-WRITE-13 A writer's files are typed answers, emitted by the engine and recorded

A writer answer is structured ([11-models.md](11-models.md) FS-MODEL-25): `files` (each an IR file's data without `sherpa`, `kind`, `status` and `frozen`, which the engine sets), `edits` (FS-WRITE-21) and `ask` (FS-WRITE-15). Each file's data is validated against the full schema of its kind ([02-ir.md](02-ir.md) FS-IR-04); a valid one is emitted canonically (FS-IR-09) at `.sherpa/ir/<id>.yaml` with `status: draft`, a new file at version `0.1.0`, and recorded as one operation `by: write` (FS-IR-74) whose `from` is null for a new file and the draft's data hash otherwise. A file the schema refuses is not written; its diagnostics, by JSON Pointer, go back to the writer.

- **Source:** plan §3.2 ("models return structured JSON. So an IR file is the canonical emission of its model"; operations as RFC 6902 patches); decision 0047 (every draft the end of its chain); [02-ir.md](02-ir.md) FS-IR-04, FS-IR-09, FS-IR-74.
- **Acceptance:**
  - `fs_write_13_written_file_is_canonical_and_recorded`: *Given* E01's domain call, *when* its answer is applied, *then* `.sherpa/ir/lend.domain.yaml` is the canonical emission of the answer's data with `status: draft` and version `0.1.0`, and `ir/operations/lend.domain.jsonl` has one line `by: write`, `from: null`, whose `to` is the file's data hash.
  - `fs_write_13_schema_refusal_goes_back`: *Given* a recorded domain answer whose `Loan` lacks `fields`, *when* it is applied, *then* no file is written and the next attempt's prompt holds `schema/required` at `/types/…/Loan`.

#### FS-WRITE-14 What a writer call may write

A writer call is refused, file by file, when a file's `id` is not an IR ID (`write/path`), its kind is not the call's (`write/kind`), or it names a file that is frozen (`write/frozen`) or, in a new-feature flow, a file the app already has (`write/exists`: an existing file changes only through `edits`). Refused files are not written; the reasons go to the next attempt.

- **Source:** observed behaviour (ts-oracle-2 `src/core/spec/writer.ts`: the path allowlist, `writer/path`, `writer/kind`, `writer/frozen`; `src/core/spec/delta.ts`: a new file over one the app has is refused); decision 0056, 0172.
- **Acceptance:**
  - `fs_write_14_port_in_domain_call_is_refused`: *Given* E01's domain call returning `lend.domain` and `lend.loan-store`, *when* it is applied, *then* `lend.domain` is written, `lend.loan-store` is refused with `write/kind`, and the attempt counts as failed.

#### FS-WRITE-15 A kind may answer with questions instead of files

A writer call may return `ask` instead of files: then it writes no file of that kind, even if it also returned some. The asks go through FS-WRITE-05…09 (a clarify link, merge, harmonise, carried confirmation), then FS-WRITE-17 marks what must be rewritten, and the kind is asked again on the new brief hash. A call that returns neither a file nor an ask for a kind the brief needs is a kind that needs nothing (FS-WRITE-12).

- **Source:** CR-1 §6 ("During writing. `FILES_SCHEMA` gains an optional `ask`. A kind that returns questions writes no files."), §2 step 9; [16-reference-app.md](16-reference-app.md) E03 (the writer needs a new port and asks).
- **Acceptance:**
  - `fs_write_15_e03_port_call_asks`: *Given* E03's port call returning a file and an ask about A-6 (a new port is needed), *when* it is applied, *then* no port file is written, a clarify link opens with the ask, and after its merge and a clean harmonise the port call is made again with the new brief hash in its label.

#### FS-WRITE-16 Each kind is checked; a broken draft is repaired; the bound ends in a question

After each attempt the project is linked and checked ([02-ir.md](02-ir.md) FS-IR-83) with the new files. A kind whose files have an error diagnostic gets another attempt, with the diagnostics: from the second attempt on, when the kind's files exist, are schema-valid and their errors are diagnostics of the checks (not refusals of FS-WRITE-14), the reviser repairs them (label `ir.write.repair:<ir>:<hash8>:<attempt>`, FS-WRITE-24, recorded `by: revise`); otherwise the writer writes them again. Attempts are bounded by `limits.writerAttempts` (default 3); at the bound the flow waits for a person with a question naming the kind, the bound and the last diagnostics ([11-models.md](11-models.md) FS-MODEL-32); "try again" grants a new bound.

- **Source:** decision 0056 (repair by the reviser from the second attempt; files that do not parse go back to the writer); observed behaviour (ts-oracle-2 `src/core/spec/writer.ts`: `repairable`, `ir.write.repair:` label); CR-1 OQ-3; [11-models.md](11-models.md) FS-MODEL-32.
- **Acceptance:**
  - `fs_write_16_broken_domain_is_repaired`: *Given* a recorded domain answer whose machine is not total, and a reviser answer that adds the ignored pair, *when* the domain's turn runs, *then* the operations log holds `write` then `revise`, the file checks clean, and replay holds.
  - `fs_write_16_bound_waits_for_a_person`: *Given* `writerAttempts: 2` and two answers that fail the checks, *when* the domain's turn runs, *then* the flow exits 3 with a question naming `domain` and the last diagnostics, and no third call is made.

#### FS-WRITE-17 Drafts that rest on changed entries are rewritten; the others stay byte for byte

After a clarify link's merge and clean harmonise pass, a program marks for rewrite: every written kind with a draft element that cites, directly or by inheritance, an entry in the link's `changed` (read from the trace matrix, [02-ir.md](02-ir.md) FS-IR-85); every written kind named in the `affects` of an ask of the link that led to an added entry; and every later written kind whose drafts then fail their checks against the rewritten files. Marked kinds are written again in kind order, the call holding the current drafts and the changed entries; each changed file is recorded as one operation `by: write` from its current data. A file whose data is unchanged gets no operation. Unmarked drafts keep their bytes.

- **Source:** CR-1 §6 ("Drafts already written": marked through the trace matrix; recorded as operations; unaffected kinds byte for byte), §3 plan §3.11 ("drafts that cite a changed entry are rewritten"); Q-WRITE-4 (later kinds re-checked rather than always rewritten).
- **Acceptance:**
  - `fs_write_17_e03_rewrites_only_what_cites`: *Given* E03 with the domain, port and feature drafts written and a clarify link that changes A-6, *when* the rewrite runs, *then* only the port kind is called again, the domain and feature drafts keep their bytes, and the feature still checks.
  - `fs_write_17_unchanged_file_gets_no_operation`: *Given* a marked kind whose rewrite returns a file's data unchanged, *when* it is applied, *then* that file's operations log gains no line.

#### FS-WRITE-18 Assumptions are questions, never defaults

A writer, reviser or scenario writer may record in a file's `assumptions` only an unverified fact about the world (platform or documented behaviour) it cannot cite, never a behaviour the brief should say. Every assumption is a question to a person at G2 ([07-gates.md](07-gates.md)); none is taken by time, by default, or by a count of models.

- **Source:** decision 0160 (guesses go to a person); CR-1 §6 (the IR has no pending marker; there is no third path); [02-ir.md](02-ir.md) FS-IR-13 (`assumption`: approved or rejected at G2); principle FS-PRIN-07.
- **Acceptance:**
  - `fs_write_18_assumption_becomes_a_question`: *Given* a recorded port answer with one assumption about the platform's notification delivery, *when* G2 runs on the draft, *then* the flow waits with a question about it before any green-light packet.

#### FS-WRITE-19 Texts of new string keys

The feature call returns, for every string key it declares ([02-ir.md](02-ir.md) FS-IR-49), the text in every language of the project. A strings catalogue is a committed record the engine writes ([01-records.md](01-records.md)): for every declared key that has no row in the feature's catalogue, the step adds a row with the returned texts, creating the catalogue at the path its asset names when it does not exist, and records the catalogue's new hash in the asset ([02-ir.md](02-ir.md) FS-IR-80) in the same operation `by: write`. An existing row is never changed by this step; it changes only through a step of a flow that writes that key's texts again. No person is asked to write a row.

- **Source:** decision 0056 (the catalog goes with the feature call); [16-reference-app.md](16-reference-app.md) FS-APP-10; Q-WRITE-2 (the catalogue is a committed record the engine writes, SP-C, 2026-12-17).
- **Acceptance:**
  - `fs_write_19_new_key_rows_are_written`: *Given* E01's feature call declaring `dueIn` with English and Italian texts, and a catalogue without `dueIn`, *when* the feature's turn ends, *then* the catalogue has a `dueIn` row with both texts, the asset's hash is the catalogue's new hash, and no question waits.
  - `fs_write_19_existing_row_keeps_its_bytes`: *Given* a catalogue whose `close` row holds "Close" and "Chiudi", and a feature call that returns other texts for `close`, *when* the feature's turn ends, *then* the `close` row keeps its bytes.

#### FS-WRITE-20 Citations keep a snapshot

When a writer, reviser or repair cites documentation (an IR file's `citations`, [02-ir.md](02-ir.md) FS-IR-01), the cited excerpt with its URL, version and retrieval date is written to `.sherpa/sources/<hash12>.txt`, named by the hash of its bytes, and the citation's `snapshot` names it. A snapshot is never changed; a citation whose snapshot is missing or differs from its name is `write/snapshot`. The brief cites no documentation.

- **Source:** old docs `docs/ir-reference.md` (citation `snapshot`); [01-records.md](01-records.md) (`sources/`); Q-BRIEF-6 of [05-interview-brief.md](05-interview-brief.md).
- **Acceptance:**
  - `fs_write_20_snapshot_is_named_by_hash`: *Given* a recorded port answer with one citation, *when* it is applied, *then* `.sherpa/sources/` holds one file named by the first 12 hex digits of its bytes' hash, and the citation's `snapshot` names it.

### New-feature flows and versions

#### FS-WRITE-21 A new-feature flow writes beside the frozen files

In a new-feature flow the writer context also holds the app's files that the flow's changed entries reach. Its answer may hold `files` (new files only) and `edits`: `{ir, level: patch | minor | major, operations: [{at, op, value}]}` on files the app has, addressed by element path as the reviser's are (FS-WRITE-24). The writer reads the entries changed by every link of the flow. For an edit of a frozen file, the step opens its next version at that level (FS-WRITE-22) and applies the operations, recorded `by: write`. An edit of a file the app does not have is `write/unknown-file`. Scenarios of a frozen version stay locked ([02-ir.md](02-ir.md) FS-IR-52).

- **Source:** decision 0172 (the writer proposes beside the frozen files; new files and edits; the next version of each frozen file it edits); CR-1 §3 (CR-1.9: the delta writer reads every link of the flow); observed behaviour (ts-oracle-2 `src/core/spec/delta.ts`: an edit of a file the app does not have refused).
- **Acceptance:**
  - `fs_write_21_e03_new_feature_beside_frozen`: *Given* E03 on the committed Lend, *when* writing runs, *then* the new feature is a new file at 0.1.0, `lend.app` is at its next minor version with one operation from the frozen copy's data hash, and no frozen copy changed.

#### FS-WRITE-22 A version opens only as a step of a flow

A draft version of an IR file opens only as a step of a flow: the first write of a new file, an edit of a frozen file (FS-WRITE-21), or an intent on a frozen feature ([08-flows.md](08-flows.md)). The bump is the operation of [02-ir.md](02-ir.md) FS-IR-73 (`by: bump`) at the level the step names, and the level is checked by FS-IR-70. A major version opened by a step is shown as such in the green-light packet ([07-gates.md](07-gates.md)). No method opens a version outside a flow.

- **Source:** decision 0181; [00-principles.md](00-principles.md) Q-PRIN-2; [02-ir.md](02-ir.md) Q-IR-6; decision 0172 (the writer's edit opens a minor); Q-WRITE-3 (majors).
- **Acceptance:**
  - `fs_write_22_wrong_level_is_reported`: *Given* a new-feature flow whose writer edits `lend.domain` at level `minor` by adding a field to the provided `Loan`, *when* the draft is checked, *then* it reports `ir/version/minor`, and the writer's next attempt holds it.

### The reviser

#### FS-WRITE-23 What the reviser reads

A reviser call (`ir.revise:<ir>:<hash8>:<round>`, `hash8` of the draft's data hash) holds: the reviser's and the IR semantics' prompts; as data, the draft, the interfaces of the files it requires (as pinned, [02-ir.md](02-ir.md) FS-IR-66), the decision log's entries an author reads (FS-WRITE-02), the conventions, and the findings handed to it ([07-gates.md](07-gates.md)) with their evidence and, for a question a person answered "change", the answer. It never holds what FS-WRITE-02 forbids the writer.

- **Source:** decision 0048 (the reviser's inputs; never code, never `generated/` or `native/`); decision 0184 (a "change" answer goes to the reviser); [09-generation.md](09-generation.md) FS-GEN-38.
- **Acceptance:**
  - `fs_write_23_reviser_reads_the_answer`: *Given* E01's G2 question on LoanDetail answered with a change ("No: while it's saving, both buttons are off."), *when* the reviser's call is captured, *then* it holds the draft, the finding and that answer as data, and no data element under `generated/`.

#### FS-WRITE-24 The reviser's operations are addressed by element and apply all or none

A reviser answer's `operations` are `{file, op: replace | add | remove, at, value}`, where `at` is an element path ([02-ir.md](02-ir.md) Concepts) or a key with no ID by its name. A program resolves every `at` against the draft's data, turns the operations into one RFC 6902 patch and records it as one operation `by: revise` (FS-IR-74). If any operation names another file than the draft, a frozen file, or an `at` that resolves to nothing, or if the result is not schema-valid, every operation of the answer is refused, the draft is unchanged, and the refusal goes back to the reviser.

- **Source:** decision 0048 (operations addressed by element; all or none; recorded so the replay goes through them); plan §3.2 (RFC 6902 patches); [02-ir.md](02-ir.md) FS-IR-74.
- **Acceptance:**
  - `fs_write_24_one_bad_address_refuses_all`: *Given* a reviser answer with two operations, the second at `screens/LoanDetail/view/nodes/nowhere`, *when* it is applied, *then* neither is applied, the draft's bytes are unchanged, and no operation line is appended.
  - `fs_write_24_patch_replays`: *Given* an applied reviser answer, *when* replay runs, *then* it reports nothing.

#### FS-WRITE-25 Three answers per finding

For each finding it was handed, the reviser answers `patch` (its operations answer it), `reject` with a quote, or `needs-intent` with a question of two to four options, one proposed. A `reject` is accepted only when its quote is found character for character in the revised draft, the decision log or the conventions; otherwise the finding stays open and the refusal is reported. A `needs-intent` question is recorded (FS-WRITE-26), or routed to a clarify link when it is about the brief only (FS-WRITE-10); it may come from the first round.

- **Source:** decision 0048 (three exits; the quote check; `needs-intent` from the first round).
- **Acceptance:**
  - `fs_write_25_reject_without_quote_stays_open`: *Given* a finding on LoanDetail and a reviser `reject` quoting a sentence that is in no draft, log or convention, *when* it is applied, *then* the finding stays open and the refusal is reported.

#### FS-WRITE-26 The reviser's questions on a file

`.sherpa/questions/<ir>.yaml` holds the reviser's questions on that IR file: `{id: Q-<uuid>, title, question, options, proposed, about, finding?, flow, opened}`. A question is answered by a person's act ([08-flows.md](08-flows.md)), recorded in the decision log with `closes` naming it ([05-interview-brief.md](05-interview-brief.md) FS-BRIEF-44), optionally with a convention (FS-BRIEF-45); the reviser then runs again with the answer. Until it is answered, the flow waits; no time or default answers it.

- **Source:** old docs `docs/sherpa.md` §2.10 (the reviser's questions file, closed with an answer, conventions); decision 0048; principle FS-PRIN-07 (no answer by time, replacing `limits.questionDays`).
- **Acceptance:**
  - `fs_write_26_question_waits_and_answers_into_log`: *Given* a reviser question on `lend.loans`, *when* the clock moves a year and `flow next` runs, *then* it exits 3; *and when* a person answers it, *then* the decision log gains an entry closing it and the next step is the reviser's.

#### FS-WRITE-27 The reviser's rounds are bounded

The reviser's rounds on one draft between two passing Verify results are bounded by `limits.findingRounds` (default 3). At the bound the flow waits for a person with a question naming the draft, the bound and what still blocks ([11-models.md](11-models.md) FS-MODEL-32).

- **Source:** decision 0184 ("The reviser's attempts bound the loop: past them the flow waits for a person"); principle FS-PRIN-12 (acceptance `fs_prin_12_repair_bound_ends_in_a_question`).
- **Acceptance:**
  - `fs_write_27_reviser_bound_waits`: *Given* a reviser whose patches never make Verify pass, *when* three rounds have run, *then* the flow exits 3 with a question naming `findingRounds`, and no fourth reviser call is made.

### Scenarios

#### FS-WRITE-28 The scenario writer reads the vocabulary, never the behaviour

The scenario writer (`scenario.write:<ir>:<hash8>:<attempt>`) runs on each feature and composition the flow wrote or changed, after its kind's turn. Its context, built by program from an allowlist: the confirmed brief; the decision log's author entries; the conventions; the file's existing scenarios; the flow's intent, when it has one; and the file's vocabulary: IDs, titles and descriptions, types, parameters, states, events, fields and their types, view nodes with their text keys and the event an action sends, each screen's initial state, the catalog's source-language texts, and the types, states, events and operations of what it requires; for a composition, its features, entries, links, exits and wiring, and the composed features' screen vocabularies. A context holding a transition, guard, condition, assignment, effect, use-case step, invariant or expression, or a path under `generated/`, `native/` or `.sherpa/units/`, or a diff reader's output, is refused before the call (`scenario/context-refused`, exit 5).

- **Source:** decision 0055 (the role, the allowlist, the refusals before the call); [02-ir.md](02-ir.md) FS-IR-50 (only the scenario writer writes scenarios), FS-IR-86 (journeys of a composition).
- **Acceptance:**
  - `fs_write_28_vocabulary_has_no_guard`: *Given* `lend.loans` after writing, *when* the scenario writer's context is assembled, *then* it holds `LoanList`'s states and events and no key named `guard`, `transitions`, `steps` or `assign`.
  - `fs_write_28_guard_in_context_is_refused`: *Given* a decision whose text the allowlist passes but which quotes a transition's guard expression as a key, *when* the context is assembled, *then* it is refused with `scenario/context-refused`.

#### FS-WRITE-29 Scenarios are added as one operation and run

A scenario writer's answer is validated and turned into scenarios of the file by program. They are added as one operation `by: scenario`. A scenario whose ID the file already has is refused (`scenario/duplicate-id`) with the others of the answer, which goes back to the writer within `limits.writerAttempts`. Each added scenario is run ([04-semantics.md](04-semantics.md) FS-SEM-18); a failing one is not refused: it is reported (`ir/scenario/fails`) for Verify and the reviser. In a flow with an intent on a frozen feature, a new scenario that also passes on the frozen version is reported `scenario/not-discriminating` and is not added.

- **Source:** decision 0055 (one recorded operation; an existing ID refused; a failing scenario reported, not refused); old docs `docs/sherpa.md` §4.2 (a scenario of a modification must fail on the previous version, `scenario/not-discriminating`).
- **Acceptance:**
  - `fs_write_29_failing_scenario_is_kept_and_reported`: *Given* a recorded scenario for `lend.loans` that expects the wrong state after saving, *when* it is added, *then* it is in the draft, recorded `by: scenario`, and Verify reports `ir/scenario/fails` at it.
  - `fs_write_29_non_discriminating_is_not_added`: *Given* E04's intent on frozen `lend.loans` and a proposed scenario that also passes on 0.1.0, *when* it is applied, *then* it is reported `scenario/not-discriminating` and not added.

#### FS-WRITE-30 Proposed scenarios from surviving mutants are added only by the person's act

When a feature or composition draft's mutation report has survivors, the engine computes its proposed scenarios ([04-semantics.md](04-semantics.md) FS-SEM-49…56), with no model, and shows them grouped by file, most useful first, with the unkilled survivors. Nothing is added to the file until a person accepts a group, or part of it, in one act ([08-flows.md](08-flows.md)); the act may give each accepted proposal an ID and title, otherwise it keeps the generated ones; no model call names them. The accepted proposals are added as one operation `by: scenario` and then run like any scenario. Proposals not accepted leave the file unchanged.

- **Source:** [04-semantics.md](04-semantics.md) FS-SEM-49…56 (owner, 2026-12-16: the engine never adds a proposal by itself; a group is one act); Q-WRITE-6 (names).
- **Acceptance:**
  - `fs_write_30_proposals_wait_for_the_act`: *Given* `lend.loans` written without its "sooner" scenarios, *when* Verify runs, *then* the proposals are shown and the draft has no `proposed1`; *and when* the person accepts the group, *then* one operation `by: scenario` adds them and the survivors they kill are killed.

### Operations, the trace and slices

#### FS-WRITE-31 Who records which operation

Every change of a draft made by this file's steps is one recorded operation ([02-ir.md](02-ir.md) FS-IR-74) with `by`, the role, the resolved model, the run and the time: `write` (the writer, a rewrite, a new-feature edit), `revise` (the reviser, and its repairs of a writer's attempt), `scenario` (the scenario writer, accepted proposals), `bump` (a version opened by a step). A writer's attempt that is replaced is not removed: the next attempt is an operation from its data. Every draft replays (FS-IR-76).

- **Source:** decision 0047 (the operation log, replay); decision 0056 (repairs recorded as the reviser's); [02-ir.md](02-ir.md) deliberate difference 16.
- **Acceptance:**
  - `fs_write_31_e01_operations_by_role`: *Given* E01 at its green-light packet, *when* every operations log is read, *then* each line's `by` matches the step that wrote it, each names its role and model, and replay reports nothing.

#### FS-WRITE-32 A step's operations resume

An operation is appended before its file is written. When a step finds a draft whose data hash is the `from` of the last operation of its chain, it applies that operation and writes the file before anything else, so a stop between the two is finished, never lost or done twice. A step killed at any point (a call, a merge, an operation, a file write) and run again ends where the uninterrupted run ends, its accepted answers served from the cache.

- **Source:** decision 0182 (everything resumes); plan §3.10, §4.3; [02-ir.md](02-ir.md) FS-IR-74, FS-IR-75; principle FS-PRIN-14.
- **Acceptance:**
  - `fs_write_32_operation_without_file_is_finished`: *Given* E01 killed after the feature's operation line was appended and before its file was written, *when* `flow next` runs, *then* the file is written with the operation's `to` data and the chain holds the line once.
  - `fs_write_32_e01_writing_under_failpoints`: *Given* E01 from the pre-flight to the green-light packet, *when* it is killed at each failpoint and resumed, *then* every IR file, operations log, link and the brief equal the uninterrupted run's, and no call is counted twice.

#### FS-WRITE-33 The trace from brief to elements

The trace matrix ([02-ir.md](02-ir.md) FS-IR-85) is the only map from brief entries to elements that writing uses: rewrite marks read it (FS-WRITE-17), and every statement no draft element cites is listed for G2's coverage ([07-gates.md](07-gates.md)); an element may cite a statement of any kind (`R`, `G`, `X`, `N`, `A`, never `Q`, [02-ir.md](02-ir.md) FS-IR-13). Every element a writer, reviser or scenario writer adds must have an `origin` that resolves (FS-IR-13, FS-IR-14); an element that cites a brief entry cites it in an `origin`, never only in prose. When a flow reaches its green-light packet, the matrix for its drafts is written to `.sherpa/reports/trace-<flow>.json` (canonical JSON, [01-records.md](01-records.md) FS-REC-08).

- **Source:** follow-up S5-04 (a deterministic matrix: brief statement → elements → scenarios → units → tests); CR-1 §6 (the matrix is read, not rebuilt); plan §3.2 (`origin` read by the matrix); [01-records.md](01-records.md) (`reports/`: the trace matrix export); Q-WRITE-1 (every statement kind may be cited).
- **Acceptance:**
  - `fs_write_33_e01_matrix_export`: *Given* E01 at its green-light packet, *when* `.sherpa/reports/trace-<flow>.json` is read, *then* R-15 lists the `extend` transitions of `LoanLifecycle`, and a second run on an equal copy writes the same bytes.

#### FS-WRITE-34 Slices for judges are computed from committed inputs

The slice of an element ([11-models.md](11-models.md) FS-MODEL-19) is computed by program from the project snapshot and the brief: the element with its nested elements; the elements it references, transitively, as [02-ir.md](02-ir.md) resolves references, each with its own nested elements; and the brief entries, decisions and team rules its origin cites, directly or by inheritance, with their text. It is canonical JSON in path order, so equal inputs give equal bytes. It reads only committed records; a change outside it changes no byte of it.

- **Source:** [11-models.md](11-models.md) FS-MODEL-19 (judges read slices); follow-up S6-02 (keys on the element and its closure); S5-05 (committed inputs).
- **Acceptance:**
  - `fs_write_34_slice_ignores_unrelated_screen`: *Given* `lend.loans`, *when* the slice of `LoanDetail` is computed before and after a text of `AddLoan` changes, *then* the two slices are byte-identical.
  - `fs_write_34_slice_holds_cited_entries`: *Given* `lend.domain`'s `LoanLifecycle`, *when* its slice is computed, *then* it holds R-3, R-5 and R-15 with their statements.

#### FS-WRITE-35 Unchanged inputs make no writing call

A writing step whose inputs are unchanged since it last ran (the brief's hash, the files it reads, the conventions, the decisions, the prompts, the resolved model) makes no model call: every call is answered from the cache and every file keeps its bytes. On a clean clone, the drafts replay from their operations with no call.

- **Source:** principle FS-PRIN-05, FS-PRIN-06; decision 0047 (replay with no model).
- **Acceptance:**
  - `fs_write_35_rerun_writes_nothing`: *Given* E01 at its green-light packet, *when* the writing steps run again on a copy with a provider that refuses every call, *then* they succeed with no call and `git status` is clean.

## Deliberate differences

- **The writer can ask.** A pre-flight call asks before any draft exists, and a kind may answer with questions instead of files; asks become a clarify link of the brief, merged by program (FS-WRITE-03…07, FS-WRITE-15). Before: the writer could only write, and gaps became assumptions or G2 questions. Reason: CR-1 R5, §6.
- **Harmonise after every clarification,** with findings as questions and no cap on passes (FS-WRITE-08). Before: G1 ran once, before writing. Reason: CR-1 §6; the owner's answer on the harmonise gate.
- **The confirmation is carried** along clarify links a program verified, instead of a second confirmation (FS-WRITE-09). Reason: CR-1 R5 ("ready still holds").
- **Drafts are rewritten by kind when entries they cite change,** found through the trace matrix; later kinds are re-checked and rewritten only when they break (FS-WRITE-17). Before: no draft existed when the brief could change. Reason: CR-1 §6; Q-WRITE-4.
- **Typed answers.** The writer returns IR data as JSON, validated against the full schema and emitted canonically by the engine; operations are RFC 6902 patches on data, not whole-file byte writes (FS-WRITE-13). Before: the writer returned YAML text, recorded as a `write` of bytes. Reason: plan §3.2, T9.
- **The writer's label carries the brief's hash** (`ir.write:<brief>:<hash8>:<kind>:<attempt>`), so a kind asked again after a clarification is a new call. Reason: FS-MODEL-22; one label per question asked.
- **Questions about the brief from the reviser and judges go to the brief,** through a clarify link (FS-WRITE-10). Before: they went to `question.close` and the decision log. Reason: CR-1 §6.
- **No question waits for a deadline.** Reviser questions never expire, never take their default, and never park a subject (FS-WRITE-26). Before: `limits.questionDays` and `limits.changeWaitDays`. Reason: FS-PRIN-07.
- **Every model-only bound ends in a question** (writer attempts, reviser rounds, merge attempts) (FS-WRITE-16, FS-WRITE-27). Before: the writer's run stopped with a failure at the bound. Reason: CR-1 OQ-3, FS-MODEL-32.
- **A dangling operation is finished, not dropped** (FS-WRITE-32). Before: S1-00 dropped an operation whose file was not written. Reason: the operation is the step's whole intent and applying it is deterministic.
- **Proposed scenarios from survivors** are computed by the engine and added only through the person's act on a group (FS-WRITE-30). Reason: [04-semantics.md](04-semantics.md) FS-SEM-49…56 (owner, 2026-12-16).
- **The trace matrix is exported at the green-light packet** and is the only source of rewrite marks (FS-WRITE-33). Reason: S5-04.
- **Citation snapshots** live in `.sherpa/sources/` named by hash (FS-WRITE-20). Before: the folder existed and was barely used. Reason: Q-BRIEF-6.

## Decided questions

The owner accepted every recommendation below on 2026-12-17 (SP-C review); each is now part of the rules above.

- **Q-WRITE-1 May an IR element cite G-n, X-n and N-n?** [02-ir.md](02-ir.md) FS-IR-13's `brief` origin takes `R-n` or `A-n` only, yet guardrails become invariants and non-functional entries become `nonFunctional` elements, and G2's coverage asks about every statement. **Recommendation:** extend the `brief` variant to every statement ID (`R`, `G`, `X`, `N`, `A`), never `Q`; the trace matrix and rewrite marks then cover guardrails too (Lend's G-4 changes in E01). Blocks FS-WRITE-17's use of G-n entries and FS-WRITE-33's listing; changes FS-IR-13 and FS-IR-85. **Decided (2026-12-17):** as recommended. Applied to [02-ir.md](02-ir.md) FS-IR-13 and FS-IR-85, FS-WRITE-33, and [16-reference-app.md](16-reference-app.md) FS-APP-03.
- **Q-WRITE-2 Who writes the words of new string keys?** [16-reference-app.md](16-reference-app.md) makes the strings catalogue a file people own, which the engine never rewrites (FS-REC-03), while the old writer wrote it with the feature (0056). A person filling rows before G2 for every new key is friction a non-expert cannot always absorb. **Recommendation:** make the catalogue a committed record the engine writes: the feature call returns the texts in every project language, the engine adds rows for new keys and never changes an existing row except through a flow; correct 01's map and FS-APP-02. The alternative (a question listing the rows, FS-WRITE-19 as written) keeps the people-owned file. Blocks FS-WRITE-19. **Decided (2026-12-17):** as recommended. Applied to FS-WRITE-19, [01-records.md](01-records.md)'s map, [16-reference-app.md](16-reference-app.md) FS-APP-02 and [08-flows.md](08-flows.md) FS-FLOW-21.
- **Q-WRITE-3 May a step open a major version?** 0172 left majors to the person (`ir bump`), but bumps now happen only in flows (Q-IR-6). **Recommendation:** yes: the writer's edit names the level, FS-IR-70 checks it, and the green-light packet shows a major as breaking, so the person decides at the one approval. Blocks FS-WRITE-21, FS-WRITE-22. **Decided (2026-12-17):** as recommended.
- **Q-WRITE-4 Later kinds after a rewrite: rewrite, or re-check?** CR-1 §6 marks "the kinds after it that require it". In Lend every later kind requires the domain, so a change to one domain entry would rewrite everything. **Recommendation:** re-check later kinds and rewrite only those that break; unbroken drafts keep their bytes. Blocks FS-WRITE-17's last clause. **Decided (2026-12-17):** as recommended.
- **Q-WRITE-5 Pre-flight again on each new brief hash?** **Recommendation:** yes, until a pre-flight returns no ask after the filter: an answer can make something else ambiguous, and the filter drops what was already asked. It costs one call per clarification pass. Blocks FS-WRITE-03's last sentence. **Decided (2026-12-17):** as recommended.
- **Q-WRITE-6 Names of accepted proposed scenarios.** FS-SEM-52 says "a person or the scenario writer renames them when accepting". **Recommendation:** only the person, optionally, in the accept act; no model call, so accepting stays free and deterministic. Blocks FS-WRITE-30. **Decided (2026-12-17):** as recommended.
