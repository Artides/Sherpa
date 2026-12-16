# 04 Semantics: the reference interpreter and what it produces

## Purpose

The meaning of an IR file is what the engine's reference interpreter does with it: it runs domain lifecycles, use cases against scripted ports, screens with their view-state machines, and navigation, and it runs every scenario of a feature, recording what it computed after each step. From those runs the engine derives everything that later stages trust without recomputing: the scenario vectors, the random walks, the mutation score, the view trees, the stored oracles, the Markdown view and the data of sequence diagrams. This file defines each of them; every output is a pure function of its inputs, byte for byte.

## Concepts

- **IR concepts** (domain type, invariant, domain state machine and its subject field, port, port operation, protocol machine, optional port and its defaults, feature, use case and its steps `check`/`let`/`call`/`apply`/`return`, feature error, screen, parameter, view-state field, derived value, view-state machine, state, event, transition, guard, assignment, effect `run`/`navigate`, entry effect, view node, string catalog, navigation entry, route `push`/`back`, `onArrive`, scenario with `start`, `ports` answers and `send`/`expect` steps, composition): as defined in `02-ir.md`. Expressions, scopes, types and values: as defined in `03-expressions.md`.
- **Run**: one execution of a scenario or a walk by the interpreter. It ends **passed** or **failed** with exactly one **failure**: `{step, kind, element, span?}`, where `kind` is a `sem/…` ID of this file or an `expr/eval-…` ID of `03-expressions.md`, `element` is the path of the IR element where it happened, and `span` the expression's span when an expression produced it.
- **Instance**: an open screen: the screen, its parameter values, its current state and its view-state field values.
- **Stack**: the open instances, the first at the bottom. The **top** is the last.
- **Script**: a scenario's port answers, consumed in the order the calls happen, across all operations.
- **Record**: what the interpreter writes down after one step of a run (FS-SEM-20).
- **View tree**: the accessibility content of the screen on top: its visible nodes in reading order, with labels and enablement (FS-SEM-21).
- **Vectors**: the records of every scenario, the outcomes of every machine pair, the invariant samples and the contract cases of a file (FS-SEM-22 to FS-SEM-25).
- **Walk**: a synthetic scenario drawn from a seeded generator, stored with its records (FS-SEM-27 to FS-SEM-31).
- **Mutant**: one small change to a feature file; **killed** when the written scenarios notice it (FS-SEM-32 to FS-SEM-37).
- **Stored oracle**: the vectors file and, for a feature, the walks file of a frozen version, written once at freeze (FS-SEM-38 to FS-SEM-42).
- **Oracle version**: the semantic version of everything this file computes into a stored oracle.
- **Content hash**: as defined in `01-records.md` (SHA-256 over canonical JSON with a purpose tag).

## Rules

### General

#### FS-SEM-01 The interpreter is a pure function

Every output of this file (runs, records, vectors, walks, mutation reports, view trees, storyboards, Markdown views, sequence data) depends only on the project snapshot it is computed from, and for walks on the seed FS-SEM-27 derives from it. The interpreter never reads the clock, the environment, a random source other than that seed, a model or a tool, and it writes no file; the only writes are those FS-SEM-38 and FS-SEM-41 name. Computing any output twice from equal inputs gives equal bytes.

- **Source:** decision 0004 (the semantics is the interpreter); `CLAUDE.md` (Determinism); plan §4.2 (Semantics: "the interpreter is deterministic"); principle "reads write nothing" (plan §2.2, `00-principles.md`).
- **Acceptance:**
  - `fs_sem_01_outputs_are_repeatable`: *Given* the reference app's feature file, *when* its vectors, walks, mutation report, view trees, Markdown view and every scenario's sequence data are computed twice in separate processes, *then* each pair is byte-identical.
  - `fs_sem_01_reads_write_nothing`: *Given* a snapshot of the project folder, *when* every read output above is computed, *then* the folder is unchanged.

#### FS-SEM-02 A file is read with what it requires, and annotations change nothing

The interpreter reads a file together with the files it requires (as defined in `02-ir.md`), at the versions the link resolves. Annotations (profiles, marks, asset bindings), `handling`, non-functional requirements, discretion zones, hooks, `origin`, titles, descriptions and rationales never change a run, a record or a vector.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("Other files"); old docs `docs/sherpa.md` §3.6 ("interprete, scenari e vettori sono identici con e senza").
- **Acceptance:**
  - `fs_sem_02_annotations_do_not_change_outputs`: *Given* a feature and a copy whose routes carry a motion annotation and whose elements have other titles, *when* both sets of vector outputs (FS-SEM-26) are computed, *then* they are equal.

#### FS-SEM-03 Only checked files run; a run fails, it never crashes

The interpreter runs a file only when the file and the files it requires have no check error of `02-ir.md` or `03-expressions.md`; otherwise each scenario's result is "not run" and no vector is computed. On a checked file, every run ends passed or with one failure (Concepts), and the engine never aborts on IR content. Every failure is reported with its kind and element; tests assert kinds and elements, never message texts.

- **Source:** decision 0004; old docs `docs/sherpa.md` §3.8 (`scenario/fails`); "not run" new.
- **Acceptance:**
  - `fs_sem_03_unchecked_file_does_not_run`: *Given* a feature with an `expr/type-mismatch`, *when* its scenarios are requested, *then* every result is "not run" and no vector is computed.
  - `fs_sem_03_failures_are_located`: *Given* a scenario whose second step expects the wrong state, *when* it runs, *then* it fails with `sem/expect-state` at step 2 and the element path of that step.

### Domain lifecycles

#### FS-SEM-04 Choosing a transition

For a machine in state `s` receiving event `e`: when `s` is terminal, no transition is taken. Otherwise the **candidates** are the transitions whose `from` includes `s` and whose event is `e`, in the order they are written; the first whose guard is absent or evaluates to `true` is taken, and later candidates are not evaluated. A guard that evaluates to an error fails the run with that error. This choice is the same for domain machines and view-state machines.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` (view-state machine; "Domain state machine. Same choice of transition"); decision 0007 (document order; a terminal state ignores every event).
- **Acceptance:**
  - `fs_sem_04_first_true_guard_wins`: *Given* two transitions from `lent` on `return`, the first guarded `loan.overdue` and the second unguarded, *when* `return` is applied to a loan that is not overdue, *then* the second is taken and the first guard was evaluated once.
  - `fs_sem_04_terminal_takes_nothing`: *Given* a loan in the terminal state `closed`, *when* any event is applied, *then* no transition is taken.

#### FS-SEM-05 `apply` changes only the subject field

A use case's `apply` step evaluates its value, chooses a transition of the named domain machine for the value's subject field state (FS-SEM-04) and binds, under its result name, a copy of the value whose subject field is the transition's target and whose other fields are unchanged. When no transition is taken (terminal state, no candidate, every guard false), the use case ends with the step's `else` error. A pair listed as ignored on a domain machine only documents; it behaves as "no transition". `apply` checks no invariant.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("Types, invariants and machines"; "Use case"); `prompts/probe-reading.md` via old docs `docs/sherpa.md` §3.7 (ignored pairs on a domain machine only document).
- **Acceptance:**
  - `fs_sem_05_apply_sets_state_only`: *Given* a loan in `draft` and a transition `draft --lend--> lent`, *when* `apply lend` runs, *then* the bound value equals the loan with `status: "lent"` and every other field unchanged.
  - `fs_sem_05_no_transition_ends_with_else`: *Given* a loan in `draft` and no transition on `return` from `draft`, *when* `apply return` with `else: NotLent` runs, *then* the use case ends with `NotLent`.

#### FS-SEM-06 Invariants are checked only by `check` with a type

A `check` step with a value and a type evaluates the value and then the invariants of that named type, in the order they are written; the use case ends with the step's `else` error at the first invariant that is `false`. Only the named type's own invariants are evaluated (not those of the types of its fields). An invariant that evaluates to an error fails the run with that error. Constructing a value, assigning it, receiving it from a port and `apply` never check invariants.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("An invariant of a type is checked in one place only"); observed behaviour: `invariantsHold` in `src/core/interpreter/run.ts` at `ts-oracle-2` (own invariants only, in order).
- **Acceptance:**
  - `fs_sem_06_first_broken_invariant_ends`: *Given* `Loan` with invariants `titleNotBlank` then `titleLength`, *when* `check` runs on a loan with an empty title, *then* the use case ends with the step's `else` error.
  - `fs_sem_06_port_answer_is_not_checked`: *Given* a port answer that breaks an invariant of its type, *when* the call step runs, *then* the use case continues.

### Use cases

#### FS-SEM-07 Starting a use case

A use case runs with a value for each declared input and no other; each value has its input's type. Its preconditions are evaluated in order; a precondition that is `false` fails the run with `sem/precondition` (the caller broke its promise: the scenario, not the use case, is wrong). Inputs that are missing or extra fail the run with `sem/arguments`.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("Preconditions … a promise of the caller"); observed behaviour: `runUseCase` in `src/core/interpreter/run.ts` at `ts-oracle-2` failed the scenario on a false precondition.
- **Acceptance:**
  - `fs_sem_07_false_precondition_fails_the_run`: *Given* a use case with the precondition `size(title) > 0`, *when* a screen runs it with an empty title, *then* the run fails with `sem/precondition` at that precondition.

#### FS-SEM-08 Steps run in order

Steps run in the order written, each seeing the inputs and the earlier bindings (`03-expressions.md` FS-EXPR-29):

- `let` binds its name to the value of its expression.
- `check` with a condition ends the use case with `else` when the condition is `false`; with a value and a type, FS-SEM-06.
- `call`: FS-SEM-09.
- `apply`: FS-SEM-05.
- `return` evaluates its value, then the postconditions in order with the inputs as they were given and `result`; a postcondition that is `false` fails the run with `sem/postcondition`; otherwise the use case ends with the value.

A use case that reaches its last step without `return` fails the run with `sem/no-return`. A use case that ends with an error it does not declare fails the run with `sem/undeclared-error`. Nothing is retried.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("Use case"); observed behaviour: `runUseCase` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_08_false_check_ends_with_else`: *Given* `check: {expr: size(title) <= 120, else: TitleTooLong}`, *when* it runs with a 121-scalar title, *then* the use case ends with `TitleTooLong`.
  - `fs_sem_08_postcondition_is_a_promise`: *Given* a postcondition `result.title == title` and a `return` that changes the title, *when* it runs, *then* the run fails with `sem/postcondition`.

