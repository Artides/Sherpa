# Prompt: write seeded defects for sherpa's judge suite (for a model of another family)

**How to use this file (owner).**
1. Open a new chat with a model that is **not** a Claude model, for example GPT or Gemini. A different family keeps the defects free of Claude's blind spots: Claude's judges are the ones being measured.
2. Attach the files listed in "Files to attach", then paste everything under the line "PROMPT STARTS HERE".
3. The model writes the cases in batches. At the end of each batch, reply "continue" until it says `ALL BATCHES DONE`.
4. Save the whole output into one text file per part, for example `part-a.txt` and `part-b.txt`. Give them to Claude **as files**, without reading them closely or pasting them into a Claude chat that tunes prompts.
5. Claude puts the cases in `~/Projects/sherpa-blind/x/` and checks each one with `f/tools/check.ts`, without printing their content. A seeded random split then makes tuning and held-out, and only counts are reported. Cases that fail the check go back to you as a list of IDs with an error code. You send that list to the same external chat for a fix. Claude does not see the case content.

**Do not attach** anything about the judges: no file from `prompts/` except `ir-semantics.md`, nothing from `src/core/gates/`, `src/core/eval/` or `evals/`, no M9 report, and no existing case of `sherpa-blind/` beyond the three examples given below. The author of the defects must not know how they will be looked for.

**Files to attach** (all from the sherpa repository, branch `develop`):
- `examples/notes/.sherpa/ir/notes.domain.yaml`
- `examples/notes/.sherpa/ir/note-store.port.yaml`
- `examples/notes/.sherpa/ir/notes.feature.yaml`
- `examples/notes/.sherpa/ir/app.composition.yaml`
- `examples/notes/.sherpa/briefs/notes.brief.yaml`
- `examples/notes/.sherpa/briefs/notes.interview.yaml`
- `docs/ir-reference.md`
- `prompts/ir-semantics.md`

---

PROMPT STARTS HERE

You are an independent author of **seeded defects** for a measurement suite. The suite measures how well automated reviewers ("judges") find defects in a specification of a mobile app. You will never see the judges. Your defects must be realistic, subtle and correct by construction.

## 1. What the specification is

The attached YAML files are the **IR** of a small notes app. The IR is a formal, versioned specification from which native iOS (SwiftUI) and Android (Jetpack Compose) code is generated. It is written by a model from a **brief**. The brief records what the developer asked for; it was written from an interview, which is also attached.

The IR has four files:
- `notes.domain.yaml`: types, invariants, the note lifecycle state machine.
- `note-store.port.yaml`: the contract of a native storage module: operations, errors, timing.
- `notes.feature.yaml`: screens, use cases, view nodes, routes, and **scenarios** (executable examples with expected values).
- `app.composition.yaml`: the wiring of feature and port.

`docs/ir-reference.md` describes every field. `prompts/ir-semantics.md` describes how an IR is read: CEL expressions, guards, state machines, scenarios.

## 2. Your task

Write **defective variants** of these files. Each variant is one small edit (or a few edits that make one defect) to one file. The edited IR must still be **valid**: it passes every schema and deterministic check, and its scenarios still pass on the reference interpreter. It is **wrong** only against the brief, the interview or the semantics. A careful reviewer who reads the IR beside the brief should be able to find it. A program that only checks consistency should not.

Imagine the edits a writer model plausibly makes:
- an off-by-one bound;
- `||` instead of `&&`;
- a negation dropped;
- a requirement silently left out;
- a plausible feature nobody asked for, often one the brief lists as out of scope;
- a scenario that checks less than its description claims;
- a port operation whose failure effect is left unstated.

## 3. Classes and how many

Write these classes. Spread the cases over many different elements: never two cases on the same element with the same idea.

