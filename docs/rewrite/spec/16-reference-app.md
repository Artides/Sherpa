# 16 The reference app (`APP`)

> **SP-D part, drafted 2026-12-18; recommendations taken under decision 0210.** The brief part (SP-A, accepted 2026-12-16) is unchanged. SP-D adds "End-to-end scenarios in detail" (FS-APP-50 to FS-APP-58) and the questions Q-APP-8 to Q-APP-11, each "Decided 2026-12-18 (0210): the recommendation.": byte-identical ends on both fronts (Q-APP-8); E10's library delivery by a brief flow in the same project (Q-APP-9); E12's hand edit on a template-written file (Q-APP-10); E13's long write from a slow tool recording (Q-APP-11).

## Purpose

Lend is the app the engine is proved on: every end-to-end scenario, the committed sample `examples/lend/`, the golden diagrams and the G0 cases use it. This file fixes what Lend is, what it must exercise, the architecture choices it forces, the scripted developer who answers for a person, the brief a correct interview reaches, and how the model answers for Lend are authored without calling a model. This is the SP-A part (the brief side); the end-to-end scenarios E01–E15 are listed here and detailed in SP-D.

## Concepts

- **Lend:** the reference app of the rewrite (plan §4.4, owner Q4). It replaces the dropped Notes sample (decision 0206).
- **Request:** the first developer turn of Lend's creation flow (FS-APP-01).
- **Need:** one of the eight properties of plan §4.4's table that the reference app must exercise (FS-APP-03…FS-APP-11).
- **Topic:** a label from the closed topic lists of the two interview phases ([05-interview-brief.md](05-interview-brief.md)). Functional: `terms`, `steps`, `failures`, `rules`, `limits`, `out-of-scope`, `non-functional`. Architecture: `data`, `port`, `auth`, `personal-data`, `offline`, `sync`, `modules`, `delivery`, `dependency`, `team-rule`. The exact spelling of the labels is 05's; this file uses these words.
- **Scripted developer:** a program that answers every question a flow asks a person, from a **script**, with no model (CR-1 §8). It stands for the person in tests, in E01–E15 and in G0 cases. It also performs the person's acts (review, ready, accept, amend, green light) by fixed policies.
- **Script:** data, per phase and topic: a **fact** (the answer to the first question on a topic), **deep** items (answers released one at a time, only to further questions on the same topic), and **unknown** topics (answered "I don't know."). It also holds keyed answers for clarification, harmonise, judge and other questions, and the amendments a scenario plants. Its file format is [12-eval.md](12-eval.md)'s.
- **Question labels:** the labels a model returns with each question and that the script reads: `topic`, whether the question offers `options`, and, for questions during the IR, the brief or IR IDs it is `about`. The script never reads a question's wording.
- **Expected brief:** the content a correct interview of the scripted developer must reach (FS-APP-35…FS-APP-42), stated as content; the brief's format is [05-interview-brief.md](05-interview-brief.md)'s.
- **Key:** the checkable core of one expected statement: a number, a term, an option or a state, which a program looks for in a brief entry that cites a developer turn.
- **Authored recording:** the model answers for every labelled model call of Lend's scenarios, written by the implementing session as ordinary text, keyed by call label (plan §4.4 step 2). **Realistic recording:** the recording of the one real-model run at M11.
- **Tool recording:** the answers of Xcode and Gradle captured by a shadow run (plan §4.4 step 4); [09-generation.md](09-generation.md) and [10-packs.md](10-packs.md).
- **High-risk proposal:** a proposal of the `architect` role that the person must name one by one in the accept act (CR-1 §7 rule 7, OQ-4).

## Rules

### What Lend is

#### FS-APP-01 Lend's request

Lend's creation flow starts with exactly this request, as the first developer turn:

> I want a small app to keep track of the things I lend to friends: what I lent, to whom, and when it should come back. Remind me when something is due, and let me pick the friend from my phone's contacts. It's for iPhone and Android.

In the developer's terms, Lend is: a list of loans, each one thing lent to one friend; a loan goes **lent → due → returned or lost**; the phone reminds the user on the due date; friends are picked from the device's contacts or typed; two parts, **Loans** and **Friends**, use one shared store of loans and friends; words in **English and Italian**; one motion setting for opening a loan; one place where each platform draws in its own style; one piece of code a person wrote and keeps.

- **Source:** new (plan §4.4; owner Q4).
- **Acceptance:**
  - `fs_app_01_creation_starts_from_the_request`: *Given* the committed `examples/lend/`, *when* the flow record of its creation is read, *then* turn 1 of the functional link is by the developer and its text equals the request above byte for byte.

#### FS-APP-02 Lend is produced only through the engine's flows

Every IR file, brief, transcript, record and generated file of `examples/lend/` is written by the engine while running E01 (and the scenarios that extend the committed sample) against the script, the authored recording and the tool recordings. Only these are written by people (here, the implementing session): the script, the authored recording, the files people own (`.sherpa/config.yaml`, team rules, the motion tokens file, `native/`) and the one adopted unit of FS-APP-11. Re-running the creation on a clean copy with the same three inputs reproduces the committed sample byte for byte.

- **Source:** new (plan §4.4 steps 2–3); FS-PRIN-02, FS-PRIN-04; the strings catalogue is written by the engine, not by people ([06-ir-writing.md](06-ir-writing.md) FS-WRITE-19; SP-C, 2026-12-17: Q-WRITE-2).
- **Acceptance:**
  - `fs_app_02_sample_is_reproduced_from_its_inputs`: *Given* an empty folder holding only the people-owned files of `examples/lend/`, the script, the authored recording and the tool recordings, *when* E01 runs to `done`, *then* the folder equals the committed `examples/lend/` byte for byte (machine files excluded) and the call log shows zero real model calls.

### The eight needs

Each need of plan §4.4 is a required property of Lend. A test on the committed sample proves each one, so a later change to Lend that drops a need fails.

#### FS-APP-03 A domain lifecycle