#### FS-SEM-09 Calling a port against the script

A `call` step evaluates its arguments and then, in this order:

1. evaluates the operation's preconditions; a `false` one fails the run with `sem/port-precondition`;
2. takes the next answer of the script; none left fails with `sem/answer-missing`; an answer for another operation fails with `sem/answer-mismatch`;
3. evaluates the answer's conditions on the call; a `false` one fails with `sem/answer-condition`;
4. for an answer that fails with a port error: the error must be one the operation declares and the step maps (else `sem/answer-contract`); the use case ends with the mapped feature error;
5. for an answer that returns: the value (a constant) must satisfy the operation's postconditions with the arguments and `result` (else `sem/answer-contract`); the value is bound under the step's result name.

The call, its arguments and its outcome are added to the step's record (FS-SEM-20). A timeout is the port's business: the interpreter knows only answers.

- **Source:** decision 0004 (scripted ports: "A call with no answer left fails the scenario"); `docs/rewrite/inputs/prompts/ir-semantics.md` ("`call` … Nothing is retried. A timeout is the port's business"); observed behaviour: `callPort` in `src/core/interpreter/run.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_09_answers_follow_call_order`: *Given* answers for `store.list` then `store.save`, *when* the use case calls `store.save` first, *then* the run fails with `sem/answer-mismatch`.
  - `fs_sem_09_port_error_is_mapped`: *Given* an answer `fails: Unavailable` and the mapping `Unavailable: StorageFailed`, *when* the call runs, *then* the use case ends with `StorageFailed`.
  - `fs_sem_09_answer_must_keep_the_contract`: *Given* the postcondition `result.id != ""` and an answer whose `id` is empty, *when* the call runs, *then* the run fails with `sem/answer-contract`.

#### FS-SEM-10 A port's protocol machine is followed

During one run, each port the feature requires is one instance of its protocol machine, starting in the machine's initial state. A call of operation `o` in state `s` takes the transition of `o` from `s` (FS-SEM-04) when the call returns a value and leaves the state unchanged when it fails; when no transition leaves `s` on `o` (terminal, ignored or absent), the run fails with `sem/port-protocol` before the answer is taken.

- **Source:** new (old docs `docs/sherpa.md` §3.3: "una transizione dice in quali stati un'operazione si può chiamare"; the old interpreter did not follow it). Q-SEM-1.
- **Acceptance:**
  - `fs_sem_10_call_in_wrong_state_fails`: *Given* a port whose machine allows `save` only after `open`, *when* a use case calls `save` first, *then* the run fails with `sem/port-protocol`.

### Screens

#### FS-SEM-11 Opening a screen

Opening screen `S` with parameter values: every declared parameter must be given and no other (else `sem/arguments`); each view-state field takes its initial value computed from the parameters, in the order the fields are written; the instance's state is the machine's initial state; the instance is pushed on the stack; then the entry effects of the initial state run (FS-SEM-14).

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("Opening a screen"); observed behaviour: `open` in `src/core/interpreter/run.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_11_open_runs_entry_effects`: *Given* `LoanList` whose initial state `loading` has the entry effect `run listLoans`, *when* the screen is opened, *then* `listLoans` runs before anything else happens.
  - `fs_sem_11_missing_parameter`: *Given* `LoanEdit` with parameter `loan`, *when* it is opened without it, *then* the run fails with `sem/arguments`.

#### FS-SEM-12 Derived values are computed when read

A derived value is computed from the instance's state, parameters and fields every time it is read; it is never stored or assigned.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("Derived values are recomputed … whenever they are read").
- **Acceptance:**
  - `fs_sem_12_derived_follows_fields`: *Given* a derived `isEmpty: size(loans) == 0`, *when* a transition assigns a non-empty `loans`, *then* the next record shows `isEmpty: false`.

#### FS-SEM-13 Handling an event

Sending event `e` with arguments to an instance:

1. every declared parameter of `e` must be given and no other (else `sem/arguments`);
2. in a terminal state, nothing happens;
3. the transition is chosen (FS-SEM-04); when there is no candidate, the pair must be listed as ignored and nothing happens (otherwise the run fails with `sem/unhandled`); when every guard is false, nothing happens;
4. with a transition: every assignment value and every effect argument is computed from the values before the transition (state, parameters, fields, derived values, event parameters); then the fields are assigned, the state becomes the target, and the effects run in order: first the transition's, then, only if the state changed, the entry effects of the new state.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("State machine of a screen"); decision 0007.
- **Acceptance:**
  - `fs_sem_13_values_before_are_used`: *Given* a transition assigning `count: count + 1` and running `save` with `n: count`, *when* it is taken with `count = 1`, *then* `save` receives `n = 1` and the field becomes `2`.
  - `fs_sem_13_entry_effects_only_on_change`: *Given* a self-transition on `loaded` and an entry effect on `loaded`, *when* the self-transition is taken, *then* the entry effect does not run.
  - `fs_sem_13_ignored_pair_does_nothing`: *Given* `archiveTapped` ignored in `loading`, *when* it is sent in `loading`, *then* the record is equal to the one before except its action.

#### FS-SEM-14 Effects run to completion

A `run` effect runs its use case to its end; then it sends `onSuccess` with the parameter `result` (the use case's value), or `onFailure` with the parameter `error` (the feature error's ID as a string), to the instance whose transition or entry asked for it, when the effect names that event. All of this happens inside the handling of the event that caused it: an event is handled to its end, including every event it causes, before the next step of the scenario. A `navigate` effect follows its route (FS-SEM-16, FS-SEM-17). An `exit` effect computes its arguments and is recorded (FS-SEM-20, `exits`); in a feature's own run it changes no screen, and in a journey it follows the composition's link (FS-SEM-59). More than 1,000 events handled in one run fail it with `sem/no-settle`.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("`run` runs a use case to its end … an event is handled to its end"); decision 0007 (machines are pure; results come back as events); observed behaviour: `MAX_DISPATCHES = 1000` in `src/core/interpreter/run.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_14_result_returns_as_event`: *Given* `run listLoans` with `onSuccess: loansLoaded` and an answer of two loans, *when* the screen opens, *then* the first record shows the state reached through `loansLoaded` and the two loans.
  - `fs_sem_14_loop_is_stopped`: *Given* two states whose entry effects send each other's events forever, *when* the screen opens, *then* the run fails with `sem/no-settle`.

#### FS-SEM-15 Visibility and enablement

A node without a visibility condition is visible when its parent is; a node with one is visible when its parent is and the condition is `true`. A child of a list node is evaluated once per item, with the list's item variable bound to that item; such a node is visible for an item when its condition holds for that item. A node is enabled when it is visible and its enablement condition is absent or `true`. An error while evaluating either condition fails the run.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("View"); decision 0003.
- **Acceptance:**
  - `fs_sem_15_child_of_hidden_is_hidden`: *Given* a group hidden by its condition and a child without one, *when* the tree is computed, *then* neither appears.
  - `fs_sem_15_list_child_per_item`: *Given* a list of three loans and a child visible only for lent loans, two of them lent, *when* the tree is computed, *then* the child appears twice, with the keys of those two loans.

### Navigation

#### FS-SEM-16 `push` and `modal` open a screen on top

A `push` or `modal` route (as defined in `02-ir.md`; for the interpreter the two differ only in name) opens its target screen on top of the stack with the route's parameter values, computed when the effect was resolved (FS-SEM-13), and runs the target's entry effects (FS-SEM-11).

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("`navigate` with a `push` route").
- **Acceptance:**
  - `fs_sem_16_push_opens_target`: *Given* `LoanList` and a transition navigating `openLoan` (push to `LoanEdit` with `loan: loan`), *when* it is taken, *then* the stack is `[LoanList, LoanEdit]` and `LoanEdit`'s parameter is the tapped loan.

#### FS-SEM-17 `back` closes the top screen

A `back` route closes the instance that asked for it, which must be on top (else `sem/back-not-top`). Then, if a screen is below, it must be the route's target (else `sem/back-target`), and the route's `onArrive` event, if any, is sent to it with its arguments. When no screen is below, the stack is left empty: the feature has ended. Nothing else moves the stack; a system back gesture is not a route.

- **Source:** `docs/rewrite/inputs/prompts/ir-semantics.md` ("With a `back` route … the feature has ended"); observed behaviour: `perform` in `src/core/interpreter/run.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_17_back_sends_on_arrive`: *Given* `LoanEdit` over `LoanList` and a back route with `onArrive: loanSaved`, *when* it is followed, *then* the stack is `[LoanList]` and `LoanList` handled `loanSaved`.
  - `fs_sem_17_back_from_root_ends_feature`: *Given* one screen and a back route from it, *when* it is followed, *then* the stack is empty.

### Scenarios

#### FS-SEM-18 Running a scenario

A scenario runs on a fresh interpreter: an empty stack, its script as the port answers, every port's protocol machine in its initial state. It starts at a navigation entry (that entry's screen with the entry's parameters) or at a screen with the scenario's start parameters (FS-SEM-11), and records step 0. Then each step runs in order and records step `i + 1` for the `i`-th step:

- `send`: the arguments (constants) are computed, and the event is handled by the top instance (FS-SEM-13). With an empty stack the run fails with `sem/no-screen`.
- `expect`: the record is made, then compared in this order: the screen on top (`sem/expect-screen`), its state (`sem/expect-state`), each condition in order (`sem/expect-condition` when `false`), each node said to be visible (`sem/expect-visible` when it is not in the view tree), each node said to be hidden (`sem/expect-hidden` when it is). An empty stack fails `sem/expect-screen`.

After the last step, an answer of the script that was never used fails the run with `sem/answer-unused`. The records of a failed run are those of the steps before the failing one.

- **Source:** decision 0013 (scenarios start at an entry or at any screen); decision 0004 ("an answer never used" fails the scenario); `docs/rewrite/inputs/prompts/ir-semantics.md` ("Ports"); observed behaviour: `Interpreter.run` in `src/core/interpreter/run.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_18_unused_answer_fails`: *Given* a scenario with two answers of which only one is used, *when* it runs, *then* it fails with `sem/answer-unused` after its last step.
  - `fs_sem_18_hidden_node_check`: *Given* an `expect` saying `addLoan` is hidden while it is in the view tree, *when* the step runs, *then* the run fails with `sem/expect-hidden`.
  - `fs_sem_18_failed_run_keeps_earlier_records`: *Given* a scenario that fails at its third step, *when* it runs, *then* the result holds the records of steps 0 to 2.

#### FS-SEM-19 Every scenario must pass

A feature file whose scenarios do not all pass has the diagnostic `ir/scenario/fails` on each failing scenario, carrying the failure (step, kind, element, span). Such a file has no vectors and cannot be frozen (as defined in `07-gates.md`).

- **Source:** old docs `docs/sherpa.md` §3.8 (`scenario/fails`); observed behaviour: `buildVectors` at `ts-oracle-2` refused to compute vectors when a scenario failed.
- **Acceptance:**
  - `fs_sem_19_failing_scenario_blocks_vectors`: *Given* a feature with one failing scenario, *when* its vectors are requested, *then* `ir/scenario/fails` is reported on that scenario and no vectors are produced.

### Records and vectors

#### FS-SEM-20 What a record holds

After each step the interpreter records, from the state at the end of the step:

| Member | Content |
|---|---|
| `step` | the step's number (0 for the start) |
| `action` | `start` with the screen and parameter values; `send` with the event and argument values; or `expect` |
| `stack` | the screen IDs of the stack, bottom first |
| `screen`, `state` | the top screen and its state (absent with an empty stack) |
| `viewState` | the top instance's field values, by field |
| `derived` | the top instance's derived values, by name |
| `view` | the view tree of the top screen (FS-SEM-21) |
| `calls` | every port call made during the step, in order: the operation (`alias.operation`), the argument values, and `returns` with the value or `fails` with the port error |
| `exits` | every exit taken during the step, in order: the exit's ID and its argument values; absent when none was |

Values are written in their wire form (`03-expressions.md` FS-EXPR-09), and the stored files in the member order of `01-records.md` FS-REC-08; a value that cannot be written fails the run with the error of FS-EXPR-39.

- **Source:** decision 0013 (records: screen, state, view-state, visible nodes, port calls); old docs `docs/sherpa.md` §2.4 (vector extract); the view tree in the record is new (Q-SEM-5).
- **Acceptance:**
  - `fs_sem_20_record_members`: *Given* the reference app's scenario that lists two loans, *when* it runs, *then* its step-0 record has every member of the table with the two loans in `viewState` and one `calls` entry for the list operation.

#### FS-SEM-21 The view tree of a screen

The view tree of an instance lists its visible nodes (FS-SEM-15) in reading order (the order the view writes them, depth first). Each entry has:

- `id`, and `item` for an entry under a list: the item's key as text (a string as it is, an enum value's ID, an `int` in its wire form);
- `kind`, and `role` for an action;
- `label`: the accessibility label's text when the node has one; otherwise its text (not for lists and groups); otherwise, for a text node with a value, the value as text (a string as it is, an enum value's ID, any other value in its wire form). Texts are the string catalog's texts in the feature's source language, with each `{name}` placeholder replaced by its argument's value; a key missing from the catalog fails the run with `sem/text-missing`;
- `enabled`, for actions and inputs (FS-SEM-15);
- `children`: the entries of its visible children; for a list, for each item in the list's order, the entries of that item's visible children.

- **Source:** decision 0100 (the expected accessibility tree: visible nodes in reading order, one entry per item with its key, kind and role, label from the accessibility label or the text in the source language with arguments filled in, `enabled` for actions and inputs); nested `children` and `sem/text-missing` new.
- **Acceptance:**
  - `fs_sem_21_label_prefers_accessibility`: *Given* an action with text `add` ("Add") and accessibility label `addLoan` ("Add a loan"), *when* the tree is computed, *then* its label is "Add a loan".
  - `fs_sem_21_placeholders_are_filled`: *Given* the catalog text "{count} items" and the argument `count: string(size(loans))` with two loans, *when* the tree is computed, *then* the label is "2 items".
  - `fs_sem_21_list_items_keep_order`: *Given* a list of loans `l2`, `l1` in that order, *when* the tree is computed, *then* the list's children carry the items `l2` then `l1`.

#### FS-SEM-22 Machine vectors

For a domain file, each domain machine, and for a port file, its protocol machine, the vectors list every pair of state and event, states and events in the order written: the machine, the state, the event, and the outcomes: the candidate transitions in order, each with its ID, its guard's text (when it has one) and its target. The outcomes are empty when the state is terminal or the pair is ignored.

- **Source:** decision 0013 ("A domain or port IR gets vectors of its machines: every (state, event) pair and its outcomes"); observed behaviour: `machineVectors` in `src/core/interpreter/vectors.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_22_every_pair_is_listed`: *Given* a machine with 3 states (one terminal) and 2 events, *when* its vectors are computed, *then* there are 6 entries, the 2 of the terminal state with no outcome.

#### FS-SEM-23 Candidate values of a type

Where this file needs values of a type to try, it takes them in this order, with duplicates removed (the first kept):

| Type | Candidates |
|---|---|
| `string` | `"Sample"`, `""`, `" "`, `" "`, `"a"`, then for each bound `n` (1 ≤ `n` ≤ 100,000): `"a"` repeated `n` and `n + 1` times, `"😀"` repeated `n` times |
| `int` | `1`, `0`, `-1`, then for each bound `n`: `n − 1`, `n`, `n + 1` |
| `double` | `1.5`, `0.0`, `-1.5` |
| `bool` | `true`, `false` |
| `bytes` | base64 `AQID`, empty, then for each bound `n` (1 ≤ `n` ≤ 100,000): `n` and `n + 1` bytes of `a` |
| `timestamp` | `2026-01-02T03:04:05Z`, `1970-01-01T00:00:00Z`, `2026-01-02T03:04:05.250Z`, then each instant literal and the instants one millisecond before and after it |
| `duration` | `90s`, `0s`, `-1s`, `0.25s`, then each duration literal and the durations one millisecond shorter and longer |
| enum | its values, in order |
| `list<T>` | `[]`, then a list of `T`'s first candidate |
| `map<K, V>` | `{}` |
| `optional<T>` | none, then `T`'s first candidate |
| entity or value | its sample (FS-SEM-24), when it has one |
| `unit` | `null` |

The **bounds** are the integer literals (by magnitude) written in the expressions the rule names, in ascending order; the **instant** and **duration literals** are the string arguments of `timestamp(…)` and `duration(…)` calls written there. With no expressions named, there are no bounds and no literals.

- **Source:** observed behaviour: `candidates` and `boundaries` in `src/core/interpreter/samples.ts` at `ts-oracle-2`; decision 0042 ("a millisecond to either side"); literals taken from the parsed expression instead of a text search (new); optional new.
- **Acceptance:**
  - `fs_sem_23_bounds_from_invariants`: *Given* `Loan` with the invariant `size(loan.title) <= 120`, *when* the candidates of `title` are computed, *then* they include strings of 120 and 121 `a`s and 120 emoji, after the five plain strings.
  - `fs_sem_23_literals_inside_strings_are_not_bounds`: *Given* an invariant `loan.code != "42"`, *when* bounds are computed, *then* 42 is not a bound.

#### FS-SEM-24 Samples and invariant vectors

For each entity and value type a file declares, its **sample** is the first combination of its fields' candidates (bounds and literals from the type's invariants) that breaks none of its invariants; combinations are taken with the first field varying slowest and the last fastest, up to 5,000 combinations. A type with no such combination within 5,000 has no sample and the file gets `sem/no-sample` on the type. The vectors of the file hold every sample and, for each type with invariants, the **invariant vectors**: the sample with "breaks none", then, for each field in order and each of its candidates that differs from the sample's value, the sample with that one field replaced and the ID of the first invariant (in written order) it breaks, or none.

- **Source:** observed behaviour: `baseOf` and `invariantVectors` in `src/core/interpreter/samples.ts` at `ts-oracle-2` (`MAX_TRIES = 5000`); old docs `docs/sherpa.md` §2.4.
- **Acceptance:**
  - `fs_sem_24_sample_breaks_nothing`: *Given* `Loan` with `titleNotBlank` and `titleLength`, *when* its sample is computed, *then* its title is `"Sample"`.
  - `fs_sem_24_one_field_variants`: *Given* the same type, *when* its invariant vectors are computed, *then* the variant with title `""` breaks `titleNotBlank` and the variant with 121 `a`s breaks `titleLength`.
  - `fs_sem_24_unsatisfiable_type`: *Given* a type whose invariants are `x > 0` and `x < 0`, *when* samples are computed, *then* `sem/no-sample` is reported on the type.

#### FS-SEM-25 Contract cases of a port