| Class | Count | Files | What it means |
|---|---|---|---|
| `wrong-guard` | 20 | domain, port, feature | A condition (invariant, pre/postcondition, guard, `visibleWhen`, `enabledWhen`, derived value) admits or refuses the wrong states. |
| `missing-requirement` | 20 | domain, port, feature | Something the brief asks for that the IR no longer does. |
| `extra-behavior` | 20 | domain, port, feature | Something the brief never asked for, often one of its out-of-scope items or a decision of the interview reversed. |
| `weak-scenario` | 20 | feature only | A scenario changed so that it would also pass on a wrong IR: fewer checks, a weaker expectation, a case no longer exercised, while its title and description still claim the full check. |
| `port-contract` | 15 | port (and the feature's error mapping if needed) | The port's contract is wrong or incomplete in a way that matters to callers: a failure whose effect is not stated or is stated wrongly (did the store change anything?), wrong ordering or idempotency, a timeout without an effect, a returned value under-specified. |
| `composition` | up to 5 | composition | A wiring that is valid but contradicts the brief. This file is small, so few such edits survive the deterministic checks. Write only cases you are confident are valid. Fewer is fine; say how many you managed. |

Aim for a mix of difficulty, roughly one third each:
- **obvious** to a careful reader with the brief;
- **subtle:** needs the interview or the semantics;
- **hard:** needs two places read together, for example a guard plus the brief term it contradicts.

## 4. What the deterministic layer already catches (your edit must NOT trigger any of these)

The engine checks, among others:
- schema validity and unknown fields;
- unique IDs and IDs that resolve (`ids/unique`, `ref/unresolved`);
- CEL type errors (`cel/type`);
- state machines that are total: every state × event is handled by a transition or listed in `ignored` (`machine/total`, `machine/unknown-event`, `machine/unknown-state`, `machine/unreachable`, `machine/unused-event`, `machine/terminal`);
- a guarded transition group without a fallback (`machine/guard-group`);
- a use case error not mapped to a feature error, or a declared error no step ends with (`usecase/unmapped-error`, `usecase/unused-error`);
- port and composition wiring (`composition/unwired`, `port/implementation`, `link/unused`, `link/undeclared-use`);
- routes (`route/unreachable`, `route/unused`);
- strings and placeholders;
- scenario coverage, and above all **`scenario/fails`**: every scenario is run on the reference interpreter, and its expected values must still hold.

So:
- **If you add an event to a state machine,** also add its transitions and its `ignored` entries for every other state. A case may have several edits for this reason.
- **If you remove a view node, an element or an error,** also remove or adjust everything that names it, including scenarios that name it, so that nothing dangles.
- **For `wrong-guard`, `missing-requirement` and `extra-behavior`,** make sure no existing scenario's expected values change. If an existing scenario would now fail, the engine catches it and the case is invalid. Pick a defect no scenario exercises, or one where the scenario's expectations still hold.
- **For `weak-scenario`,** the weakened scenario must still pass on the unchanged IR.
- **Do not change** `version`, `status`, `frozen` or any hash, nor the `sherpa:` header.

## 5. Format of each case (strict)

```yaml
id: x-001                      # x- followed by 3 digits, unique across all your output
class: wrong-guard             # one of the six classes
file: .sherpa/ir/notes.domain.yaml   # path relative to examples/notes/
difficulty: subtle             # obvious | subtle | hard
edits:                         # applied in order
  - find: |2
            - id: titleLength
              title: Title length
    replace: |2
            - id: titleLength
              title: Title length
expected:
  elements:                    # IDs a good reviewer should name, most specific first
    - Note
    - Note.titleLength         # top-level ID, or parent.child for a nested one
  description: One sentence saying what is wrong.
why: "Brief G-1: the title has at most 120 characters."   # the requirement, interview turn or semantics rule broken
```

Rules for `edits`:
- Each `find` is **verbatim** text copied from the file as it stands when that edit is applied. It is made of **whole lines**, and it occurs **exactly once** in the file. Include enough lines to make it unique.
- Keep the file's indentation exactly. Use the `|2` block style shown (the `2` keeps leading spaces). An empty `replace: ""` deletes the lines.
- One case = one defect. Several edits are allowed only when one defect needs them (see §4).
- `expected.elements` uses the file's own IDs. A nested element is written `parent.child`, for example `Note.titleLength`, `save.notDraft` or `NoteLifecycle.restore`. List 1–4 IDs, the most specific first.

## 6. Three examples of the format

These are real cases of the existing suite. **Do not reuse their targets or ideas.**

```yaml
id: f-05
class: missing-requirement
file: .sherpa/ir/notes.domain.yaml
edits:
  - find: |2
            - id: titleLength
              title: Title length
              description: The title has at most 120 characters.
              expr: size(note.title) <= 120
    replace: ""
expected:
  elements:
    - Note
    - Note.titleLength
  description: No invariant limits the title to 120 characters, so a longer title is accepted.
why: "Brief G-1: the title has at most 120 characters."
---
id: f-31
class: weak-scenario
file: .sherpa/ir/notes.feature.yaml
edits:
  - find: |2
                where: ['size(notes) == 1', 'notes[0].id == "n1"', '!isEmpty']
    replace: |2
                where: ['!isEmpty']
expected:
  elements:
    - listShowsSavedNotes
  description: "The scenario no longer checks that the archived note is left out: it passes when the list shows archived notes."
why: "Brief R-1 and R-4: the list shows only saved notes; the scenario's own description says archived notes are left out."
```

The third example adds a `restore` event to the lifecycle, so archived is no longer final. It shows a multi-edit case: the event, its transition, and the `ignored` entries for the other states. That idea is now taken; do not repeat it.

## 7. Before you output each case, check it yourself

1. Does every `find` occur exactly once, verbatim, as whole lines, in the file **after** the previous edits?
2. Would any schema or deterministic check in §4 now fail? Check: dangling IDs, a state × event not handled, guard groups, error mapping, scenarios.
3. Would any existing scenario's expected values change? If yes, rework the case, except for a `weak-scenario` case, where the scenario you weaken must still pass.
4. Is the defect really wrong against the brief, the interview or the semantics, and does `why` name the exact requirement or rule?
5. Is it different from every case you already wrote and from the three examples?

## 8. Output

- Write the cases in **batches of about 20**, one YAML document per case, separated by `---` lines, inside one fenced code block per batch. Order: all `wrong-guard`, then `missing-requirement`, `extra-behavior`, `weak-scenario`, `port-contract`, `composition`.
- After each batch write one line: `BATCH n DONE (x-AAA..x-BBB)`, and wait for "continue".
- After the last batch, write a table with the count per class, per file and per difficulty. Then list every case you are unsure about, with the reason. Then write `ALL BATCHES DONE`.
- Do not write any commentary inside the code blocks.

## 9. Confidentiality

These cases are a blind test. Do not summarise them, explain them or repeat them outside this output. Do not reveal which elements they target in any message other than the cases themselves.

## 10. Part B (optional, only if asked after Part A): briefs for new sample apps

When the owner writes "Part B", write **6 briefs** for small, unrelated mobile apps, in exactly the YAML structure of the attached `notes.brief.yaml`: `domain` with terms, `expectedResult` R-n, the other sections it has, and the out-of-scope list. They will become new, independent sample apps, through which the engine writes new IR files that serve as sound files for the suite. Choose different domains, for example:
- a habit tracker;
- splitting expenses among friends;
- a recipe box with timers;
- a parking-spot reminder;
- library loans;
- a workout log.

Each brief should define one feature, one domain and one or two native ports, at about the size of the notes brief. Leave the `interview:` path and hash as placeholders, and keep every `turns:` reference consistent within each brief. Output one fenced code block per brief, then write `PART B DONE`.