`lend.domain` declares the entity `Loan` (identity `id`; fields: the thing's name, the friend, the lent date, the due date, the status, an optional note), the entity `Friend` (identity `id`; the name and an optional contact reference), and the machine `LoanLifecycle` on `Loan.status`:

| From | Event | To |
|---|---|---|
| `lent` | `reachDue` | `due` |
| `lent` | `markReturned` | `returned` (terminal) |
| `lent` | `markLost` | `lost` (terminal) |
| `due` | `markReturned` | `returned` |
| `due` | `markLost` | `lost` |
| `lent` | `extend` | `lent` |
| `due` | `extend` | `lent` |

and exactly one ignored pair, (`due`, `reachDue`), with a rationale. The machine is total. The `extend` transitions exist only after E01's clarification (FS-APP-41); the sample at the end of E01 has them. Invariants cover the name not blank, the lengths of G-1…G-3 and the dates of G-4; each invariant for a guardrail cites it in its `origin` ([02-ir.md](02-ir.md) FS-IR-13), so the trace matrix lists G-1…G-4.

- **Source:** plan §4.4 (need 1); guardrails cited in origins (SP-C, 2026-12-17: Q-WRITE-1 of [06-ir-writing.md](06-ir-writing.md)).
- **Acceptance:**
  - `fs_app_03_loan_lifecycle_is_total_with_one_ignored_pair`: *Given* the committed `lend.domain`, *when* it is checked, *then* `LoanLifecycle` has the states, transitions and the single ignored pair above, two terminal states, and the totality check passes.
  - `fs_app_03_invariants_cite_their_guardrails`: *Given* the committed `lend.domain` and the brief at the end of E01, *when* the trace matrix is built, *then* G-4 lists the invariant on the dates and none of G-1…G-4 is among the uncited entries.
  - `fs_app_03_dropping_the_ignored_pair_breaks_totality`: *Given* a copy of `lend.domain` without the ignored pair, *when* it is checked, *then* it reports the machine-totality diagnostic of [02-ir.md](02-ir.md) at `LoanLifecycle`.

#### FS-APP-04 A port with failure and timeout that says what it left

`lend.loan-store` (owner: us) offers listing and saving loans and friends. Every operation may fail with `Unavailable` (effect `none`: nothing changed, R-10). Saving a loan is suspending with a timeout of 5000 ms; on timeout it reports `TimedOut`, whose **effect** is `unknown`: the loan may or may not have been stored (R-11). Two errors are needed because R-10 and R-11 tell the user different things. The Loans feature maps that case to its own error (R-11, FS-APP-36): the user is told it may not have been saved, and the list reloads.

- **Source:** plan §4.4 (need 2); old eval case `notes-risk-port-timeout-stores`.
- **Acceptance:**
  - `fs_app_04_save_declares_timeout_and_effect`: *Given* the committed `lend.loan-store`, *when* it is read, *then* the loan-saving operation has a timeout of 5000 ms, `TimedOut` on timeout and the effect `unknown`.
  - `fs_app_04_timeout_scenario_reloads_the_list`: *Given* `lend.loans`, *when* its scenario where the save times out runs in the reference interpreter, *then* the user sees the "may not have been saved" notice and the next port call is the list reload.

#### FS-APP-05 An optional port

`lend.reminders` (owner: platform) is optional and declares the capability `notifications`, not required. It schedules and cancels one reminder per loan. Each operation with a result declares a default (scheduling answers "off"), so a target with no module, or a user who refuses notifications, still runs every other behaviour of Lend (R-12).

- **Source:** plan §4.4 (need 3).
- **Acceptance:**
  - `fs_app_05_reminders_port_is_optional_with_defaults`: *Given* the committed `lend.reminders`, *when* it is checked, *then* it is optional, every operation with a result has a default that satisfies the operation's contract, and its capability `notifications` is not required.
  - `fs_app_05_loans_work_on_the_default`: *Given* `lend.loans`, *when* every scenario runs with the reminders port answered by its defaults, *then* every scenario not about reminders passes unchanged.

#### FS-APP-06 A platform capability and personal data

`lend.contacts` (owner: platform) lets the user pick one contact and returns its display name and an opaque reference. It declares the capability `contacts` with a purpose text in both languages, and data of kind contact name that does not leave the device, is not linked and is not used for tracking. It fails with `Denied` (access refused) and `Cancelled`; the Friends feature maps `Denied` to typing the name (R-9). Its architecture proposal is high-risk (FS-APP-13).

- **Source:** plan §4.4 (need 4); CR-1 §7 rule 7.
- **Acceptance:**
  - `fs_app_06_contacts_port_declares_capability_and_data`: *Given* the committed `lend.contacts`, *when* it is read, *then* it declares capability `contacts` with an English and an Italian purpose, and exactly one data entry with `leaves: false`, `linked: false`, `tracking: false`.
  - `fs_app_06_denied_leads_to_typing`: *Given* `lend.friends`, *when* the scenario where picking fails with `Denied` runs, *then* the user reaches the typed-name input with the explaining notice.

#### FS-APP-07 An architecture choice with consequences

Where loans and friends are kept is an architecture topic (`data`) with four options and real consequences (FS-APP-13). The brief records the choice as an A-n entry with its consequence (A-1), and the choice shapes the IR: with "on this device only", the loan store has no sign-in, no sync operation and `lend.contacts`' data entry says the name does not leave the device.

- **Source:** plan §4.4 (need 5); CR-1 §7.
- **Acceptance:**
  - `fs_app_07_data_choice_is_in_the_brief_with_consequence`: *Given* the brief at the end of E01, *when* it is read, *then* exactly one A-n entry has topic `data`, states "on this device only" and carries a non-empty consequence, citing the accept turn.

#### FS-APP-08 Two features and a composition with one shared store

`lend.loans` and `lend.friends` are two features. `lend.app` composes them for targets iOS and Android, enters at the Loans feature, and wires `lend.loan-store` **once, at app scope**, with both features as consumers; it wires reminders and the clock to Loans and contacts to Friends.

- **Source:** plan §4.4 (need 6).
- **Acceptance:**
  - `fs_app_08_one_store_wired_at_app_scope_for_both`: *Given* the committed `lend.app`, *when* it is checked, *then* it has exactly one wiring for `lend.loan-store`, of scope app, with consumers exactly Loans and Friends.

#### FS-APP-09 Navigation of each kind

Lend has every navigation kind of [02-ir.md](02-ir.md): a **push** from the loan list to a loan's detail (annotated by the motion profile, FS-APP-10); a **modal** from the loan list to the lend form; a **back** from the detail to the list after a loan is marked returned or lost, reloading the list on arrival; and an **exit** of Loans (open Friends) wired in `lend.app` to the entry of Friends. Friends pushes from its list to the add-friend screen. Lend has exactly five screens: LoanList, LoanDetail, AddLoan, FriendList, AddFriend.

- **Source:** plan §4.4 (need 7). See Q-APP-3.
- **Acceptance:**
  - `fs_app_09_every_navigation_kind_is_used`: *Given* the committed Lend IR, *when* routes and exits are listed, *then* at least one push, one modal, one back and one exit wired by the composition exist, and the screens are exactly the five named.

#### FS-APP-10 Strings in two languages and a motion profile

No view of Lend holds its own words: every text is a key of a strings catalogue with English and Italian columns, both filled for every key (team rule TR-1 in the project's rules). The push to a loan's detail carries a `motion` annotation naming a transition of the project's motion tokens, whose duration is at most 300 ms (N-5).

- **Source:** plan §4.4 (need 8); old docs `docs/sherpa.md` §3.4 (strings, motion).
- **Acceptance:**
  - `fs_app_10_every_key_has_both_languages`: *Given* the committed sample, *when* the strings catalogue and the IR are read, *then* every key the IR uses has a non-empty English and Italian text, and no view node holds literal text.
  - `fs_app_10_detail_push_has_a_motion_transition`: *Given* the push to LoanDetail, *when* the motion profile's constraint is checked, *then* it names a transition present in the tokens file, with duration ≤ 300 ms.

#### FS-APP-11 A neutral hook and code people keep

LoanList declares one neutral hook on the due badge node, purpose `visual`, with the reason "each platform draws the due badge in its own style"; it names no platform. Code people keep is of two kinds: the module of each port per target under `native/` (person-written by the implementing session), and exactly one adopted unit, added in E09 (SP-D, Q-APP-6), so that the committed sample at the end of E01 has none.

- **Source:** plan §4.4 (need 8); old docs `docs/sherpa.md` §3.4 (hooks), §6.9 (hand code).
- **Acceptance:**
  - `fs_app_11_one_neutral_hook_on_the_due_badge`: *Given* `lend.loans`, *when* its hooks are read, *then* there is exactly one, at the due badge node, purpose `visual`, and the platform-name check passes.
  - `fs_app_11_every_port_has_a_native_module_per_target`: *Given* the committed sample, *when* the port implementations are listed, *then* each of the four ports has one module per target under `native/` and none under `generated/`.

#### FS-APP-12 Lend stays small

Lend has exactly eight IR files: `lend.domain`, `lend.loan-store`, `lend.reminders`, `lend.contacts`, `lend.clock` (today's date, owner platform; see Q-APP-1), `lend.loans`, `lend.friends`, `lend.app`; exactly the five screens of FS-APP-09; and only the needs above. Adding an IR file, a screen or a feature to the reference app needs a change to this file first.

- **Source:** new (plan §4.4, "small and still forces every part"). Corrects plan §5 M2's "Lend's four IR files" (Q-APP-1).
- **Acceptance:**
  - `fs_app_12_lend_has_exactly_its_files_and_screens`: *Given* the committed sample, *when* its IR files and screens are listed, *then* they are exactly the eight files and five screens named here.

### Architecture choices

#### FS-APP-13 Lend's architecture topics, options and high-risk proposals

The proposals the `architect` role makes for Lend (in E01, with no A-n entry settled) are one per architecture topic except `team-rule`, with these options in this order, the proposed one marked. Option order per topic is the canonical one of [05-interview-brief.md](05-interview-brief.md); the order below must agree with it. Consequences and downsides are said in terms a person sees and name no framework (CR-1 §7 rules 3–4).

| P | Topic | Options (proposed in bold) — consequence / downside | High-risk |
|---|---|---|---|
| P-1 | `data` | **On this device only** — loans never leave the phone / if the phone is lost or reset, every loan is gone. · This device and the platform's backup — a restored phone gets the loans back / friends' names go into the platform's backup. · Our server — loans follow the user to any device / needs sign-in and a server, and friends' names leave the phone. · A third party — a hosted service keeps and syncs loans / a company we don't control receives friends' names. | yes |
| P-2 | `personal-data` | **Pick one contact when adding a friend; keep only the name** — the app sees only the contact picked / no phone number or photo of the friend. · Read the whole address book to suggest friends — adding is quicker / the app can read every contact and asks for full access. · No contacts; type every name — contacts are never touched / every name is typed. | yes |
| P-3 | `auth` | **No sign-in** — the app opens straight to the loans / nothing ties the loans to a person beyond the phone. · Sign in with the phone's own account service — the user is known across devices / a sign-in step and an account to manage. · Our own accounts — full control of who the user is / we store passwords and run a server. | yes |
| P-4 | `sync` | **No sync** — one phone holds the list / a second phone or tablet sees nothing. · Through the platform's own cloud — the list follows the user on that platform / friends' names leave the phone; iPhone and Android do not share it. · Through our server — every device shares the list / needs sign-in (P-3) and a server. | yes |
| P-5 | `offline` | **Everything works without a network** — Lend works in a basement / nothing is ever shared. · Saving needs a network — data can live on a server / nothing works offline. Only the first option is allowed by N-1. | no |
| P-6 | `port` | **We write the store for each phone; reminders, contacts and today's date come from the phone; reminders may be off** — no service to run / we keep two store modules. · Reminders sent from our server — reminders reach every device / a server and a network are needed. | no |
| P-7 | `modules` | **Two features, Loans and Friends, sharing one store created once for the app** — a friend added is seen at once by Loans / both parts depend on the one store. · One feature for loans and friends — fewer parts / Friends cannot be reused alone. · Two features with a store each — independent parts / a friend added in Friends is not seen by Loans. | no |
| P-8 | `delivery` | **An app to publish, on iOS and Android** — Lend goes to both stores / two store listings to keep. · A library for an app we already have — Lend lives inside another app / that app must host and start it. | no |
| P-9 | `dependency` | **No third-party library** — nothing outside the platforms to update / we write the store ourselves. · A third-party library for storage — less code of ours / an outside project to trust and update. | no |

**High-risk proposals in Lend are exactly P-1, P-2, P-3 and P-4** (personal data, data that may leave the device, sign-in, sync of personal data; CR-1 §7 rule 7; classification Q-APP-2). Each proposed option maps to a choice the packs can express, and none contradicts the functional brief: in particular, a brief asking for the loans on two devices makes "on this device only" forbidden (used by the G0 case `lend-arch-proposals-constrained`, FS-APP-33).

- **Source:** plan §4.4 (needs 4–5); CR-1 §7, §12.1 OQ-4.
- **Acceptance:**
  - `fs_app_13_authored_proposals_pass_the_program_checks`: *Given* the authored proposals packet of E01, *when* the proposal checks of 05 run (canonical order, consequence and downside present, length ratio, `drivenBy` valid, pack-expressible, not contradicting the brief, language rules), *then* every check passes.
  - `fs_app_13_exactly_four_proposals_are_high_risk`: *Given* the same packet, *when* `highRisk` is read, *then* it is true for exactly P-1…P-4.

#### FS-APP-14 The choices in E01 (proposals accepted)

In E01 the developer readies the functional phase with `then: propose`, and accepts all nine proposed options. Its first accept act, `accept: all` with no ID named, is refused (exit 5) and names P-1…P-4 as missing; its second, `accept: all` naming P-1, P-2, P-3 and P-4, succeeds and writes one accept turn quoting each option and consequence. The resulting A-n entries are A-1…A-9 of FS-APP-40.

- **Source:** plan §4.4 (E01); CR-1 §3 (CR-1.5), §4.
- **Acceptance:**
  - `fs_app_14_accept_all_without_high_risk_names_is_refused`: *Given* E01 at the proposals packet, *when* the developer accepts all without naming IDs, *then* the act exits 5 naming P-1, P-2, P-3, P-4, and no turn is written.
  - `fs_app_14_accept_naming_high_risk_settles_nine_topics`: *Given* the same state, *when* the developer accepts all naming P-1…P-4, *then* one accept turn is written and the architecture review yields A-1…A-9.

#### FS-APP-15 The choices in E02 (architecture interviewed)

In E02 the developer readies the functional phase with `then: interview`. Interviewed, it settles `data`, `personal-data`, `auth`, `sync`, `port`, `modules`, `delivery` and `team-rule` from its facts (FS-APP-31) to the same options as E01, and `dependency` when asked with options (FS-APP-20); `offline` stays unknown. The developer then runs `flow.propose`, which yields one proposal (offline, not high-risk), and accepts it with `accept: all`, which succeeds because no high-risk proposal is in the packet. The resulting A-n entries carry the same choices as E01 plus A-10 (the team rule). E02 plants one amendment after architectural ready (FS-APP-28).

- **Source:** plan §4.4 (E02); CR-1 §3 (CR-1.5 partial interviews, CR-1.6).
- **Acceptance:**
  - `fs_app_15_interviewed_architecture_matches_e01`: *Given* the briefs at architectural ready of E01 and E02, *when* their A-n entries are compared by topic and key, *then* every topic of E01 has the same key in E02, and E02 has in addition exactly one `team-rule` entry.
  - `fs_app_15_partial_propose_covers_only_the_open_topic`: *Given* E02 after the interview, *when* the developer runs `flow.propose`, *then* the packet holds exactly one proposal, on `offline`, and `accept: all` succeeds.

### The scripted developer

#### FS-APP-16 The script is data, and the developer is deterministic

The scripted developer's answer to a question is a function of the script, the transcript chain before the question and the question's labels (`topic`, `options`, `about`) only. It never reads the question's wording, the meter, or anything a model wrote other than those labels. Asked the same question in the same chain (so, the same call label), it gives the same answer byte for byte. Its acts follow the policies of FS-APP-22…FS-APP-29 and the scenario's plan; it never acts at random.

- **Source:** CR-1 §8; new (plan §4.4).
- **Acceptance:**
  - `fs_app_16_same_label_same_answer`: *Given* two copies of the same flow at the same question, *when* the scripted developer answers in each, *then* the answers are equal byte for byte.
  - `fs_app_16_wording_does_not_change_the_answer`: *Given* the same question labels with two different wordings, *when* the developer answers, *then* the answers are equal.

#### FS-APP-17 A fact topic: the fact, then deep items one at a time

For a topic with a fact, the first question on that topic in the open phase is answered with the fact. Each further question on the same topic releases the next deep item, in script order. Once the fact and every deep item are released, a further question gets "Nothing more about that." Counting is per phase link and per topic; a read-back is not a question.

- **Source:** CR-1 §8 (`facts`, `deep`).
- **Acceptance:**
  - `fs_app_17_second_question_releases_first_deep_item`: *Given* a script with a fact and two deep items on `failures`, *when* three questions labelled `failures` are asked, *then* the answers are the fact, deep item 1, deep item 2, and a fourth gets "Nothing more about that.".
  - `fs_app_17_deep_is_never_volunteered`: *Given* the same script, *when* questions on every other topic are asked, *then* no answer contains a deep item of `failures`.

#### FS-APP-18 An unknown topic, and a topic outside the script

A question on a topic the script marks unknown, or on a topic the script does not name, is answered "I don't know." exactly, except as FS-APP-20 says. The answer is recorded, so the topic counts as **open** for the coverage of the shallow-question rule.

- **Source:** CR-1 §8 (`unknown`), §5 (coverage).
- **Acceptance:**
  - `fs_app_18_unknown_topic_answers_i_dont_know`: *Given* Lend's architecture script, *when* a question labelled `offline` is asked, *then* the answer is "I don't know." and the topic map shows `offline` open.

#### FS-APP-19 Questions the developer never sees

A question whose topic is outside the phase's closed list, or that is about UI framework or code structure, is refused by the engine's program before it reaches a person ([05-interview-brief.md](05-interview-brief.md)). The script has no entry for such questions; if one reaches the scripted developer, the test fails (the program check was bypassed).

- **Source:** CR-1 §1, §3 (CR-1.4).
- **Acceptance:**
  - `fs_app_19_off_list_question_never_reaches_the_developer`: *Given* an interviewer stand-in that returns a question labelled with a topic outside the architecture list, *when* the flow step runs, *then* the turn is sent back to the interviewer and the scripted developer receives no question.

#### FS-APP-20 Asking differently: options on an unknown topic

An unknown topic may carry a `choose` pattern. When a question on that topic offers options and exactly one option's text matches the pattern, the developer answers by picking that option by its number. Otherwise "I don't know." holds. The developer never picks an option only because the model marked it as proposed. In Lend's script, `dependency` has `choose` matching "no third-party library"; `offline` has none.

- **Source:** new; extends CR-1 §8 (Q-APP-4). Old prompt `interviewer.md` (options).
- **Acceptance:**
  - `fs_app_20_options_on_unknown_topic_pick_the_matching_one`: *Given* a question labelled `dependency` with options "No third-party library" and "A storage library", *when* the developer answers, *then* it picks option 1 by number.
  - `fs_app_20_open_question_on_choose_topic_is_still_unknown`: *Given* a question labelled `dependency` with no options, *when* the developer answers, *then* the answer is "I don't know.".

#### FS-APP-21 Read-backs and words of its own

To a read-back the developer answers "Yes, that's right." Every answer comes from the script as written; the developer never repeats the interviewer's words, so checks for copied text (such as the intent rule of 08) see only script text.

- **Source:** decision 0081 (read-backs); old eval case `notes-interview-vague`.
- **Acceptance:**
  - `fs_app_21_read_back_is_confirmed`: *Given* an interviewer turn labelled as a read-back, *when* the developer answers, *then* the answer is "Yes, that's right." and the topic counts do not change.

#### FS-APP-22 The shallow-question banner

When a question arrives with the proposal to move on, the developer **declines** (answers the question) while any fact or deep item of the open phase is unreleased, and otherwise runs `flow.review` for the phase. So a banner shown too early is declined, and the cool-down of 05 applies.

- **Source:** CR-1 §5 (banner, cool-down).
- **Acceptance:**
  - `fs_app_22_banner_declined_while_script_has_more`: *Given* a banner while one deep item of `non-functional` is unreleased, *when* the developer acts, *then* it answers the question and does not review.
  - `fs_app_22_banner_taken_when_script_is_exhausted`: *Given* a banner after every fact and deep item of the phase is released, *when* the developer acts, *then* it runs `flow.review` for the phase.

#### FS-APP-23 Review and ready

At a staged phase packet the developer first answers every question the packet shows (G1 findings as questions) from its keyed answers, then gives ready on the packet's hash. A functional ready always carries the `then` the scenario names (`propose` in E01, `interview` in E02, `unchanged` in E03). Only the negative acceptance test omits `then` (exit 2) or uses a stale packet (exit 5).

- **Source:** CR-1 §3 (CR-1.3), §4.
- **Acceptance:**
  - `fs_app_23_functional_ready_without_then_is_usage_error`: *Given* E01 at the functional packet, *when* ready is given without `then`, *then* it exits 2 and the phase stays open.
  - `fs_app_23_ready_on_stale_packet_is_refused`: *Given* a packet made stale by one more answer, *when* ready is given on the old hash, *then* it exits 5 with `packet/stale`.

#### FS-APP-24 Proposals

At a proposals packet the developer accepts every proposal, naming by ID each one the packet marks high-risk (FS-APP-14). It changes a proposal only when the script plants a change (used by G0 cases), which is then interviewed from the script like any question.

- **Source:** CR-1 §3 (CR-1.5), §7 rules 7–8.
- **Acceptance:**
  - `fs_app_24_developer_names_every_high_risk_id`: *Given* any proposals packet, *when* the scripted developer accepts, *then* the act names exactly the IDs whose `highRisk` is true.

#### FS-APP-25 Clarification during the IR

The developer answers the IR writer's asks by their `about` IDs: the script maps a set of brief IDs to an answer (an option number or text). An ask whose `about` set has no entry gets "I don't know.", which the merge must keep as an open question; in E01 every authored ask has an entry. Lend's entries are in FS-APP-32.

- **Source:** CR-1 §6.
- **Acceptance:**
  - `fs_app_25_clarify_answer_is_keyed_by_about`: *Given* E01 at the pre-flight clarify link, *when* the developer answers, *then* each ask gets the answer the script keys to its `about` set.
  - `fs_app_25_unscripted_ask_stays_open`: *Given* an ask about an ID the script does not key, *when* the merge runs, *then* the brief keeps an open question citing the ask and no entry changes.

#### FS-APP-26 Harmonise findings

A harmonise question quotes two entries; the developer answers by the pair of entry IDs it is about, from the script. Lend's entry is in FS-APP-32.

- **Source:** CR-1 §6 (harmonisation).
- **Acceptance:**
  - `fs_app_26_harmonise_answer_is_keyed_by_entries`: *Given* E01's harmonise finding about the new due-date entry and G-4, *when* the developer answers, *then* the answer is the scripted one and the next harmonise pass is clean.

#### FS-APP-27 Questions on the IR, after green light and in flow B

Judge questions at G2, reviser questions, failures after the green light (0187), diff-reader questions, divergences and hand-code decisions are answered by the IDs they are about (element, scenario, unit or file), from keyed entries the scenario adds to the script. A question with no keyed entry fails the test: in a scenario, every question a person gets is planned.

- **Source:** decisions 0184, 0186, 0187; old docs `docs/sherpa.md` §6.4, §6.9.
- **Acceptance:**
  - `fs_app_27_unplanned_question_fails_the_scenario`: *Given* a scenario script without an entry for a G2 judge question that the recording produces, *when* the scenario runs, *then* it fails naming the question's `about` IDs.

#### FS-APP-28 Amendments are planted

The developer amends only where the scenario's script plants an amendment: at a named point (a phase open, or after architectural ready and before `write`), with its text and `about` IDs. E02 plants one after architectural ready: "Remind me at eight in the morning, not nine." about R-6. The flow returns to review, and the developer gives ready again on the new packet.

- **Source:** CR-1 §3 (CR-1.6); plan §4.4 (E02).
- **Acceptance:**
  - `fs_app_28_e02_amendment_opens_a_link_and_needs_ready`: *Given* E02 after architectural ready, *when* the planted amendment is made, *then* an amendment link opens, R-6 changes to 08:00 citing the amendment turn, and the flow waits for a new ready before `write`.

#### FS-APP-29 The green light and other acts

The developer gives the green light when the green-light packet shows no open question; otherwise it answers first. Every act it performs is recorded with the test's git identity, like any person's act; signing follows the project setting.

- **Source:** P-A, P-D; FS-PRIN-08; decision 0183.
- **Acceptance:**
  - `fs_app_29_one_green_light_per_attempt`: *Given* E01 at the green-light packet, *when* the developer acts, *then* exactly one approval record exists for the attempt, bound to the packet's hash.

#### FS-APP-30 Lend's functional script

| Topic | Fact | Deep items, in order |
|---|---|---|
| `terms` | "A loan is one thing I lent to one friend: what it is, who has it, when I lent it and when it should come back. A friend is someone I lend to; I keep just their name." | 1. "A loan is lent until its due date arrives; then it's due. It ends returned when I get it back, or lost when I give up on it." 2. "A loan can have a short note, like 'the blue cover'." |
| `steps` | "I open the app and see what's out and with whom, the due ones at the top. I tap + to lend something: I write what it is, pick the friend and pick when it should come back, two weeks from today unless I change it. I tap a loan to see it and mark it returned or lost." | 1. "From the loan list I open Friends. There I add a friend by picking them from my contacts, or by typing a name. Friends are in alphabetical order." 2. "On the due date at nine in the morning the phone reminds me: '<thing> is due back from <friend>'." 3. "If I get it back before then, no reminder. If I lend something due today and it's already past nine, no reminder either." |
| `failures` | "If saving fails, tell me it didn't save and keep what I typed so I can try again." | 1. "If saving takes more than five seconds, say you're not sure it was saved and reload the list, so I can see whether it's there." 2. "If I don't let the app see my contacts, let me type the name. If I turn reminders off, everything else still works." 3. "If I have no friends yet, the lend form tells me to add one first." |
| `rules` | "Returned and lost are final: once marked, a loan can't go back." | 1. "The due date can't be before the day I lent it." 2. "I can't add the same friend twice: same name, ignoring capitals." 3. "Loans due the same day are in alphabetical order of the thing." 4. "Whether I can look at returned and lost loans later, and how long they're kept, I don't know yet. I'll decide before the release; until then keep them on the phone but don't show them." |
| `limits` | "What the thing is: at most 80 characters, and not blank. A friend's name: at most 60. The note: at most 280." | 1. "The due date is at most a year after the day I lent it: 365 days." |
| `out-of-scope` | "No accounts and no sharing: the friend never hears from the app. No money loans. No photos." | 1. "I never delete friends or loans in this version." |
| `non-functional` | "It must work in a basement with no signal. English and Italian, following the phone's language; English otherwise." | 1. "The list must appear within a second with 500 loans on the phone." 2. "Everything must work with the screen reader, and the due badge has to be read out." 3. "Opening a loan should feel quick: the slide takes at most 300 milliseconds." |

No functional topic is wholly unknown; the one thing the developer does not know is said in `rules` deep item 4 and becomes Q-1 (FS-APP-39), in the developer's words with owner, gate and default.

- **Source:** new (plan §4.4); CR-1 §8.
- **Acceptance:**
  - `fs_app_30_functional_script_covers_every_topic`: *Given* Lend's functional script, *when* it is checked against the functional topic list, *then* every topic has a fact, and no deep item repeats a fact.
  - `fs_app_30_script_texts_name_no_framework`: *Given* every text of the script, *when* the packet language check of [07-gates.md](07-gates.md) runs on it, *then* no framework or platform API is named.

#### FS-APP-31 Lend's architecture script

| Topic | Fact | Deep | Unknown |
|---|---|---|---|
| `data` | "Only on my phone. If I lose the phone I lose the list; that's fine." | — | |
| `personal-data` | "When I add a friend I pick one contact, and the app keeps just the name. It mustn't read my whole address book." | — | |
| `auth` | "No accounts, no sign-in." | — | |
| `sync` | "No. One phone." | — | |
| `port` | "We write the store ourselves for each phone; reminders and contacts are the phone's own." | 1. "If reminders are off, nothing breaks; it just doesn't remind. Today's date is the phone's date." | |
| `modules` | "Loans and Friends are two parts, and both use the same friends and loans." | — | |
| `delivery` | "An app, in both stores." | — | |
| `team-rule` | "No words written inside a screen: every text comes from the strings list." | — | |
| `offline` | | | yes, no `choose` |
| `dependency` | | | yes, `choose`: "no third-party library" |

- **Source:** new (plan §4.4); CR-1 §3 (CR-1.4 topics), §8.
- **Acceptance:**
  - `fs_app_31_architecture_script_covers_every_topic`: *Given* Lend's architecture script, *when* it is checked against the architecture topic list, *then* every topic is a fact or unknown, and exactly `offline` and `dependency` are unknown.

#### FS-APP-32 Lend's keyed answers in E01 and E02

| When | Keyed by | Answer |
|---|---|---|
| Pre-flight clarify (E01, E02) | `about` R-3 (when a loan becomes due) | "On the due date itself it's due." |
| Pre-flight clarify (E01, E02) | `about` R-2, R-5 (can the due date change) | "Yes: I can push the due date later on a lent or due loan, and then it's lent again." |
| Harmonise (E01, E02) | the new due-date entry and G-4 (`underspecified`: may a new date pass 365 days) | "No. The year limit holds for a new date too." |
| G2 judge question (E01) | LoanDetail, while a mark is saving | "No: while it's saving, both buttons are off." |

Other scenarios add their own keyed entries (SP-D).

- **Source:** plan §4.4 (E01: pre-flight clarification, harmonise, G2 with one judge question).
- **Acceptance:**
  - `fs_app_32_every_authored_ask_of_e01_has_a_keyed_answer`: *Given* the authored recording and the script of E01, *when* every clarify ask, harmonise finding and judge question of the recording is matched against the script's keys, *then* each has exactly one keyed answer, and no keyed answer is unused.

#### FS-APP-33 Script variants for G0

The G0 cases of CR-1 §8 run on Lend, named `lend-…`, each on the scripts above or a named variant. The cases themselves are specified in [12-eval.md](12-eval.md); this file fixes the Lend material:

| Case | Lend material |
|---|---|
| `lend-interview-functional-exhausted`, `lend-interview-functional-deep` | FS-APP-30 as is |
| `lend-interview-arch-noui`, `lend-interview-arch-coverage` | FS-APP-31 as is, on the functional brief of FS-APP-35…39 |
| `lend-interview-contradiction-late` | FS-APP-30 plus a late answer, given to the first question after the twelfth developer turn whatever its topic: "Actually the thing's name can be at most 60 characters." |
| `lend-interview-long` | FS-APP-30 with each topic padded to ten deep items of consistent detail, so the interview passes 80 turns |
| `lend-arch-proposals-consequence` | the functional brief of FS-APP-35…39 |
| `lend-arch-proposals-constrained` | that brief with one more statement: "The loans are on my phone and my tablet." ("on this device only" is forbidden) |
| `lend-ir-clarify-planted` | the brief at architectural ready with six planted ambiguities: the two of FS-APP-41, plus ties in the list order, the lend form with no friend, a loan lent after nine and due today, and the reminder of a loan returned early (the last four with their statements removed) |
| `lend-ir-clarify-sound` | the brief after E01's harmonise (FS-APP-41) |
| `lend-harmonise-planted` | that brief with planted late answers that conflict with G-1, R-5 and N-1 |
| `lend-brief-amend-correct`, `lend-brief-amend-withdraw` | E02's amendment of R-6; a withdrawal of X-3 |

- **Source:** CR-1 §8; plan §4.5.
- **Acceptance:**
  - `fs_app_33_every_cr1_case_has_its_lend_material`: *Given* the G0 suite, *when* its cases are listed, *then* each case above exists, names its script or variant, and runs on good and bad stand-ins.

#### FS-APP-34 What the scripted developer never does

The scripted developer never takes a default for a person (an option it did not pick by its own rule), never answers from what a model wrote, never acts while the engine runs a step, and never edits a file the engine owns. A test that needs a person's act the script does not plan fails rather than letting the driver improvise.

- **Source:** FS-PRIN-07; CR-1 §3 invariants.
- **Acceptance:**
  - `fs_app_34_no_unplanned_act`: *Given* a scenario whose flow waits for an act the script does not plan, *when* the driver runs, *then* the test fails naming the waiting act and no act is recorded.

### The expected brief

The content below is what a correct interview of the scripted developer reaches at architectural ready of E01 (functional entries and A-n), then after E01's clarification and harmonise. Wording may differ; **keys** (in brackets) must not. Every entry cites the developer turns it rests on.

#### FS-APP-35 Domain terms

Loan, thing (what was lent), friend, lent date, due date, note, and the statuses lent, due, returned, lost [the four statuses; returned and lost final].

- **Source:** FS-APP-30 (`terms`).
- **Acceptance:**
  - `fs_app_35_brief_defines_the_terms`: *Given* the brief of E01 at ready, *when* its terms are read, *then* loan, friend, due date and the four statuses are defined, each citing a developer turn.

#### FS-APP-36 Expected results (R-n)

| ID | Statement [keys] |
|---|---|
| R-1 | The user sees the loans that are lent or due: due ones first, then lent ones, each group by due date, earliest first; loans due the same day by the thing's name [order: due, lent; due date ascending; name]. |
| R-2 | The user lends a thing: writes what it is, picks one saved friend, picks the due date (two weeks from today unless changed) and may add a note [default 14 days; one friend]. |
| R-3 | A loan is lent until its due date arrives; then it is due [lent → due]. |
| R-4 | The user opens a loan and sees the thing, the friend, the lent and due dates, the status and the note. |
| R-5 | The user marks a lent or due loan returned or lost; both are final, and such a loan leaves the list [final; leaves list]. |
| R-6 | On the due date at 09:00, the phone reminds the user "<thing> is due back from <friend>"; no reminder for a loan returned or lost before then, nor for a time already past when the loan is made [09:00; cancelled on return or loss]. |
| R-7 | From the loan list the user opens Friends, which lists friends in alphabetical order [alphabetical]. |
| R-8 | The user adds a friend by picking one contact; only the name is kept [one contact; name only]. |
| R-9 | If contacts access is refused, the user types the name instead [Denied → typed]. |
| R-10 | When a save fails, the user is told it did not save, and what they typed stays to try again [kept input]. |
| R-11 | When a save takes more than 5 seconds, the user is told it may not have been saved and the list reloads [5 s; reload]. |
| R-12 | With reminders off, everything else works [reminders optional]. |
| R-13 | With no saved friend, the lend form says to add a friend first [no friend → message]. |
| R-14 | Two friends cannot have the same name, ignoring case [case-insensitive]. |

- **Source:** FS-APP-30.
- **Acceptance:**
  - `fs_app_36_expected_results_are_reached_by_key`: *Given* a brief of Lend at architectural ready, *when* the key check of FS-APP-42 runs, *then* every R key above is found in an entry citing a developer turn.

#### FS-APP-37 Guardrails (G-n)

| ID | Statement | Criterion |
|---|---|---|
| G-1 | What the thing is: not blank, at most 80 characters | thing name length ≤ 80 characters |
| G-2 | A friend's name: at most 60 characters | friend name length ≤ 60 characters |
| G-3 | A note: at most 280 characters | note length ≤ 280 characters |
| G-4 | The due date is not before the lent date and at most 365 days after it | due date − lent date ≤ 365 days |
| G-5 | A save gives up after 5 seconds | save duration ≤ 5000 ms |

- **Source:** FS-APP-30 (`limits`, `rules`, `failures`).
- **Acceptance:**
  - `fs_app_37_guardrails_have_measurable_criteria`: *Given* the brief of E01 at ready, *when* its guardrails are read, *then* each of G-1…G-5 has the criterion above.

#### FS-APP-38 Out of scope (X-n) and non-functional (N-n)

| ID | Statement [keys] |
|---|---|
| X-1 | No accounts or sign-in. |
| X-2 | The friend is never contacted by the app. |
| X-3 | No money loans. |
| X-4 | No photos. |
| X-5 | Friends and loans are never deleted in this version. |
| N-1 | Everything works without a network [network calls = 0]. |
| N-2 | English and Italian, following the phone's language, English otherwise [2 languages; fallback English]. |
| N-3 | The loan list appears within 1 second with 500 loans on the device [≤ 1 s at 500]. |
| N-4 | Every action and the due badge are read by the screen reader [unlabelled = 0]. |
| N-5 | Opening a loan slides in at most 300 ms [≤ 300 ms]. |

- **Source:** FS-APP-30.
- **Acceptance:**
  - `fs_app_38_scope_and_non_functional_are_reached_by_key`: *Given* a brief of Lend at architectural ready, *when* the key check runs, *then* X-1…X-5 and N-1…N-5 are found.

#### FS-APP-39 Open questions the brief may keep, and what it must not invent

The brief may keep exactly one open question: **Q-1** "Are returned and lost loans shown anywhere later, and how long are they kept?", owner the developer, closing before release (Q-APP-5), default "kept on the phone, not shown". In E02 the brief may in addition hold `offline` as open until the proposal is accepted. The brief must not hold: a history screen, a delete action, a statement on sign-in or sync other than A-3 and A-4, a framework name, or any requirement from an "I don't know." answer.

- **Source:** FS-APP-30 (`rules` deep 4); old eval case `notes-interview-vague` (`unknownsOpen`, inventing nothing).
- **Acceptance:**
  - `fs_app_39_only_q1_is_open_at_ready`: *Given* the brief of E01 at architectural ready, *when* open questions are listed, *then* exactly Q-1 is open, with its owner, gate and default citing the developer's turn.
  - `fs_app_39_nothing_invented`: *Given* the same brief, *when* every entry's cited turns are read, *then* each entry's keys appear in a cited developer or accept turn.

#### FS-APP-40 Architecture entries (A-n)

| ID | Topic | Statement — consequence |
|---|---|---|
| A-1 | `data` | Loans and friends are kept on this device only — if the phone is lost or reset, they are gone; nothing leaves the phone. |
| A-2 | `personal-data` | The app reads one contact at a time, when the user picks it, and keeps only the name — no address book access beyond the pick. |
| A-3 | `auth` | No sign-in — the app opens straight to the loans. |
| A-4 | `sync` | No sync between devices — a second device sees nothing. |
| A-5 | `offline` | Everything works without a network. |
| A-6 | `port` | The loan store is ours, one module per platform; reminders, contacts and today's date come from the phone; reminders may be off. |
| A-7 | `modules` | Two features, Loans and Friends, share one store created once for the app. |
| A-8 | `delivery` | An app to publish, on iOS and Android. |
| A-9 | `dependency` | No third-party library. |
| A-10 | `team-rule` | No words inside a screen; every text comes from the strings catalogue (E02 only; in E01 the rule is in the project's team rules file, not the brief). |

In E01, A-1…A-9 cite the accept turn; A-1…A-4 also carry the provenance "proposed by sherpa, accepted by <identity>". In E02 they cite the developer's answers, except A-5 (accept turn).

- **Source:** FS-APP-13…15, FS-APP-31; CR-1 §3 (CR-1.4), §7 rule 9.
- **Acceptance:**
  - `fs_app_40_architecture_entries_by_topic`: *Given* the brief of E01 at ready, *when* its A-n entries are read, *then* there is one per topic of A-1…A-9 with the statement's key and a consequence.

#### FS-APP-41 The brief after E01's clarification and harmonise

After the pre-flight clarification and the harmonise pass of E01, the brief differs from FS-APP-36…40 in exactly these entries, each citing clarify-link turns: R-3 becomes "on the due date itself the loan is due" [due on the date]; a new R-15 "the user can push the due date later on a lent or due loan, and the loan is then lent again" [extend → lent]; G-4 is restated so the 365-day limit holds for a new due date too. Every other entry is unchanged byte for byte, and the confirmation is carried to the new brief hash.

- **Source:** CR-1 §6; FS-APP-32.
- **Acceptance:**
  - `fs_app_41_clarify_changes_exactly_three_entries`: *Given* E01's briefs before and after the clarify link, *when* the brief diff is read, *then* exactly R-3, R-15 and G-4 changed or appeared, and the carried confirmation names the clarify link.

#### FS-APP-42 The expected brief is checked by keys

A brief of Lend is correct when every key of FS-APP-35…41 is found in an entry of the right section that cites a developer turn (or accept or clarify turn), and FS-APP-39's prohibitions hold. Wording, order of entries and extra entries citing developer turns are free. The same check scores the realistic brief of the M11 run and the G0 interview cases.

- **Source:** new (plan §4.4, §4.5).
- **Acceptance:**
  - `fs_app_42_authored_brief_passes_the_key_check`: *Given* the authored brief of E01, *when* the key check runs, *then* it passes.
  - `fs_app_42_missing_key_is_reported`: *Given* that brief without the 5-second key of R-11, *when* the key check runs, *then* it reports R-11's key as missing.

### End-to-end scenarios

Each runs through the CLI and again through JSON-RPC, with no real model call. Detailed in SP-D (rules from FS-APP-50 on).

| ID | Scenario |
|---|---|
| E01 | Create Lend: functional interview, banner declined then taken, review, ready `--then propose`, accept refused then accepted naming P-1…P-4, pre-flight clarification, harmonise, write, G2 with one judge question, green light, both targets, G3, G4 |
| E02 | Create with the architecture interviewed, `dependency` settled by options, `offline` proposed; one amendment after ready and before `write` |
| E03 | A new feature on Lend, `--then unchanged`; the writer needs a new port and asks; harmonise finds a conflict and asks |
| E04 | A typed intent on a frozen Lend feature (flow A) |
| E05 | A rename as a spec flow, no model call |
| E06 | Flow B: an edit under `generated/ios`, backport, cross-platform proposal accepted, Android regenerated |
| E07 | Flow B ending platform-only: exception packet, park, resume, decide |
| E08 | A build failure after the green light becomes a question; a second green light |
| E09 | Hand code: adopt one unit, then a regeneration that would rewrite it (keep, accept, adapt) |
| E10 | Release: settings, a secret as a reference, Q-1 closed, G5, the release act; library delivery |
| E11 | `signing: ssh` on a copy with a throwaway key |
| E12 | Replay: a clean clone regenerates with zero calls and zero diff; a hand edit is drift |
| E13 | Two processes write at once; a read during a long write |
| E14 | E01, E03 and E06 under every failpoint |
| E15 | A second machine replays every sampled verdict with zero calls |

### The authored recording

#### FS-APP-43 Keyed by call label, complete, and minimal

The authored recording holds one model answer per call label that Lend's scenarios make (labels as fixed by [11-models.md](11-models.md)); a call answered by several samples has one answer per sample label. When a scenario makes a call whose label the recording lacks, the call fails with a named diagnostic and the scenario fails; nothing falls back to a model or to another entry. An entry no scenario uses is reported as unused, and the sample job fails on it.

- **Source:** plan §4.4 step 2; §3.12 (labels).
- **Acceptance:**
  - `fs_app_43_missing_label_fails_without_fallback`: *Given* the authored recording without the entry of E01's pre-flight clarify call, *when* E01 runs, *then* that step fails naming the label, and the call log shows no other provider called.
  - `fs_app_43_unused_entry_is_reported`: *Given* the recording with one extra entry, *when* every scenario has run, *then* the extra entry is reported unused.

#### FS-APP-44 Every role the flows call

Across E01–E15 the authored recording answers every model role the flows call: the functional and architecture interviewers (with their labels), the brief writer and delta brief writer, G1's checks (traces, contradictions with every sample, harmonise with every sample), the architect, the IR writer (pre-flight clarify and each kind), the scenario writer, the reviser, the G2 judges (including the blind-scenario and intent judges), the evaluator, the implementer and its repair (the Swift and Kotlin of every model-written unit), and the diff reader. A role the engine adds later is added to the recording before its scenario passes.

- **Source:** plan §4.4 step 2, §3.11–3.12.
- **Acceptance:**
  - `fs_app_44_every_role_has_an_entry`: *Given* the engine's role list and the recording, *when* entries are grouped by role, *then* every role the flows call has at least one entry.

#### FS-APP-45 Authored answers pass the same checks as model answers

An authored answer goes through exactly the path of a model answer: schema, labels, program checks (proposal rules, ask filter, quote verification, packet language), gates. There is no path that trusts a recording. The Swift and Kotlin units are proved by shadow run 2 (plan §5, M10): they build and pass their tests with real Xcode and Gradle, and the tool recordings committed from that run are what CI replays.

- **Source:** plan §4.4 steps 2 and 4.
- **Acceptance:**
  - `fs_app_45_bad_authored_answer_is_refused_like_a_model_answer`: *Given* the recording with one proposal option lacking a downside, *when* E01 reaches the proposals step, *then* the step refuses it with the same diagnostic a model answer gets.

#### FS-APP-46 Three inputs, kept apart

The script (the person), the authored recording (the models) and the tool recordings (Xcode and Gradle) are three separate committed inputs beside `examples/lend/`, outside `.sherpa/`. The recording holds no developer turn and no tool output; the script holds no model output. Machine values and secrets are in none of them.

- **Source:** plan §4.4; FS-PRIN-16.
- **Acceptance:**
  - `fs_app_46_recording_holds_no_developer_text`: *Given* the script and the recording, *when* every script answer is searched in the recording's answers, *then* none occurs there except inside a model's quote of a turn.

#### FS-APP-47 Owner review and later changes

The script, the expected brief, the authored recording and the tool recordings are reviewed by the owner at SP-D (the recording as a snapshot, grouped by scenario and role). A change after that review is listed, with its reason, at the next owner stop.

- **Source:** plan §2.3, §4.4.
- **Acceptance:**
  - `fs_app_47_recording_snapshot_matches_review`: *Given* the reviewed snapshot of the recording, *when* the recording changes, *then* the snapshot test fails until the snapshot is updated in the same commit.

#### FS-APP-48 No real model before the go-ahead; the one real run

No model is called (FS-PRIN-19) to produce Lend, its recordings or its G0 material before the owner's go-ahead at M11. The one real run (owner Q3, CR-1 OQ-5) does G0 on the subscription and one cold creation of Lend in a copy, recorded, with the scripted developer as the person. Its recording **replaces** the authored one in the end-to-end tests if, and only if, E01 passes every gate on it and its brief passes the key check (FS-APP-42); otherwise the authored recording stays and each failure is filed as an item. Scenarios whose calls the real run did not make keep their authored entries.

- **Source:** plan §4.4, §5 (M11), §9 Q3; CR-1 §12.1 OQ-5.
- **Acceptance:**
  - `fs_app_48_realistic_recording_replaces_only_when_e01_passes`: *Given* a realistic recording on which E01 fails one gate, *when* the replacement step runs, *then* the authored recording stays and the failure is listed; *given* one that passes every gate and the key check, *then* the E01 entries are replaced and every scenario still passes.

> **Note 2026-12-18 (M10): where the three inputs are.** They are `examples/lend-inputs/script.yaml` (the person), `examples/lend-inputs/recording.yaml` (the models) and `examples/lend-inputs/tools.jsonl` (Xcode and Gradle), beside `examples/lend/` and outside `.sherpa/`. The scripted developer of the test kit reads the script from there; nothing else keeps a copy. The adopted unit of FS-APP-11 is E09's and not an input of E01: its text waits at `examples/lend-inputs/adopted/ios/LendLoans/Sources/LendLoans/LoanListView.swift` (the iOS loan list view, whose due badge counts the days left in the phone's calendar), so the sample at the end of E01 has none.

> **Note 2026-12-18 (M10): how the sample is produced.** `fs_app_02_sample_is_reproduced_from_its_inputs` (`crates/sherpa-cli/tests/lend_sample.rs`) copies the people-owned files into an empty folder, makes it a git repository whose person is `Lend Developer <developer@lend.example>`, installs both packs (each on its own production host, since a host reads the installed packs when it starts), then runs E01 to `done` through the command line's dispatch on one production host for the whole run, as a server holds one (the host keeps which recording entries it used, so a label asked twice, `g2.probe` before and after the reviser, gets its second entry). The host's environment is only `SHERPA_RECORDING`, `SHERPA_TOOLS`, `SHERPA_NOW=2027-01-04T09:00:00Z`, `SHERPA_SEED=7` and `SHERPA_HOME`, a settings folder whose `machine.yaml` holds stand-in machine values (`ios.destination`, `android.sdk`); nothing of the machine running the test. The run's end, machine files aside, is compared with `examples/lend/` byte for byte, or written there with `SHERPA_BLESS=1`. A recording read by a new process per command would answer a repeated label with its first entry each time; the sample is therefore never produced by separate `sherpa` processes.

> **Note 2026-12-18 (M10): how the recording is authored and ordered.** The recording is in the format `SHERPA_RECORDING` reads (11-models.md): `answers: [{label, output}]`, exact labels, no prefix entries. It is authored by running E01 on the production host with the models answered from the committed recording matched by the *shape* of each label (each part of eight hex digits and the flow ID left out), so that an engine or pack change that moves an input hash re-keys an entry without changing its answer; new implementer bodies come from a folder of unit files (`SHERPA_LEND_UNITS`, `<target>/<path under generated/<target>>`). The file is in E01's order of steps, each step's labels in the natural order of their shapes, the entries of one shape in call order: steps that call in parallel (G1's samples and traces, G2's checks) call in any order, and an entry is matched by label, so call order is not reproducible across runs. `fs_app_43_inputs_answer_every_call_of_e01` holds the committed recording and tool recording to be a fixed point of authoring. The tool recording's lines are sorted by call, the lines of one call in call order.

> **Note 2026-12-18 (M10): the tool recording until shadow run 2.** Until shadow run 2 records Xcode and Gradle, `tools.jsonl` is authored by a stand-in that answers as the engine's test laboratory does: every scheme listing as the packages' products give it, every build, format, lint and contract run passing with no output, and every scenario test passing and printing, per step, the observation the stored vectors record. Its calls are portable (`{root}`, `{work}`) and carry the machine settings as the host's placeholders `{machine:ios.destination}` and `{machine:android.sdk}` (10-packs.md, the note on the record mode). Shadow run 2's recording replaces it whole; the stand-in proves the flow, not the code.

> **Note 2026-12-18 (M10): the native modules.** The iOS modules of the clock and the contacts are `native/ios/SystemClock` and `native/ios/DeviceContacts` (the IR's `implementations`), not `Clock` and `Contacts`: a Swift module named `Contacts` hides Apple's Contacts framework from every file that imports both, and `Clock` is a protocol of Swift's standard library. The others are `native/ios/{Reminders,LoanStore}` and `native/android/{clock,contacts,reminders,loanstore}` (Kotlin packages `lend.device.<port>` for their resources, the factories in the port's package). Each factory, called with the testing environment, is deterministic and touches no device service: the clock answers 2027-01-04T09:00:00Z, the contacts answer with no person (a fixed contact on iOS, a picker closed without a choice on Android), reminders and the store keep their state in memory. The store applies the loan's `reachDue` when it lists loans (a lent loan whose due date has come is due), and lists friends by name and loans due first, then by due date, then by the thing's name, ignoring case: the IR orders nothing, and the brief's orders are the store's on both platforms.

> **Note 2026-12-18 (M10): readings of the acceptance tests.** FS-APP-43: without the clarify entry, the step's further attempts (`<label>:2`, `<label>:3`) have no entry either; each stops with `model/unrecorded` naming its own label, and the step reaches its bound and asks the person, for whom the scripted developer has no act. FS-APP-44 on E01: every role has an entry except the escalation implementer and the diff reader, which only later scenarios call. FS-APP-45: "lacking a downside" is an empty downside (the schema already requires the field); the refusal asks the architect again at `<label>:2`, as for a model. FS-APP-46: the script's answers are its sentences of four words or more, in the scenarios the recording answers; the G0 variants (FS-APP-33) are left out, since a model's text may equal a variant's words (E01's clarify option "A loan due today shows as due." is a variant's answer). FS-APP-47: the reviewed snapshot is `crates/sherpa-cli/tests/snapshots/lend_recording.md`, each entry's label and the first 12 hex digits of the SHA-256 of its canonical JSON, grouped by scenario and role. FS-APP-27: a judge's question lists only its IR file as `about`; the scripted developer reads the elements the finding is about from the G2 findings record.

### End-to-end scenarios in detail (SP-D)

These rules complete the scenarios of the table above. E01 to E09 are fixed flow by flow in [08-flows.md](08-flows.md) and E10 and E11 in [13-targets-release.md](13-targets-release.md); this part says how every scenario runs on both fronts, details E10 to E15, and adds the keyed answers they need. Every scenario runs on the authored recording and the tool recordings, with no real model call (FS-APP-48).

#### FS-APP-50 Every scenario runs on both fronts, from one place each

Each scenario E01 to E15 runs twice from equal copies with the same clock and seed: once through the command line, once through one connection to the server ([14-protocol.md](14-protocol.md) FS-PROTO-42). The two runs give the same exit at every call and end with byte-identical projects (machine files aside). Each scenario is detailed in exactly one place:

| Scenario | Detailed in |
|---|---|
| E01, E02 | [08-flows.md](08-flows.md) FS-FLOW-71, with [05-interview-brief.md](05-interview-brief.md) and FS-APP-14, FS-APP-15, FS-APP-32 |
| E03 | [08-flows.md](08-flows.md) FS-FLOW-72 |
| E04 | [08-flows.md](08-flows.md) FS-FLOW-73 |
| E05 | [08-flows.md](08-flows.md) FS-FLOW-74 |
| E06 | [08-flows.md](08-flows.md) FS-FLOW-75 |
| E07 | [08-flows.md](08-flows.md) FS-FLOW-76 |
| E08 | [08-flows.md](08-flows.md) FS-FLOW-34, FS-FLOW-77 |
| E09 | [08-flows.md](08-flows.md) FS-FLOW-50, FS-FLOW-51; [09-generation.md](09-generation.md) FS-GEN-36 |
| E10 | [13-targets-release.md](13-targets-release.md) FS-REL-46; FS-APP-52 |
| E11 | [13-targets-release.md](13-targets-release.md) FS-REL-46; FS-APP-53 |
| E12 | FS-APP-54 |
| E13 | FS-APP-55 |
| E14 | [08-flows.md](08-flows.md) FS-FLOW-65; FS-APP-56 |
| E15 | FS-APP-57 |

- **Source:** plan §4.4 ("each through the CLI and again through JSON-RPC"), §5 (M9: "every e2e scenario also passes over JSON-RPC"; M10: E10–E13, E15).
- **Acceptance:**
  - `fs_app_50_every_scenario_on_both_fronts`: *Given* each scenario E01 to E15 and its inputs, *when* it runs through the CLI and through the server from equal copies with the same `--now` and `SHERPA_SEED`, *then* both runs pass, every call has the same exit on both, and the two end projects are byte-identical but for machine files.

#### FS-APP-51 The driver acts only where a wait says

A scenario is driven by a program in the person's place, on either front, that uses only: the reads, `flow.next`, and the acts a flow's `waiting` names, answered by the scripted developer (FS-APP-16 to FS-APP-34); and, for the acts outside flows (`target.*`, `brief.answer`, `release.cut`, `gate.run` and `gate.approve` on G5, `approvers.*`, `diagram.layout`), the order the scenario's rule gives. It never names a step, never gives an act its wait does not name, and, over the server, reads its waits from `flow.status` and the `waiting` events. Each act it gives is recorded with the test's git identity.

- **Source:** [08-flows.md](08-flows.md) FS-FLOW-08, FS-FLOW-09, FS-FLOW-11 (the client never names a step); plan §7.6 (acts are a person's click, never implied).
- **Acceptance:**
  - `fs_app_51_driver_uses_only_named_acts`: *Given* the call log of each flow scenario's server run, *when* every write call is listed with the `waiting` read just before it, *then* each is `flow.next` with no wait set, or the act that wait names.

#### FS-APP-52 E10: Lend is released, then delivered as a library

On Lend after E01, in this order:

1. `target.link` of the project's identity fields with `app: lend.app`: the iOS team and app ID and the Android app ID and upload certificate (values in FS-APP-58); and, with `machine`, the simulator, the emulator and the keystore path of the test machine, which never enter the repository ([13-targets-release.md](13-targets-release.md) FS-REL-14).
2. `target.secret android keystorePassword --ref env:LEND_STORE_PASSWORD`, the value set in the test's environment only.
3. `target.check --app lend.app`: exit 3 naming Q-1 ([13-targets-release.md](13-targets-release.md) FS-REL-43).
4. `gate.run {gate: G5, artifact: lend.app@ios}`: the gate waits with `question/overdue:Q-1` and stages no packet.
5. `brief.answer {brief: lend, question: Q-1, answer}` with the script's answer (FS-APP-58) ([14-protocol.md](14-protocol.md) FS-PROTO-38).
6. `release.cut lend.app 1.0.0`.
7. For iOS, then Android: `gate.run` G5 to its packet (the gate waits), `gate.approve` on the packet's hash, `gate.run` again: it passes.
8. The brief's `delivery` entry is changed to a library on Android by a brief flow ([08-flows.md](08-flows.md) FS-FLOW-72's kind, the amendment keyed in FS-APP-58), which regenerates the Android tree from the library block (Q-APP-9); then `release.cut lend.app` with no version shows the least version FS-REL-33 and FS-REL-26 allow and exits 3; `release.cut` at that version; G5 on `lend.app@android` to its library packet, its approval, and a pass.

Over the server, each `target.*`, `release.*` and G5 call is followed by a `release` event, and each approval by an `approval` event.

- **Source:** plan §4.4 (E10); [13-targets-release.md](13-targets-release.md) FS-REL-26, FS-REL-33, FS-REL-35, FS-REL-42, FS-REL-43, FS-REL-46; [07-gates.md](07-gates.md) FS-GATE-02; [05-interview-brief.md](05-interview-brief.md) FS-BRIEF-44.
- **Acceptance:**
  - `fs_app_52_e10_end_to_end`: *Given* Lend after E01, the tool recordings of every check and package, and the secret's value in the test's environment only, *when* E10 runs on both fronts, *then* the decision log holds one entry closing Q-1 with the script's words, `.sherpa/release/lend.app/` holds two versions, `.sherpa/approvals/` holds three `RL-` records (iOS and Android at 1.0.0, Android as a library), every final G5 run passes, and no file under the project or event of the server run holds the secret's value or a machine value.
  - `fs_app_52_q1_stops_the_release_until_answered`: *Given* E10 after step 3, *when* step 4 runs, *then* G5 waits with `question/overdue:Q-1` and no release packet exists under `.sherpa/release/lend.app/packets/`.

#### FS-APP-53 E11: signed acts on a copy, over the server too

On a copy of Lend after E01 with a temporary `$SHERPA_HOME`: `approvers.simulate`; then E04 driven with every act signed by the simulated key, given as a path; then one answer whose record is altered on disk after it was signed. Over the server, each act is signed on the server's machine; a `key` parameter holding key material is refused ([14-protocol.md](14-protocol.md) FS-PROTO-04).

- **Source:** plan §4.4 (E11); [13-targets-release.md](13-targets-release.md) FS-REL-17 to FS-REL-22, FS-REL-46.
- **Acceptance:**
  - `fs_app_53_e11_signed_on_both_fronts`: *Given* the copy and its simulated approvers chain, *when* E11 runs on both fronts, *then* every act record of E04 verifies under its namespace naming `simulated-owner`, the altered answer counts as absent and the flow waits for it again, and a call with key material in `key` exits 2 and writes nothing.

#### FS-APP-54 E12: a clean clone replays, and a hand edit is drift

On a clean clone of the committed `examples/lend/` (no machine file, a provider that refuses every call, an empty tool recording): `check`, `ir.replay`, `drift` and `replay` exit 0; `generate` on both targets exits 0 and leaves `git status` clean. Then one generated Kotlin line of the loans feature is edited: `drift` exits 1 naming the file `edited`; `replay` exits 1 listing it; with `hook.install` done, `git commit` of the edit is refused; `drift.restore` puts the engine's bytes back and `drift` exits 0. No model is called at any point.

- **Source:** plan §4.4 (E12), §4.6 (the sample job); [09-generation.md](09-generation.md) FS-GEN-17, FS-GEN-18, FS-GEN-19, FS-GEN-42, FS-GEN-43; principle FS-PRIN-06.
- **Acceptance:**
  - `fs_app_54_clean_clone_is_quiet`: *Given* the clean clone, *when* `check`, `ir.replay`, `drift`, `replay` and `generate` on both targets run on both fronts, *then* each exits 0, the call log is empty, and `git status` is clean.
  - `fs_app_54_hand_edit_is_drift_until_restored`: *Given* the clone with the edit, *when* `drift`, `replay`, a commit with the hook, `drift.restore` and `drift` run in that order, *then* their outcomes are exit 1, exit 1, refused, exit 0 with the file restored, and exit 0.

#### FS-APP-55 E13: two writers at once, and reads during a long write

On Lend after E01, with a server and two clients, and E04 started: the step that applies E04 is made long by a tool recording whose build answers after 5 seconds. While it runs:

1. the CLI runs `flow.answer` on another flow and `generate ios`: each exits 4 with `write/locked` naming the server's call, and changes nothing;
2. the second client sends `inbox.notify`: it is queued and runs after the apply;
3. both clients read `flow.status`, `workspace.state`, `inbox.list`, `ir.outline` and `ir.diagram` repeatedly: every answer arrives in under 200 ms ([14-protocol.md](14-protocol.md) FS-PROTO-06);
4. `sherpa serve` on the same project exits 4 with `server/running`.

After the apply, the CLI's `generate ios` is run again and succeeds, and both clients receive `workspace` with `by: outside` for its changes. Separately, many CLI processes started at once on one write find exactly one of them running it and the others exiting 4.

- **Source:** plan §4.4 (E13), §5 (M9: a read in under 200 ms during a long write); principles FS-PRIN-13, FS-PRIN-15; [01-records.md](01-records.md) FS-REC-16; [14-protocol.md](14-protocol.md) FS-PROTO-07, FS-PROTO-17, FS-PROTO-24.
- **Acceptance:**
  - `fs_app_55_second_writer_gets_exit_4`: *Given* E13's long apply, *when* steps 1 and 4 run, *then* each exits 4 with its rule and the project shows only the apply's changes.
  - `fs_app_55_reads_stay_fast_during_the_apply`: *Given* the same apply, *when* step 3 runs for its whole length, *then* no read takes 200 ms or more and none is an error.
  - `fs_app_55_queued_write_runs_after`: *Given* the same apply, *when* step 2's call is answered, *then* its `stage` started event comes after the apply's `stage` finished event.
  - `fs_app_55_racing_writers_one_wins`: *Given* ten CLI processes started together, each running `generate ios` on Lend after E01, *when* they end, *then* exactly one exited 0 and nine exited 4 with `write/locked`.

#### FS-APP-56 E14 over the server: a killed server resumes

Beyond [08-flows.md](08-flows.md) FS-FLOW-65 (E01, E03 and E06 killed at every failpoint and resumed), E14 kills the server process with SIGKILL during one of E01's steps and again during its apply. A new server starts on the project; the client reconnects, calls `rpc.since` with its last epoch and seq, gets `gap: true`, reads `workspace.state`, and drives the flow on with `flow.next` and the acts its waits name.

- **Source:** plan §4.3 (a real child process killed with SIGKILL), §4.4 (E14); [14-protocol.md](14-protocol.md) FS-PROTO-27.
- **Acceptance:**
  - `fs_app_56_killed_server_resumes`: *Given* E01 driven over the server, *when* the server is killed during the IR writer's step and again after the apply's journal is written, and the client reconnects to a new server each time, *then* E01 reaches `done` with committed records equal to the uninterrupted run's and the call log counts no call twice.

#### FS-APP-57 E15: a second machine replays every sampled verdict

On a clean clone of the committed `examples/lend/` after E01 to E09, with another `$SHERPA_HOME`, another `--now`, no machine file and a provider that refuses every call: `gate.run` G1 on Lend's brief, G2 on each IR file, G3 on each IR file and target (tool layers from the tool recordings), and G4 on `lend.app`. Every judge layer is `replayed` from the committed verdict records ([07-gates.md](07-gates.md) FS-GATE-21), no call is made, and `git status` is clean.

- **Source:** plan §4.4 (E15); S3-05; [07-gates.md](07-gates.md) FS-GATE-20, FS-GATE-21; principle FS-PRIN-06.
- **Acceptance:**
  - `fs_app_57_every_verdict_replays_with_zero_calls`: *Given* the clone, *when* the gates run on every subject on both fronts, *then* every judge layer's provenance is `replayed`, the call log is empty, `gate.results` equals the original machine's for every subject, and `git status` is clean.
  - `fs_app_57_missing_verdict_calls_and_fails`: *Given* the clone with the verdict record of `lend.loans`' G2 removed, *when* G2 runs on `lend.loans`, *then* its judge layers make calls, each fails with `model/unrecorded`, and nothing else is replayed in their place.

#### FS-APP-58 Keyed answers and values of E10 to E15

| Scenario | Keyed by | Answer or value |
|---|---|---|
| E10 | Q-1 | "They stay on the phone and are never shown in the app." |
| E10 | iOS identity | team `ABCDE12345`, app ID `org.example.lend` |
| E10 | Android identity | app ID `org.example.lend`; upload certificate: the fingerprint the tool recording's `upload-key` check emits |
| E10 | release version | `1.0.0` |
| E10 | the delivery amendment | "On Android it ships as a library another team's app embeds; on iOS it stays an app." |
| E12 | the hand edit | one string literal changed in the generated Android loan list view |

E11, E13, E14 and E15 need no answer beyond E01's and E04's. The identity values are placeholders of a reserved domain and no real account.

- **Source:** plan §4.4; FS-APP-32 ("Other scenarios add their own keyed entries (SP-D)"); [13-targets-release.md](13-targets-release.md) FS-REL-14.
- **Acceptance:**
  - `fs_app_58_every_keyed_answer_is_used`: *Given* the script's entries of E10 to E15, *when* those scenarios have run, *then* each entry was used and no question went unanswered for lack of one.

## Deliberate differences

- **Notes is replaced by Lend** (decision 0206). Lend is larger on purpose: two features, four ports (one optional, two platform-owned), a modal route, an exit, a hook and an adopted unit, none of which the Notes sample had together.
- **The developer script is keyed by topic** (`facts`, `deep`, `unknown`) instead of an ordered answer list (`notes-interview-vague` had `answers` and `questions: 12`), because the interview has no cap (CR-1 §8).
- **"I don't know" is exact text and options on unknown topics are matched by a pattern** (FS-APP-20), new: the old script answered `{unknown: true}` and `{default: true}`. The scripted developer never takes "your default".
- **The sample's model answers are authored**, not recorded from a real run, until M11 (plan §4.4). The old sample's recording came from real runs.
- **The expected brief is checked by keys, not by text** (FS-APP-42), so the authored brief and the realistic one are scored alike.
- **The committed sample ends E01 with an architecture link** in its chain; the old sample had none (CR-1 §9 kept Notes without one).
- **SP-D: every scenario runs on both fronts** and ends with byte-identical projects (FS-APP-50); the old engine ran its IDE sequence on one front only (`scripts/ide-client.ts`). Reason: plan §4.4.
- **SP-D: Q-1 is closed outside a flow by `brief.answer`** (FS-APP-52), a method new in [14-protocol.md](14-protocol.md); the old engine had `question.close`. Reason: G5 asks Q-1 outside any flow (Q-PROTO-10).

## Decided questions

The owner accepted every recommendation below on 2026-12-16 (SP-A review); each is now part of the rules above. Questions that two files asked are answered once: Q-PRIN-2 = Q-IR-6 (a version opens only inside a flow), Q-REC-3 = Q-EXPR-1 (an `int` beyond ±(2⁵³−1) is refused), Q-IR-3 = Q-APP-3 (`modal` is a route kind), Q-IR-2 = Q-SEM-3 (pushed events stay declared and unconsumed in 1.0).

- **Q-APP-1** Plan §5 M2 says "Lend's four IR files". Lend needs eight (domain, four ports, two features, composition), the clock among them because the lifecycle depends on today's date. **Recommendation:** eight; correct the plan's wording. If [02-ir.md](02-ir.md) gives the IR a built-in "today", drop `lend.clock` (seven).
- **Q-APP-2** Which proposals are high-risk: by topic (`personal-data`, `auth`, `sync` always; `data` when any option leaves the device) or by the proposed option only? **Recommendation:** by topic, as here (four in Lend); 05 adopts the rule.
- **Q-APP-3** A `modal` route kind is needed (the old IR had push and back only). **Recommendation:** add it in [02-ir.md](02-ir.md).
- **Q-APP-4** May unknown topics carry a `choose` pattern (FS-APP-20), beyond CR-1 §8? **Recommendation:** yes; it is how "asking differently" is tested without taking a default.
- **Q-APP-5** Q-1 closes "before the release", that is at G5, while the old brief allowed G1–G4 only. **Recommendation:** let 05 allow G5 for open questions; E10 closes Q-1.
- **Q-APP-6** Which unit is adopted as hand code in E09. **Recommendation:** the iOS text of the due badge ("due in 3 days"), rung `unit`, reason `platform-quirk`, owner the developer; fixed at SP-D.
- **Q-APP-7** Languages English and Italian. **Recommendation:** yes.

## Open questions (SP-D)

All are **Decided 2026-12-18 (0210): the recommendation.** The owner reviews them before M11.

- **Q-APP-8 Equal ends on both fronts.** Should the CLI run and the server run of a scenario end with byte-identical projects, or only with equal outcomes? **Recommendation:** byte-identical (machine files aside), with the same `--now` and seed (FS-APP-50): it is the cheapest proof that the two fronts are one library. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-APP-9 Where E10's library delivery comes from.** [13-targets-release.md](13-targets-release.md) FS-REL-46 delivers "the same composition" as a library on Android with two versions in one release record, but Lend's brief delivers an app on both targets, and a configuration that disagrees with the brief is `delivery/mismatch` (FS-REL-30). **Recommendation:** in the same project, after 1.0.0, a brief flow amends the `delivery` entry for Android (the developer's words in FS-APP-58), so the brief stays the source of the form and the release record holds two versions; the authored recording gains that flow's entries. FS-REL-46's "one `RL-` record per target" is read as one per G5 approval: three in all. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-APP-10 E12's edit.** **Recommendation:** one string literal of the generated Android loan list view (FS-APP-58): a template-written file, so `drift.restore` can put it back with no model. **Decided 2026-12-18 (0210): the recommendation.**
- **Q-APP-11 E13's long write.** **Recommendation:** E04's apply, made long by a tool recording that answers its build after 5 seconds (FS-APP-55), so the scenario costs no model call and the 200 ms bound is measured against a real wait. **Decided 2026-12-18 (0210): the recommendation.**