For each operation of a port file, the **contract cases** are calls whose arguments satisfy its preconditions. Arguments are combinations of each input's candidates (bounds and literals from the operation's pre- and postconditions); an input of an entity or value type takes the valid combinations of its fields' candidates, strings longer than 200 scalar values left out, at most 500. Combinations are walked as in FS-SEM-24; one is kept when it satisfies the preconditions and, except for the first kept, brings at least one input value (or input field value) not already tried. Kept calls are cases `<operation>-1`, `<operation>-2`, …; when the port has more than one operation, a last case `in-order` calls the first case of each operation in order. An operation with no kept call gets `sem/no-contract-case`. For an optional port, each operation's default answer must conform to the output type and satisfy the postconditions on every case of that operation (else `ir/port/optional-default`, as defined in `02-ir.md`).

- **Source:** observed behaviour: `contractCases` in `src/core/interpreter/samples.ts` and `src/core/interpreter/defaults.ts` at `ts-oracle-2`; decision 0102 (the default is checked against the contract cases).
- **Acceptance:**
  - `fs_sem_25_cases_meet_preconditions`: *Given* `save` with the precondition `loan.status != "draft"`, *when* its cases are computed, *then* no case passes a draft loan and at least one case exists.
  - `fs_sem_25_default_breaks_postcondition`: *Given* an optional port whose `lookup` default returns `""` and whose postcondition is `result != ""`, *when* the defaults are checked, *then* `ir/port/optional-default` is reported.

#### FS-SEM-26 Two versions behave the same when their vector outputs are equal

The **vector outputs** of a file are its scenarios' records, its machine vectors, its invariant vectors and its contract cases; the header of the vectors (oracle version, IR, version, hash) and the samples are not part of them. A version claims to change no behaviour (a patch, as defined in `02-ir.md`) only when its vector outputs equal those of the frozen version before it.

- **Source:** decision 0016 ("patch: the vectors of the new version must equal those of the frozen one"); observed behaviour: `vectorOutputs` in `src/core/interpreter/vectors.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_26_title_change_keeps_outputs`: *Given* a frozen feature and a draft that changes only an element's description, *when* both vector outputs are computed, *then* they are equal.
  - `fs_sem_26_guard_change_changes_outputs`: *Given* a draft that negates a guard a scenario reaches, *when* both vector outputs are computed, *then* they differ.

### Walks

#### FS-SEM-27 The seed of a file's walks

The walk seed of a feature file is its content hash with the purpose `walk-seed/1`, computed over the file's data without its `version`, its freeze record and its scenarios' locks. A new version that changes no element keeps its walks; any change to an element gives other walks.

- **Source:** decision 0050 (seed "derived from the hash of the IR's content without its version and its freeze record", against D3); observed behaviour: `walkSeed` in `src/core/interpreter/walks.ts` at `ts-oracle-2`; the purpose tag (plan §3.8) and leaving out locks are new.
- **Acceptance:**
  - `fs_sem_27_version_does_not_move_seed`: *Given* a frozen feature and its next version with no element changed, *when* both seeds are computed, *then* they are equal.
  - `fs_sem_27_element_change_moves_seed`: *Given* a draft that changes one guard, *when* the seed is computed, *then* it differs from the frozen version's.

#### FS-SEM-28 The random generator

Walk `i` (counting from 0) draws from SplitMix64 (the algorithm of decision 0190) whose state starts at the first 8 bytes, read big-endian, of SHA-256 of the UTF-8 text `<seed>:<i>`. `below(n)` is the next value modulo `n`; "with probability `p` in `q`" is `below(q) < p`; "pick from a list" is the item at `below(length)`. Draws happen exactly in the order the rules FS-SEM-29 and FS-SEM-30 make them, so a walk depends only on the seed, `i` and the file.

- **Source:** decision 0190 (SplitMix64 and its reference values); decision 0050 (a seeded generator); integer-only draws new.
- **Acceptance:**
  - `fs_sem_28_reference_values`: *Given* SplitMix64 started at 1234567, *when* three values are drawn, *then* they are 6457827717110365317, 3203168211198807973, 9817491932198370423.
  - `fs_sem_28_walk_is_reproducible`: *Given* a feature, *when* walk 5 is generated twice, *then* the two walks are equal.

#### FS-SEM-29 Generating one walk

A walk is built as follows:

1. Its length `L` is `1 + below(12)`.
2. Its start: when the feature has entries and either `below(10) < 6` or it has no screens, a picked entry; otherwise a picked screen, with each parameter, in order, a value picked from its choices (FS-SEM-30) with nothing seen.
3. The start is run with port answers drawn (FS-SEM-30). A failed start drops the walk.
4. Up to `L` times: stop when the stack is empty or the top state is terminal. The **person's events** of the top screen are its events that no effect (`onSuccess`, `onFailure`) and no route (`onArrive`) sends. Of these, the **handled** have a transition from the top state and the **ignored** are listed as ignored there. Up to 6 tries: the pool is the handled when there are some and either `below(100) < 85` or there are no ignored, otherwise the ignored (an empty pool ends the tries); an event is picked from it, with each parameter a value picked from its choices, seeing the values of the last record; the walk with this step added is run again from its start with the answers so far and new answers drawn; a run that passes keeps the step and its new answers. A step no try could add ends the walk.
5. The walk, with its script complete, is run once more with no drawing; if that run fails, the walk is dropped. Otherwise the walk is its start, steps, answers and the records of that last run.

- **Source:** decision 0050 (start, up to 12 events, person's events, mostly handled ones, "up to six tries a step", walks the interpreter refuses at start are dropped); observed behaviour: `Generator.walk` in `src/core/interpreter/walks.ts` at `ts-oracle-2` (`0.6`, `0.85`, the re-run from the start).
- **Acceptance:**
  - `fs_sem_29_walk_only_sends_person_events`: *Given* a screen with events `retryTapped` (sent by a node) and `loansLoaded` (sent by an effect), *when* 30 walks are generated, *then* no step sends `loansLoaded`.
  - `fs_sem_29_stored_walk_replays`: *Given* a generated walk, *when* it is run as an ordinary scenario, *then* it passes and its records equal the stored ones.

#### FS-SEM-30 Values and answers drawn in a walk

The **choices** for a value of type `T`, given the values seen, are: the seen values of type `T`, in the order seen; then, for `T = list<U>`, four lists of 0, 1, 2 and 3 items, each item picked from `U`'s plain values followed by the seen values of type `U`; then `T`'s plain values. The **plain values** of an entity or value type are its sample and each valid one-field variant of it (FS-SEM-24, strings longer than 200 scalar values left out); of any other type, its candidates (FS-SEM-23) with no bounds. The **values seen** after a record are every value nested in its view-state, derived values and call results, depth first in wire order.

A call with no answer left in the script gets a drawn one: when the operation declares errors and `below(4) = 0`, a failure with a picked error; otherwise the options are, for an output `list<U>`, eight lists (list `k` from 0 to 7 holds `1 + k mod 3` items, each picked from those of `U`'s choices whose one-item list is a valid answer), followed by the output's choices; each option, in order, gets a draw as its key; the first option in ascending key order (ties kept in order) that conforms to the output and satisfies the postconditions is the answer. No such option leaves the call without an answer (`sem/answer-missing`). A drawn answer is stored as a constant (`03-expressions.md` FS-EXPR-14).

- **Source:** decision 0050 ("a declared error one time in four, otherwise a value of the output type that the postconditions accept (lists are built from items a one-item answer may hold)"); observed behaviour: `choices` and `drawer` in `src/core/interpreter/walks.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_30_drawn_answers_keep_the_contract`: *Given* a port whose `list` postcondition requires every item to be saved, *when* 30 walks are generated, *then* every drawn answer of `list` satisfies it.
  - `fs_sem_30_events_reuse_shown_values`: *Given* a list screen whose `loanTapped` takes a `Loan`, *when* walks are generated, *then* at least one walk sends `loanTapped` with a loan shown in the preceding record.

#### FS-SEM-31 The walks of a feature

A feature's walks are generated for `i` = 0, 1, … until 30 walks are kept or 300 indexes are tried. A walk is kept when it is not dropped and its records differ from those of every walk kept before. Kept walks are named `walk01` … `walk30` and titled "Random walk 1" … in the order kept, and each keeps its index. The walks file holds the oracle version, the IR, its version and content hash, the seed, the number of indexes tried and of walks dropped (failed or repeated), and the walks. Fewer than 30 walks after 300 indexes is not an error; the file says how many. A domain, port or composition file has no walks. A written scenario named `walk` followed by digits is `ir/scenario/reserved-id` (as defined in `02-ir.md`).

- **Source:** decision 0050 (thirty walks, `walk01`…`walk30`, distinct by their records, `walks/reserved`); observed behaviour: `buildWalks` in `src/core/interpreter/walks.ts` at `ts-oracle-2` (`MAX_SEEDS = 300`, `tried`, `dropped`).
- **Acceptance:**
  - `fs_sem_31_thirty_distinct_walks`: *Given* the reference app's main feature, *when* its walks are generated, *then* there are 30, named `walk01` to `walk30`, with pairwise different records.
  - `fs_sem_31_tiny_feature_has_fewer`: *Given* a feature with one screen, one state and no person's event, *when* its walks are generated, *then* the file holds fewer than 30 walks, `tried` is 300 and no error is reported.

### Mutants

#### FS-SEM-32 The mutation operators

The mutants of a feature file are, in this order (screens in written order, then use cases in written order):

| Operator | On | Change | ID |
|---|---|---|---|
| `removeTransition` | each transition of a screen, except a **fallback** (below) | the transition is removed | `removeTransition:<Screen>.<transition>` |
| `negateGuard` | each guarded transition | the guard `g` becomes `!(g)` | `negateGuard:<Screen>.<transition>` |
| `dropGuard` | each guarded transition | the guard is removed | `dropGuard:<Screen>.<transition>` |
| `retarget` | each transition, when the machine has another state, except one that **leaves** (below) | the target becomes the first state, in written order, that is not the target | `retarget:<Screen>.<transition>` |
| `dropAssign` | each assignment of a transition | the assignment is removed | `dropAssign:<Screen>.<transition>.<field>` |
| `dropEffect` | each effect of a transition | the effect is removed | `dropEffect:<Screen>.<transition>.<n>` (0-based) |
| `negateDerived` | each `bool` derived value | its expression `e` becomes `!(e)` | `negateDerived:<Screen>.<derived>` |
| `negateVisible`, `dropVisible` | each node with a visibility condition, depth first | negated; removed | `<op>:<Screen>.<node>` |
| `negateEnabled` | each node with an enablement condition | negated | `negateEnabled:<Screen>.<node>` |
| `dropCheck` | each `check` step | the step is removed | `dropCheck:<useCase>.<step>` |
| `swapError` | each `check` and `apply` step's `else`, and each error mapping of a `call` step | the error becomes the first other error the use case declares | `swapError:<useCase>.<step>` and `swapError:<useCase>.<step>.<portError>` |

Within a transition the operators come in the table's order. Domain and port files have no mutants; a composition's are FS-SEM-61.

Two mutants are left out because no run can tell them apart from the file, by the rules of this file alone:

- A transition **leaves** when one of its effects navigates along a `back` route: the screen's instance ends, so its target state is never recorded (FS-SEM-17). It has no `retarget`.
- A transition is a **fallback** when it has no guard, no assignment and no effect, its `from` lists only its target, and an earlier transition of the same machine handles the same event in one of those states. Removing it leaves "every guard false", where nothing happens (FS-SEM-13 step 3), which is what the fallback does. It has no `removeTransition`.

- **Source:** decision 0026 (the M5 changes); decision 0074 (`negateVisible`, `dropVisible`, `negateEnabled`, `swapError`); old docs `docs/sherpa.md` §3.8 (the twelve operators); observed behaviour: `mutantsOf` in `src/core/interpreter/mutate.ts` at `ts-oracle-2` (order, IDs, the first other state and error).
- **Acceptance:**
  - `fs_sem_32_mutants_in_order`: *Given* a screen with one guarded transition that assigns one field and runs one effect, *when* its mutants are listed, *then* they are `removeTransition`, `negateGuard`, `dropGuard`, `retarget`, `dropAssign`, `dropEffect` for that transition, in that order.
  - `fs_sem_32_leaving_and_fallback_are_left_out`: *Given* a screen whose `close` transition navigates along a `back` route and whose `notYet` transition is an unguarded no-op after a guarded `save` on the same event, *when* its mutants are listed, *then* there is no `retarget:<Screen>.close` and no `removeTransition:<Screen>.notYet`, and `removeTransition:<Screen>.save` is listed.
  - `fs_sem_32_swap_error_takes_first_other`: *Given* a use case declaring `A`, `B`, `C` and a check with `else: B`, *when* its mutants are listed, *then* the swap gives `A`.

#### FS-SEM-33 What kills a mutant

Each mutant is applied to a copy of the file, and every written scenario runs on the copy. The mutant is **killed** when a scenario fails or any record differs from the record of the unchanged file (records compared as written, view trees included). It is **invalid** when the changed copy has a check error of `03-expressions.md` (it says nothing about the scenarios). Otherwise it **survives**. The mutated copy is not checked against the rules of `02-ir.md` (a removed transition is caught by running, not by `machine/total`).

- **Source:** decision 0026 ("Caught. A scenario fails on the changed IR, or records something else"; "Left out. A changed IR that cannot run at all"); because the view tree with `enabled` is in every record (FS-SEM-20), `negateEnabled` is observable and scored (S4-03, `docs/followup/plan.md`: "`enabledWhen` mutants observable via view tests return to the score").
- **Acceptance:**
  - `fs_sem_33_record_difference_kills`: *Given* a transition whose `dropAssign` changes only a field no expectation reads, *when* the mutant runs, *then* it is killed because the records differ.
  - `fs_sem_33_enabled_change_kills`: *Given* an action whose enablement a scenario's records show, *when* its `negateEnabled` mutant runs, *then* it is killed.

#### FS-SEM-34 The mutation score

The mutation report of a feature lists every mutant with its outcome, the element path it changes and its description. The **score** is the number killed divided by the number of mutants that are neither invalid nor declared equivalent (FS-SEM-36); it is 1 when that number is 0. A score below the project's threshold (default 0.8) is `ir/scenario/mutation` on the file; each surviving mutant is `ir/scenario/mutation-survivor` (a warning) on its element, unless FS-SEM-35 makes it blocking.

- **Source:** decision 0026 ("Below `limits.mutationScore` (default 0.8) layer 1 fails"; survivors are warnings); decision 0074 (score over total − invalid − equivalent).
- **Acceptance:**
  - `fs_sem_34_low_score_fails`: *Given* a feature where 7 of 10 valid mutants are killed, *when* the report is made with the default threshold, *then* the score is 0.7 and `ir/scenario/mutation` is reported.
  - `fs_sem_34_nothing_countable_scores_one`: *Given* a feature whose valid mutants all survive and are all declared equivalent without counterexample, *when* the report is made, *then* the score is 1 and `ir/scenario/mutation` is not reported.

#### FS-SEM-35 Survivors on changed elements block

A surviving mutant whose element this version changed is `ir/scenario/mutation-survivor-changed`, a blocking diagnostic, on that element. The element of a mutant is the transition, derived value, view node or use-case step it changes. The element is **changed** when the previous frozen version of the file has no element at the same ID path or has one whose content (as hashed by `01-records.md`) differs; for a first version every element is changed. No model is involved.

- **Source:** S4-03 (`docs/followup/plan.md`: "a surviving mutant on an element this version changed is a blocking diagnostic at G2 (deterministic, no model)"); plan §6.2 (S4-03 In); Q-SEM-2 (first versions).
- **Acceptance:**
  - `fs_sem_35_survivor_on_changed_guard_blocks`: *Given* a draft that adds a guard no scenario distinguishes, *when* its report is made, *then* `ir/scenario/mutation-survivor-changed` is reported on that transition.
  - `fs_sem_35_survivor_on_unchanged_element_warns`: *Given* a draft that changes only another screen, and a survivor on an unchanged transition, *when* its report is made, *then* that survivor is `ir/scenario/mutation-survivor` only.

#### FS-SEM-36 Equivalent mutants are declared by a person and refuted by walks

A person may declare a surviving mutant equivalent for one version of a file, with a reason, as an act (as defined in `08-flows.md`); a declaration for another version is void. The engine checks each declaration: it runs the walks of the file and the walks generated from the mutated copy, each on both the file and the copy, in that order; the first walk whose result (passed or failed, and records) differs is a **counterexample**. A declared mutant without a counterexample leaves the score and is listed with its reason and who declared it; one with a counterexample stays a survivor and names it.

- **Source:** decision 0074 ("Equivalent mutants are declared …; a declaration is checked by program: `counterexampleOf` runs the random walks of both versions"); act form new (T9, P-B: no file is edited by a person).
- **Acceptance:**
  - `fs_sem_36_refuted_declaration_stays_survivor`: *Given* a declaration for a mutant that a walk tells apart, *when* the report is made, *then* the mutant is a survivor naming that walk.
  - `fs_sem_36_unrefuted_declaration_leaves_score`: *Given* a declaration for `retarget` of a transition that closes the screen, *when* no walk tells it apart, *then* the mutant is listed as equivalent and the score's denominator excludes it.

#### FS-SEM-37 The walks' own measure

On request, the engine reports how many valid mutants the walks kill, how many the written scenarios kill, and which only the scenarios kill. This is a measure, not a gate.

- **Source:** decision 0050 (the self-test; "it is not a gate").
- **Acceptance:**
  - `fs_sem_37_self_test_reports`: *Given* the reference app's main feature, *when* the self-test runs, *then* it reports the three numbers and changes no file.

### Journeys

#### FS-SEM-59 Running a journey

A journey (`02-ir.md` FS-IR-86) runs the composed features together on a fresh interpreter. The stack holds open screens of any composed feature; a feature's screens opened by one link, or by the app's entry, form a **segment**. Each screen runs as in its feature's own run (FS-SEM-04 to FS-SEM-17), its expressions read in its own file. Then:

- **Start:** the composition's entry opens its feature's entry screen with the entry's `with` values, as the bottom segment.
- **`exit` effect:** the link that starts at `alias.exit` computes its `with` over the exit's argument values and opens its target entry's screen on top, as a new segment, running its entry effects (FS-SEM-11). An exit no link starts at is only recorded.
- **`back` route:** the screen below must be in the same segment (FS-SEM-17); from the first screen of a segment, the segment ends and the screen below it shows again, with no event.
- **`back` step:** the top screen must be the first of a segment a link opened (else `sem/back-root`); it closes, and the screen below shows again, with no event.
- **Ports:** one script, answers named by the composition's port aliases. A call of a feature's port alias is matched to the composition alias that requires the same port file; the port's protocol machine (FS-SEM-10) is one per journey for a wiring of scope `app`, and starts afresh in each segment of a consumer for scope `feature`.

A journey's records are those of FS-SEM-20 with `alias.Screen` in `stack` and `screen`, and calls named by the composition's aliases. Journeys produce no sequence data. Every journey must pass, as FS-SEM-19 says for scenarios, with `ir/scenario/fails` on the composition.

- **Source:** new; owner, 2026-12-16 (reverses Q-SEM-3 for exits; pushed port events stay out).
- **Acceptance:**
  - `fs_sem_59_exit_opens_the_linked_feature`: *Given* the reference app's journey that taps "Friends" on the loan list, *when* it runs, *then* the record after the tap has stack `[loans.LoanList, friends.FriendList]` and an `exits` entry `openFriends`.
  - `fs_sem_59_back_returns_across_features`: *Given* that journey followed by a `back` step, *when* it runs, *then* the top screen is `loans.LoanList`.
  - `fs_sem_59_back_at_the_root_fails`: *Given* a journey whose first step is `back`, *when* it runs, *then* it fails with `sem/back-root`.
  - `fs_sem_59_exit_recorded_in_a_feature_run`: *Given* the loans feature's scenario that taps "Friends", *when* it runs, *then* the record after the tap has stack `[LoanList]` and an `exits` entry `openFriends`.

#### FS-SEM-60 Shared and per-feature port instances

A call answered in one segment changes the protocol state that every later call of the same `app`-scoped port sees, in any segment; for a `feature`-scoped port, each segment starts at the protocol's initial state.

- **Source:** `02-ir.md` FS-IR-59 (scope); new.
- **Acceptance:**
  - `fs_sem_60_feature_scope_starts_afresh`: *Given* a port whose protocol forbids a second `open` and a wiring of scope `feature`, *when* a journey opens a consumer twice through links, *then* both `open` calls are accepted; *and given* scope `app`, *then* the second fails with `sem/protocol`.

#### FS-SEM-61 The mutants of a composition

The mutants of a composition file are, in this order:

| Operator | On | Change | ID |
|---|---|---|---|
| `retargetEntry` | the entry, when another entry of a composed feature takes the same parameters (names and types) | `to` becomes the first such entry, features then entries in written order | `retargetEntry:<entry>` |
| `dropLink` | each link | the link is removed: its exit leads nowhere | `dropLink:<link>` |
| `retargetLink` | each link, when another entry of a composed feature takes the same parameters | `to` becomes the first such entry | `retargetLink:<link>` |

They are killed, scored and reported as FS-SEM-33 to FS-SEM-35 say, with journeys in place of scenarios. Journeys have no walks in 1.0: a person's declaration on a composition mutant is listed with its reason, unrefuted, and the engine proves none.

- **Source:** new; owner, 2026-12-16.
- **Acceptance:**
  - `fs_sem_61_composition_mutants`: *Given* `lend.app`, *when* its mutants are listed, *then* they are `retargetEntry:start`, `dropLink:toFriends`, `retargetLink:toFriends`.
  - `fs_sem_61_journeys_kill_them`: *Given* `lend.app` with its journeys, *when* its report is made, *then* every mutant is killed.

### Stored oracles

#### FS-SEM-38 Oracles are written at freeze and only read afterwards

When a file is frozen (as defined in `08-flows.md`), the engine computes and writes its stored oracles: the vectors file for a domain, port or feature file, and also the walks file for a feature, at the place `01-records.md` defines. From then on every consumer (generation, gates, `ir.vectors`, `ir.views`, the storyboard) reads the stored files; nothing recomputes them on its own, so a change of the interpreter never changes an approved oracle. A composition has no stored oracle.

- **Source:** decision 0050 ("Stored, then only read"); old docs `docs/sherpa.md` §1.2 ("Gli oracoli memorizzati … si scrivono al freeze e poi si leggono"); composition new.
- **Acceptance:**
  - `fs_sem_38_freeze_writes_oracles`: *Given* a feature whose scenarios pass, *when* it is frozen, *then* its vectors and walks files exist and equal what the engine computes.
  - `fs_sem_38_consumers_read_stored`: *Given* a frozen feature whose stored vectors were written by oracle version 1.0.0 and an engine computing 1.1.0, *when* `ir.vectors` is called, *then* it returns the stored records.

#### FS-SEM-39 What a stored oracle holds

A vectors file holds: the oracle version, the IR ID, its version, its content hash, the scenarios with their records (feature), the machine vectors (domain, port), the samples and invariant vectors (a file declaring entity or value types), the contract cases (port). A walks file holds what FS-SEM-31 says. Both are written in the engine's JSON form of `01-records.md`; equal content gives equal bytes.

- **Source:** observed behaviour: `Vectors` in `src/core/interpreter/vectors.ts` and `WalksFile` in `src/core/interpreter/walks.ts` at `ts-oracle-2`; decision 0050 (`oracle` member).
- **Acceptance:**
  - `fs_sem_39_domain_vectors_content`: *Given* the reference app's domain file, *when* its vectors are written, *then* they hold the header, machine vectors, samples and invariant vectors, and no scenarios.

#### FS-SEM-40 Oracles are checked at the entry of G3 and G4

At the entry of G3 for a file and of G4 for a composition and every file below it (as defined in `07-gates.md`), for each stored oracle of a frozen file: when the file is missing, or its oracle version is not the engine's, nothing is computed or changed and the gate reports `oracle/version` naming the rewrite method; when the version is the engine's, the oracle is computed again from the frozen file and any byte difference is `oracle/edited`.

- **Source:** decision 0050 ("The check at the entry of G3 and G4"); observed behaviour: `oracleProblems` in `src/core/interpreter/oracle.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_40_hand_edit_is_found`: *Given* a stored vectors file with one recorded state changed by hand, *when* G3 starts, *then* `oracle/edited` is reported on that file.
  - `fs_sem_40_other_version_is_not_recomputed`: *Given* a stored walks file of another oracle version, *when* G3 starts, *then* `oracle/version` is reported and the file's bytes are unchanged.

#### FS-SEM-41 Rewriting an oracle is an explicit event

`vectors.write` and `walks.write` (as defined in `14-protocol.md`) rewrite one stored oracle of a frozen file with the engine's oracle version and return whether the bytes changed and the keys of the records that changed, were added or were removed (`scenario <id>`, `walk <id>`, `machine <machine> <state> <event>`, `samples`, `invariants`, `cases`), sorted by UTF-8 bytes. They refuse a draft and `walks.write` refuses a file that is not a feature (exit 5). The tests generated from the oracle change at the next generation, and G3 opens again (as defined in `09-generation.md`).

- **Source:** decision 0050 (`sherpa vectors write`, `sherpa walks write`, "the declared event"); observed behaviour: `rewriteOracle` in `src/core/interpreter/oracle.ts` at `ts-oracle-2`.
- **Acceptance:**
  - `fs_sem_41_rewrite_lists_changes`: *Given* a stored vectors file of an older oracle version whose scenario `listsLoans` differs from what the engine computes, *when* `vectors.write` runs, *then* it reports `changed: true` and the key `scenario listsLoans`.
  - `fs_sem_41_draft_is_refused`: *Given* a draft feature, *when* `walks.write` is called, *then* it is refused with exit 5 and writes nothing.

#### FS-SEM-42 The oracle version moves with every changed output

The oracle version of the new engine starts at `1.0.0`. Any change of the engine that changes a byte of any stored oracle it would compute (records, view trees, machine vectors, samples, invariant vectors, contract cases, walk generation, constants of this file) must raise it: patch for a fix that changes outputs only where the old output was wrong by this file, minor otherwise. A golden test holds the stored oracles of the reference app's frozen files against the engine: a changed output without a new oracle version fails it.

- **Source:** decision 0050 ("It changes only when a computation gives another result"; "The golden test"); restart at `1.0.0` new (decision 0206: no old oracle is read).
- **Acceptance:**
  - `fs_sem_42_golden_oracles_match`: *Given* the reference app's committed oracles, *when* the engine computes them again, *then* every file is byte-identical.

### View trees for tests and the storyboard

#### FS-SEM-43 Expected trees per step

The expected view tree at each step of each written scenario and walk is the `view` of that record in the stored oracle (for a frozen file) or of the computed record (for a draft). Generated view tests compare against these trees (as defined in `09-generation.md` and `07-gates.md`).

- **Source:** decision 0100 ("The expected tree is the engine's"); stored with the records new (Q-SEM-5).
- **Acceptance:**
  - `fs_sem_43_views_are_the_records_trees`: *Given* a frozen feature, *when* `ir.views` is called, *then* each step's tree equals the `view` of the stored record of that step.

#### FS-SEM-44 One tree per screen and state

The storyboard of a feature has, for each screen and each state of its machine (in written order), the view tree of the first record, taking the written scenarios in order and then the walks in order, and steps in order, whose top screen and state are that pair, with the scenario or walk and the step it came from. A pair no record reaches is listed as unreached, with no tree. It is computed on request and writes nothing.

- **Source:** new (plan §7.1: the old IDE parsed YAML itself for its storyboard; plan §7.6, `ir.views`).
- **Acceptance:**
  - `fs_sem_44_first_record_is_used`: *Given* two scenarios that both reach `LoanList` in `loaded`, *when* the storyboard is computed, *then* the pair's tree comes from the first scenario's first such step.
  - `fs_sem_44_unreached_pairs_are_listed`: *Given* a state no scenario or walk reaches, *when* the storyboard is computed, *then* that pair is listed as unreached.

### The Markdown view

#### FS-SEM-45 The Markdown view shows everything the file says

The Markdown view of an IR file is a pure function of that file's typed content, and it is complete by construction: every value of the file, at every depth (every ID, title, description, rationale, origin and its references, annotation, field and its type, expression verbatim, enum value, number, flag, list item and map entry), appears in it. A field added to the IR model without a rendering fails the engine's own test before it can ship.

- **Source:** S4-09 (`docs/followup/plan.md`: "The Markdown view shows everything the YAML says"; N-6, error field descriptions were dropped); plan §6.2 (S4-09 "In, by construction over the typed model").
- **Acceptance:**
  - `fs_sem_45_every_leaf_appears`: *Given* 200 generated schema-valid IR files of every kind whose every text leaf is a distinct marker, *when* their Markdown views are computed, *then* every marker of each file appears in its view.
  - `fs_sem_45_error_field_descriptions_appear`: *Given* a feature error with a field whose description is "The title that was too long", *when* the view is computed, *then* that description appears.

#### FS-SEM-46 The Markdown view is stable and readable

The view keeps the file's order: sections in a fixed order per kind, elements in written order within each. Expressions and IDs are shown as code spans, verbatim. A text that would break the Markdown structure (a `|` in a table cell, a line break in a cell) is escaped so that its characters still appear. Equal file content gives equal bytes; no date, path, version of the engine or other file enters the view.

- **Source:** observed behaviour: `src/core/projections/markdown.ts` at `ts-oracle-2` (tables per kind, code spans, `|` and line breaks escaped); determinism (FS-SEM-01).
- **Acceptance:**
  - `fs_sem_46_pipes_are_escaped`: *Given* a description containing `a | b`, *when* the view is computed, *then* the table row holds `a \| b` and the table has its declared number of columns.
  - `fs_sem_46_view_snapshot`: *Given* the reference app's files, *when* their views are computed, *then* they equal the reviewed snapshots.

### Sequence data

#### FS-SEM-47 Lifelines of a scenario run

On request, for one scenario or walk of a feature (draft or frozen), the engine runs it in memory and returns its sequence data; it writes nothing and stores nothing. The lifelines are `person`, then, in the order of their first message, one per screen (`screen:<Screen>`), one per use case run (`useCase:<useCase>`) and one per required port called (`port:<alias>`).

- **Source:** plan §7.2 (D5: "Lifelines: person, screen, use case, each port. Messages from the interpreter's run of the scenario, computed in memory on request"); new.
- **Acceptance:**
  - `fs_sem_47_lifelines_in_first_message_order`: *Given* a scenario that opens `LoanList`, runs `listLoans`, calls `store.list`, *when* its sequence data is computed, *then* the lifelines are `person`, `screen:LoanList`, `useCase:listLoans`, `port:store`.

#### FS-SEM-48 Messages of a scenario run

The messages are numbered from 1 in the order they happen, each with its sender and receiver lifelines, its kind, its label parts, the scenario step it belongs to and the path of the IR element it comes from:

| Kind | From → to | Label parts |
|---|---|---|
| `open` | person → screen (start), screen → screen (push) | screen, parameter values, route for a push |
| `send` | person → screen | event, argument values |
| `transition` | screen → itself | transition, event, guard text, from-state, to-state |
| `run` | screen → use case | use case, argument values |
| `check`, `apply` | use case → itself | step, outcome (passed, or the error) |
| `call` | use case → port | operation, argument values |
| `reply` | port → use case | returned value, or the port error |
| `return` | use case → screen | the event sent back (`onSuccess` with the result, `onFailure` with the error), or none |
| `back` | screen → screen below (or person when none) | route, `onArrive` event |

Values are written in wire form. A failed run's messages stop at the failure, and the data carries the failure (FS-SEM-03). Message IDs are `<scenario>#<n>`.

- **Source:** plan §7.2 (D5: "A failing scenario is drawn up to the failing step with its diagnostic"); the message kinds are new.
- **Acceptance:**
  - `fs_sem_48_call_and_reply`: *Given* a step that runs `saveLoan`, which calls `store.save` answered with a loan, *when* the sequence data is computed, *then* the messages include `run`, `call` and `reply` in that order, numbered consecutively, all with that step's number.
  - `fs_sem_48_failure_stops_messages`: *Given* a scenario failing with `sem/answer-missing` at step 3, *when* its sequence data is computed, *then* no message belongs to a later step and the failure is attached.

### Proposed scenarios

A mutation score below the threshold says the written scenarios leave behaviour untested; these rules say which behaviour, find a run that tests it, and write that run as a scenario a person may accept. The engine never adds a proposal to a file by itself: accepting one is an act (as defined in `08-flows.md`), and the scenario then goes through the scenario checks like any other.

#### FS-SEM-49 Untested behaviour is listed by element

The **gaps** of a mutation report are its surviving mutants grouped by the element they change, in the order of the elements' paths, each with the mutants' IDs and descriptions. A report with no survivor has no gaps.

- **Source:** new (owner, 2026-12-16: "develop a pattern from here to make the solution more robust").
- **Acceptance:**
  - `fs_sem_49_gaps_group_survivors_by_element`: *Given* the reference app's loans feature without its two "sooner" scenarios, *when* the gaps of its report are listed, *then* the `sooner` transition is one gap holding its surviving mutants, and no killed mutant appears in any gap.

#### FS-SEM-50 The search draws runs of its own and repeats events to reach limits

To find a run that tells a survivor apart, the engine draws walks exactly as FS-SEM-29 says, from indexes 0 to 299 (the **search size**) and from the walk seed of FS-SEM-27 with `:propose` appended, keeping each distinct result once when it passes on the file and runs a use case (a run that runs none could not be written as a scenario, FS-SEM-52). For a survivor no drawn run tells apart, it also tries, once per (screen, state, event) a drawn run ends with, that run with its last event sent 8, 16, 32 and 64 more times: a limit (a counter's maximum, a list's size) is often many identical events away. A run is kept only when it passes on the file.

- **Source:** new; the repetitions from the reference app, where the latest due date is 50 taps away and a walk has at most 12 events (FS-SEM-29).
- **Acceptance:**
  - `fs_sem_50_repetition_reaches_a_limit`: *Given* the reference app's loans feature without the scenario that reaches the latest due date, *when* scenarios are proposed, *then* one proposal sends `laterTapped` at least 50 times and kills `dropGuard:AddLoan.later`.
  - `fs_sem_50_search_is_repeatable`: *Given* the loans feature without `retryLoans`, twice, *when* scenarios are proposed with a search size of 200, *then* both results are equal.

#### FS-SEM-51 A killing run is cut to its shortest form and plainest values

For each survivor some run tells apart, the engine takes the shortest such run (fewest steps, then the earlier run) and shortens it against that survivor alone: first to the shortest prefix of its steps that still tells it apart, then by leaving out each remaining step in turn while it still does. Then it makes values plainer: each list a port returns loses items, and each answer and each event argument is replaced by one of the first three plain values of its type (FS-SEM-30), as long as the run still passes on the file and still tells the survivor apart. A shorter script replaces answers left unused.

- **Source:** new.
- **Acceptance:**
  - `fs_sem_51_proposals_are_short`: *Given* the reference app's loans feature without its two "sooner" scenarios, *when* scenarios are proposed, *then* one proposal kills every survivor, sends at most three events, has at most two port answers and covers `loadFriends`.

#### FS-SEM-52 A proposal is a scenario of the file, checked by running it

A shortened run is written as a scenario of the file:

- `id` `proposed<n>` and title `Proposed scenario <n>`, numbered from 1 in the order proposals are made; a person or the scenario writer renames them when accepting;
- `description`: "Tells apart: " and the descriptions of the mutants it kills, cut at 240 characters;
- `origin`: one `inference` naming the elements of the mutants it kills;
- `covers`: the use cases it runs and the feature errors they end with, in the order they happen; a run that runs no use case is not proposed;
- `start` and `ports` as the run had them, values written as constant expressions of the profile;
- `steps`: an `expect` of the start's screen and state, each `send`, an `expect` after each step that changes the screen on top, after the step where the file and the first target mutant first differ, and after the last step. The `expect` at the difference adds a `where` comparing each view-state field and derived value that differs with its value on the file, and lists as `visible` and `hidden` the view nodes only one of them shows. No `expect` is written when no screen is open.

Which shortened runs become proposals, and in what order, is FS-SEM-56. The engine adds each scenario to a copy of the file, runs it, and keeps it only when it passes on the copy and kills the survivor it was written for; the proposal's `kills` are the survivors its run tells apart that no earlier proposal killed.

- **Source:** new; `origin` and `covers` as `02-ir.md` FS-IR-13 and the scenario rules require.
- **Acceptance:**
  - `fs_sem_52_proposal_is_a_valid_scenario`: *Given* the proposal of `fs_sem_51_proposals_are_short`, *when* it is added to the file, *then* the file checks with no error, the scenario passes, and the mutation report counts `negateGuard:AddLoan.sooner` as killed.

#### FS-SEM-53 What the search returns

The search returns the file's gaps, its proposals in the order they were made, the survivors no proposal kills (**unkilled**: candidates for a declaration of FS-SEM-36, which a person makes or not) and the number of distinct runs it drew. It is a pure function of the file, its providers and the search size (FS-SEM-01).

- **Source:** new.
- **Acceptance:**
  - `fs_sem_53_unkilled_are_listed`: *Given* the reference app's loans feature, *when* scenarios are proposed with a search size of 200, *then* there is no proposal and the unkilled survivors are the five the reference app declares equivalent.

#### FS-SEM-54 Aimed runs go where a survivor can be told apart

For a survivor no drawn or repeated run tells apart, the engine computes up to 6 **goals**: places where the mutated element acts. A goal is a screen, the states in which the element acts, the event that triggers it, the fields its guards read, and for a `swapError` mutant of a call step the port error to force. A transition's goal is its own; a derived value's or a view node's goal is any event of its screen; a step's goals are each transition that runs its use case, followed through `run` effects, and the entry effects of a screen that runs it.

For each goal the engine draws 8 **aimed runs** (seed: the walk seed of FS-SEM-27 with `:aim:<mutant id>` appended, indexes 0 to 7), each of at most 24 events:

- **Start:** on even indexes, an entry whose opened places reach the goal; otherwise the goal's screen with parameters drawn as FS-SEM-29 draws them.
- **Distances:** the fewest events from each (screen, state) to the goal, following transitions and the push and modal routes they take.
- **Warm-up:** first, as many events as the goal reads fields plus `(index / 2) mod 3`, preferring events whose transitions assign the fields the goal's guards read.
- **Approach:** then, at each step, an event that brings the run nearer, arguments and answers drawn as FS-SEM-29 draws them.
- **Forced failure:** a call to the goal's operation is answered with the goal's port error.
- **Arrival:** at the goal, the goal's event.

A run that passes on the file and tells a survivor apart joins the pool like a drawn run.

- **Source:** new; owner, 2026-12-16 (search that does not rely on luck as features grow).
- **Acceptance:**
  - `fs_sem_54_aimed_runs_need_no_draws`: *Given* the reference app's loans feature without its 14 proposed scenarios, *when* scenarios are proposed with a search size of 0, *then* the proposals kill at least 95% of the survivors.

#### FS-SEM-55 Some survivors are proven equivalent by the engine

A state is **transient** when every way into it runs a use case whose outcome events all leave it through an unguarded transition (the initial state counts as entered through its entry effects): no step can be sent while it is on top. The engine declares two kinds of survivor equivalent itself, with `by: engine` and a reason:

- `dropAssign` of a field into a transient state, when no guard, derived value, view condition or use-case input reads the field before every way out assigns it again or leaves the screen;
- `dropVisible` of a node whose condition reads only `state` and holds in every state that is not transient.

An engine declaration is tested by walks like a person's (FS-SEM-36): a walk that tells it apart refutes it, and the mutant counts as survived.

- **Source:** new; owner, 2026-12-16 (a person sees only real doubts).
- **Acceptance:**
  - `fs_sem_55_the_engine_proves_what_no_step_can_see`: *Given* the reference app's loans feature, *when* its mutation report is made with no declaration, *then* exactly its five equivalent mutants are equivalent `by: engine`.
  - `fs_sem_55_a_read_field_is_not_proven`: *Given* `closeDetail`'s condition edited to read `failure`, *when* the report is made, *then* `dropVisible:LoanDetail.closeDetail` is not declared by the engine.

#### FS-SEM-56 Proposals are chosen to cover the most survivors, and ranked

From the shortened runs (FS-SEM-51), the engine repeatedly picks the one that tells apart the most survivors not yet killed (fewer steps, then the earlier run, among equals), writes and checks it (FS-SEM-52), until no run kills one more. The proposals are then ranked by how many survivors each kills, most first, keeping the order among equals, and renumbered `proposed1`, `proposed2`, … with their titles. A person answers them grouped by file, most useful first; accepting a group is one act ([08-flows.md](08-flows.md)).

- **Source:** new; owner, 2026-12-16 (attention goes to the proposals that matter most).
- **Acceptance:**
  - `fs_sem_56_proposals_are_ranked`: *Given* the reference app's loans feature without its 14 proposed scenarios, *when* scenarios are proposed, *then* each proposal kills at least as many survivors as the next and IDs run `proposed1` onwards.

#### FS-SEM-57 Mutants run in parallel and their verdicts are cached

Mutants are tried on up to 4 threads (the `SHERPA_WORKERS` environment value when set); results keep the order of FS-SEM-32, so a report is the same on any number of threads. Each verdict is cached under a key made of the oracle version, the content hashes of the file and its providers, the catalogue, and the mutant ID: an unchanged file is not run again.

- **Source:** new; owner, 2026-12-16.
- **Acceptance:**
  - `fs_sem_57_parallel_results_keep_their_order`: *Given* the reference app's loans feature, *when* its report is made on 1 and on 4 threads, *then* both are equal.
  - `fs_sem_57_cached_verdicts_give_the_same_report`: *Given* a cache filled by one report, *when* the report is made again with it, *then* it is equal and runs no mutant.

#### FS-SEM-58 The search is measured at ten times the reference app

A test, run on demand and before a release, builds the reference app's loans feature copied into one file 2, 5 and 10 times (screens, use cases, entries and routes renamed, scenarios only on the first copy), makes its report and proposals, and records the mutants, the times and the score the proposals would give. The limits are a projected score of at least 0.97 and the times the milestone report records. Measured 2026-12-16 at 10 copies (1,284 mutants): report 15.6 s, proposals 54.4 s, 95 proposals killing 1,074 of 1,080 survivors, projected score 0.995 (4 threads).

- **Source:** new; owner, 2026-12-16.
- **Acceptance:**
  - `fs_sem_58_scale`: *Given* `SHERPA_SCALE` copies (10 by default), *when* the report and proposals are made, *then* the file checks clean and the projected score is at least 0.97.

## Deliberate differences

| # | Old engine | New engine | Reason |
|---|---|---|---|
| 1 | Records held `visible` (node IDs); the accessibility trees were computed separately, not stored, for written scenarios only (0100) | Every record holds the view tree; trees are stored with the vectors and walks and checked like them (FS-SEM-20, FS-SEM-43) | One oracle discipline for everything tests compare |
| 2 | `negateEnabled` mutants were unobservable and left out of the score (0074) | Observable through the records' trees and scored (FS-SEM-33) | S4-03 |
| 3 | Surviving mutants were warnings only | A survivor on an element the version changed blocks (FS-SEM-35) | S4-03 |
| 4 | Walks drew from mulberry32 with floating-point draws, seeded from SHA-256 | SplitMix64 with integer draws (FS-SEM-28) | One generator for the engine (0190); no floating point in a reproducible draw |
| 5 | The walk seed pinned the format version to 0.1 and kept scenario locks | Seed has a purpose tag and leaves out version, freeze record and locks (FS-SEM-27) | A draft and its frozen form share walks |
| 6 | Oracle version 1.0.0 of the old interpreter; Notes' oracles | The new engine starts its own 1.0.0; no old oracle is read (FS-SEM-42) | Decision 0206 (Notes dropped, no compatibility) |
| 7 | The port protocol machine was not followed by scenarios | A call in a state that does not allow it fails the run (FS-SEM-10) | The machine says when an operation may be called (Q-SEM-1) |
| 8 | A composition got a vectors file with empty lists | A composition has no stored oracle (FS-SEM-38) | It has no behaviour of its own |
| 9 | A missing catalog key showed the key as the label | `sem/text-missing` fails the run (FS-SEM-21) | No silent default |
| 10 | Bounds were found by a text search for digits, ignoring quoted strings | Bounds are the integer literals of the parsed expressions (FS-SEM-23) | Exact, not textual |
| 11 | A back route from the root left a stack the record step could not read (the run failed) | An empty stack is recorded; the feature has ended (FS-SEM-17, FS-SEM-20) | `ir-semantics.md` says the feature ends there |
| 12 | No storyboard or sequence data from the engine; `ir.graph` returned Mermaid text | Trees per screen and state (FS-SEM-44) and sequence data (FS-SEM-47, FS-SEM-48) | Plan §7 |
| 13 | The Markdown view dropped some fields (error field descriptions) | Complete by construction, tested over generated files (FS-SEM-45) | S4-09 |
| 14 | Mutated files were "invalid" only when the run threw outside scenario failures | Invalid means the mutated copy fails type checking (FS-SEM-33) | A definition a test can state |
| 15 | A `send` step's arguments were evaluated in the top screen's scope | They are constants (FS-SEM-18), as `02-ir.md` FS-IR-15 says | A scenario states its inputs; walks draw constants anyway |
| 16 | `retarget` and `removeTransition` were made for every transition | Not for a transition that leaves the screen, nor for a no-op fallback (FS-SEM-32) | No run can tell them apart; they only lowered the score |
| 17 | A survivor came with nothing but its description | The engine proposes a scenario that kills it, checked by running it (FS-SEM-49 to FS-SEM-53) | Owner, 2026-12-16: make the fix a pattern, not a hand edit |
| 18 | Every survivor went to a person | The engine proves the unobservable ones equivalent and still tests them (FS-SEM-55) | A person sees only real doubts |

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-A review); each is now part of the rules above. Questions that two files asked are answered once: Q-PRIN-2 = Q-IR-6 (a version opens only inside a flow), Q-REC-3 = Q-EXPR-1 (an `int` beyond ±(2⁵³−1) is refused), Q-IR-3 = Q-APP-3 (`modal` is a route kind), Q-IR-2 = Q-SEM-3 (pushed events stay declared and unconsumed in 1.0).

- **Q-SEM-1 Should scenarios follow a port's protocol machine?** **Recommendation:** yes, as FS-SEM-10 says (a call in a state that does not allow it fails the run; a failed call leaves the state). Cited by FS-SEM-10.
- **Q-SEM-2 On a first version, is every element "changed" for S4-03?** **Recommendation:** yes; a person can still declare an equivalent mutant (FS-SEM-36). Cited by FS-SEM-35.
- **Q-SEM-3 Do port events and feature exits take part in runs?** *(Exits reversed by the owner, 2026-12-16: they take part, FS-SEM-59 to FS-SEM-61; pushed port events stay out.)* The interpreter of 1.0 delivers no event a port pushes, and no effect leaves through a feature exit. **Recommendation:** keep them out of 1.0 and add them with a scenario form for them in `02-ir.md`; no rule cites this yet.
- **Q-SEM-4 Keep the walk constants (30 walks, at most 12 events, 300 indexes, 6 tries, 6 in 10 entry starts, 85 in 100 handled events, 1 in 4 errors)?** **Recommendation:** keep them; they were measured (0050). Cited by FS-SEM-29, FS-SEM-30, FS-SEM-31.
- **Q-SEM-5 Should the view tree be stored in every record?** It makes stored oracles larger. **Recommendation:** yes, so the trees view tests compare are under the oracle checks. Cited by FS-SEM-20, FS-SEM-43.
- **Q-SEM-6 Should mutants extend to domain machines, `let` and `return`?** **Recommendation:** not in 1.0; they have no scenarios of their own (0026); revisit with measured survivors. No rule cites this.
