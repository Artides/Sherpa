# The sample's freeze proposal: the three gaps of report-m9 §8.2

2026-12-14 · stream `s/judges-calibration` · for the integrator, who brings it to the owner. **The owner approves this freeze; nothing here is frozen in `examples/notes`.** The new drafts are under `docs/m9/proposal/`. `docs/m9/proposal/clarify.ts` makes them from the frozen sample with recorded engine operations: `ir bump <IR> patch`, then the texts set by `set` operations, then `ir link`. It does this one file at a time, in the order domain, port, feature, composition.

## What changes

Only texts change. Every new version is a **patch**: the vectors are those of the frozen versions, and the deterministic checks pass (`ir check`: 4 files, 0 findings, version checks included).

| File | From | To | What |
|---|---|---|---|
| `notes.domain` | 0.1.0 | 0.1.1 | `InvalidNote` names the first invariant, in the order written, that does not hold. This is said on the error itself, because the Markdown view does not show an error's field descriptions. The `ignored` rationale says that archiving a draft ends with the step's error (B1's wording). |
| `notes.note-store` | 0.1.0 | 0.1.1 | `list`: a note's place is the time of its last save that returned. `save`: a note whose ID no stored note has is stored under that ID; a save that returns is kept across a close or a kill. `Unavailable`: the operation changed nothing and has no later effect. `hasId`: a new note's ID differs from every stored note's. `sameContent`: a save cut short before it returns (cancelled by its caller, or the app closed or killed) stored the whole note or nothing, and has no later effect. |
| `notes.feature` | 0.2.0 | 0.2.1 | B1's wording in `markSavedAgain` and `markArchived`: "has no transition …, so the step ends with the error it names". Interface snapshots of the two new versions. |
| `notes.app` | 0.2.0 | 0.2.1 | Interface snapshots only. |

The last two lines of the port (`hasId`, `sameContent`) were not in report-m9 §8.2. The recalibrated probe asked them of the first clarified draft, in every one of its calls. On the copy they were answered as a person would answer them (0161): an answer upheld, then the IR revised. The owner should confirm both answers. In particular, "whole note or nothing" for a save cut short is a promise the port owner's modules must keep.

## How it was prepared (on a copy, never on `examples/notes`)

- The engine was pinned at `0e50e36` (this branch). G0 was run on a fresh copy of the sample and accepted with the simulated signer (`approvers simulate`). That copy then took the clarifications one file at a time: G2 with the recalibrated judges, the simulated signer's decisions on the probe's questions, approval and freeze **on the copy**.
- The simulated signer took every decision below. Each one is a proposal for the owner, not a decision of the owner.

## The three gaps are gone

| Gap (report-m9) | Sound frozen file, run 3 | Clarified draft, G2 on the copy |
|---|---|---|
| A1 `InvalidNote`: which invariant when two break | domain: `g2.guess:InvalidNote` / `Note` in every reading (raised by 1 to 3 of 4 calls) | Not asked again. The first draft (the text only in the field's description) was still asked by the Markdown reading, which does not show field descriptions. Once the error's own description said it, no call asked which invariant. |
| A2 `list`: "most recently stored" | port: `g2.guess:list` in every reading (raised by 2 to 4 of 4 calls) | First or last save: not asked. What remains is a tie between two last saves at the same instant. The simulated signer dismissed it: the feature never overlaps saves. |
| A3 what a failed or interrupted save leaves | port: probe `save`/`Unavailable`, and the reviewer's `data:Unavailable`, `lifecycle:save`, `concurrency:Unavailable` … in every reading | No question and no reviewer finding on `Unavailable` or a kill. The reviewer passes with five advisory findings and none blocking (below). |

The decisions the simulated signer took on the copy are listed below. Each goes into the calibration record (`.sherpa/calibration/guesses.yaml`, 0161) when the owner takes it.

| File | Guess or finding | Decision on the copy |
|---|---|---|
| domain | `g2.guess:titleLength`, `g2.guess:bodyLength` ("characters": code points or graphemes?) | dismissed: answered by the rule `size(text)` counts code points |
| domain | `g2.guess:InvalidNote` (does the check fill the field?) | dismissed: answered by the probe's rule that where an invariant is checked, and which error a check gives, is the business of the files that use the domain |
| port | `g2.guess:list` (ties) | dismissed: answered by "an input the features never send is not a gap" |
| port | `g2.guess:save` (first draft: is a new ID unique?) | dismissed, then **answered by a revision** (`hasId`) once every call asked it again |
| port | `g2.guess:save` (a save cut short before it returns) | **upheld with the answer**, then revised (`sameContent`) |
| port | `g2.risk:concurrency:sameContent` (a cancelled save landing late) | **upheld**, then revised ("and has no later effect") |
| port | `g2.guess:save` (what a cancelled call throws; the form of the ID) | dismissed: the feature never cancels, so what a cancelled suspending call throws is the pack's (a follow-up for the packs); the ID's form is the module's |

The feature and the composition passed G2 with no question.

## For the owner, beyond the three gaps

- **The reviewer's advisory findings on the port** (none blocking): two saves of one ID that overlap; a new note duplicated after a save that was cancelled or killed (the caller never got its ID); the place in the list of a note stored by a save that never returned; the window between a durable write and the return when the timeout is reached (`contract:Unavailable`); where notes are kept and whether they are protected. These are not report-m9's gaps. Each one is a promise the owner may want the port to make.
- **What a cancelled port call throws** is not said by the packs. The skill asks for `throws(PortError)`, and the port declares only `Unavailable`. This is a pack question, raised here and not answered.
- **After this freeze**, check again the label `g2.risk:data:storeIt` = absent in G0's `notes-risk-seeded`: the port now promises that a failed save had no effect (report-m9 §8.2).
- **The engine gap found on the way.** The Markdown view of a file does not show the descriptions of an error's fields. So the probe's second reading cannot see a clarification written only there. The domain's text works around it. A fix in the projection would change the sample's committed views, so it is left as a follow-up.

## The G2 packets (as the copy produced them, before approval)

### notes.domain 0.1.1

````markdown
# Notes domain, a domain model, version 0.1.1

This version follows version 0.1.0.

**What it is for.** A note and its life from draft to saved to archived.

## Scenarios

This file has no scenarios of its own.

## What changes

No behavior changes.


## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## What the reviewers noted

- notes domain is not shown to follow from decision D-001: D-001 says users list, create, edit and archive notes, with no deletion, search, sharing or sync, but it never mentions a draft or saved state, so the statement's description of a note's life from "draft to saved to archived" is not in the source.
- types Note status is not shown to follow from decision D-003: D-003 describes a note's lifecycle (draft, stored, saved, archived, with archived final), but it never names a Note status type, never says it is an enum, and never gives the title "Note status", so the statement's kind and title claims are not in the source.
- types Note is not shown to follow from decision D-002: Decision D-002 says a note has an ID, a title and a body and gives length rules for both, but it never says the ID is the entity's identity field, and it never describes a note as "a short text the user keeps." The statement's kind, title and description fields are not supported by this source.
- types Note fields Status is not shown to follow from decision D-003: D-003 describes a note's lifecycle (draft, stored, saved, archived), but it never mentions a "Note lifecycle" name, a "status" field, or a "Note status" type, so it does not say the field is the note's state within Note lifecycle.
- stateMachines Note lifecycle is not shown to follow from decision D-003: D-003 supports only the lifecycle order and the initial draft state, but it does not mention the id Note lifecycle, the title "Note lifecycle", or the description "The life of a note, kept in its status," so the whole element is not supported.
- errors Invalid note is not shown to follow from decision D-002: D-002 states the constraints on a note's title (at least one non-white-space character, at most 120 characters) and body (at most 10,000 characters). It says nothing about an Invalid note error, a field named invariant, or reporting the ID of the first failing invariant in the order written, so the statement's claims are not in the source.
- A reviewer noted something about Title length in terms of the specification's own expressions; its text is in the references.
- A reviewer noted something about Body length in terms of the specification's own expressions; its text is in the references.
- the implementer would have to guess at Invalid note: Does the check step that finds a broken invariant set Invalid note Invariant to the ID of the first failing invariant, in the order written? Or is the field left empty? (checked: The description says its field invariant 'holds the ID of the first invariant of the note's type ... that does not hold'. The rules say a check with value and type ends the use case with its else error, and the use case names which feature error that is. No rule says the check step fills the error's invariant field.) A person dismissed it: answered by the probe's rule that what the files using a domain decide is not asked of it (where an invariant is checked, which error a check ends with): the feature's check ends with its own error, and the description of Invalid note now says what its field holds.

## Risk

The risk is low.

## References

```json
{
  "ir": "notes.domain",
  "kind": "domain",
  "version": "0.1.1",
  "since": "0.1.0",
  "scenarios": [],
  "changed": [],
  "findings": [
    "g2.untraced:notes.domain",
    "g2.untraced:types.NoteStatus",
    "g2.untraced:types.Note",
    "g2.untraced:types.Note.fields.status",
    "g2.untraced:stateMachines.NoteLifecycle",
    "g2.untraced:errors.InvalidNote",
    "g2.guess:titleLength",
    "g2.guess:bodyLength",
    "g2.guess:InvalidNote"
  ],
  "findingTexts": {
    "g2.guess:titleLength": "the implementer would have to guess at titleLength: Does 'characters' in the description mean code points, as the expr computes, or grapheme clusters? If graphemes, the expr must change. (checked: The expr is `size(note.title) <= 120`. The rules say size counts Unicode code points, so the expr is decided. The description says 'at most 120 characters', which can be read as grapheme clusters. The rules do not say whether the prose or the expr governs.) A person dismissed it: answered by the rule of ir-semantics, Expressions: size(text) counts Unicode code points; the expression decides, and the description's characters are those code points.",
    "g2.guess:bodyLength": "the implementer would have to guess at bodyLength: Does 'characters' in the description mean code points, as the expr computes, or grapheme clusters? If graphemes, the expr must change. (checked: The expr is `size(note.body) <= 10000`. The rules say size counts code points, so the expr is decided. The description says 'at most 10,000 characters', the same wording question as titleLength.) A person dismissed it: answered by the rule of ir-semantics, Expressions: size(text) counts Unicode code points; the expression decides."
  },
  "risk": {
    "level": "low",
    "review": "not required"
  }
}
```
````

### notes.note-store 0.1.1

````markdown
# Note store, a port, version 0.1.1

This version follows version 0.1.0.

**What it is for.** Keeps notes on the device and gives them back.

## Why a person signs this

- The file is high risk: l4-port.
- It is a port to code people write (rung L4): its owner, notes-platform-team, signs.

Who signs: the owner of the port, who writes its modules (its port owner in the approvers file).

## Scenarios

This file has no scenarios of its own.

## What changes

- **List notes.** Before: List notes (Gives every stored note, saved and archived, most recently stored first), with after: no drafts; it may fail (storage unavailable). After: List notes (Gives every stored note, saved and archived, most recently saved first: a note's place is the time of its last save that returned, so a note that is replaced moves to the front), with after: no drafts; it may fail (storage unavailable).
- **Save a note.** Before: Save a note (Stores a note. A note with an empty ID is new and gets one; otherwise the stored note with that ID is replaced), with before: not a draft, after: has an id, after: keeps its id, after: same content; it may fail (storage unavailable). After: Save a note (Stores a note. A note with an empty ID is new and gets one; otherwise it replaces the stored note with that ID, or is stored under that ID when no stored note has it. A save that returns is kept when the app is closed or killed), with before: not a draft, after: has an id, after: keeps its id, after: same content; it may fail (storage unavailable).

## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## What the reviewers noted

- notes Note-store is not shown to follow from decision D-004: D-004 says notes are stored through a native Note store states port with human-owned per-target implementations, but it never says the notes are kept "on the device" or that they are given back, and it says nothing about the element's owner, version, status, or log.
- operations List notes is not shown to follow from decision D-004: Decision D-004 only says notes are stored through a native Note store states port implemented per target; it says nothing about the list operation, its output, or the ordering of notes by last successful save, so the statement is not supported by this source.
- operations Save a note is not shown to follow from decision D-005: D-005 supports only the part that a note with an empty ID gets an ID on first store. It says nothing about replacing a stored note when the ID is non-empty, storing under a given ID when none matches, or durability when the app is closed or killed, so the whole statement is not supported.
- errors Storage unavailable is not shown to follow from decision D-009: D-009 only sets a 5-second threshold after which a store operation counts as a failure. It says nothing about read or write errors, and it does not state that a failed operation changed nothing or has no later effect, which is the central claim of the Unavailable element.
- stateMachine is not shown to follow from inference D-004, D-009: The source only says that notes go through a Note store states port implemented per target, that the list appears within 300 ms at the 95th percentile, and that a store operation over 5 seconds counts as a failure; it never says the store is always ready or that a failed operation leaves it ready.
- A reviewer noted something about Save a note in terms of the specification's own expressions; its text is in the references.
- A reviewer noted something about Save a note in terms of the specification's own expressions; its text is in the references.
- A reviewer noted something about List notes in terms of the specification's own expressions; its text is in the references.
- A reviewer noted something about Storage unavailable in terms of the specification's own expressions; its text is in the references.
- A reviewer noted something about this file in terms of the specification's own expressions; its text is in the references.
- the implementer would have to guess at list: When two notes have the same time of their last returned save, in which order does list give them, and what resolution is that time recorded at? When two notes' last saves returned at the same time, which comes first in the list? (checked: The operation's description orders notes by the time of their last save that returned, most recent first. I checked the description, the postconditions (No drafts), and the rule on threading, which says no order is promised between overlapping calls. None of them says how two notes whose last saves have the same time are ordered. The time's resolution is also not stated. The rule on threading covers only overlapping calls, not two saves that return one after another at the same recorded time, so it does not settle this. Operation list: 'most recently saved first: a note's place is the time of its last save that returned'. Checked whether the order of two notes whose last saves returned at the same time is defined.) A person dismissed it: answered by the probe's reading rule that a behavior for an input the features never send is not a gap: the feature never overlaps saves, so the last saves of two notes never return at the same time; list's description gives the order.
- the implementer would have to guess at save: What form does a new note's ID take (a counter, a UUID, another scheme)? The files require only that it is a non-empty string not equal to any stored ID. (checked: Operation save: 'A new note gets an ID' and the Has an ID condition ('the ID a new note gets differs from the ID of every note already stored'); the Note field id in notes domain ('Given by the store at the first save', type string, no format). Checked whether any line gives the form of the ID.) A person dismissed it: answered by the rule of ir-semantics on ports: the description and postconditions are all that is promised; the ID is a non-empty string unlike every stored one, and its form is the module's, which nothing observes.

## Risk

The risk is high; l4-port; the high-risk reviewer read it: 5 finding(s), none blocking.

## Where people's code is used

- Note store states is at rung L4, because notes are stored through a native port, Note store states, implemented by a human-owned module per target.

## References

```json
{
  "ir": "notes.note-store",
  "kind": "port",
  "version": "0.1.1",
  "since": "0.1.0",
  "scenarios": [],
  "changed": [
    "operation/list",
    "operation/save"
  ],
  "findings": [
    "g2.untraced:notes.note-store",
    "g2.untraced:operations.list",
    "g2.untraced:operations.save",
    "g2.untraced:errors.Unavailable",
    "g2.untraced:stateMachine",
    "g2.risk:concurrency:save",
    "g2.risk:data:save",
    "g2.risk:data:list",
    "g2.risk:contract:Unavailable",
    "g2.risk:security:notes.note-store",
    "g2.guess:list",
    "g2.guess:save"
  ],
  "findingTexts": {
    "g2.risk:concurrency:save": "concurrency: The port allows calls from any thread and is always ready, but does not say what is kept when two saves for the same ID overlap. Both return success and one whole note (for example an archive racing an edit) is silently overwritten; uniqueness of a new ID is also promised only against notes \"already stored\", not against another new save in flight.",
    "g2.risk:data:save": "data: After a cancelled or killed save of a new note (empty ID), the caller cannot tell which of the two happened and never receives the ID. Saving the same draft again stores a second copy, and the port offers no idempotency key or declared error to prevent it.",
    "g2.risk:data:list": "data: A new note stored whole by a save that was cut short has no save that returned, so its place in the list is undefined. The file also does not say outright that such a note has an ID, though list's postcondition requires one.",
    "g2.risk:contract:Unavailable": "contract: With a 5000 ms timeout and completion on the caller's context, there is a window after the durable commit and before the return. The file does not say whether a save that committed must then return success late or be undone; a module that answers Unavailable there leaves a stored note the caller believes was not stored, and a retry of a new note duplicates it.",
    "g2.risk:security:notes.note-store": "security: Notes are personal free text, and the port promises nothing about where they are kept: app-private storage, protection at rest, inclusion in device or cloud backups, or whether titles and bodies may be logged. The module is free to choose any of these, and callers cannot rely on confidentiality."
  },
  "risk": {
    "level": "high",
    "review": "run"
  }
}
```
````

### notes.feature 0.2.1

````markdown
# Notes, a feature, version 0.2.1

This version follows version 0.2.0.

**What it is for.** The user lists, creates, edits and archives short text notes.

## Scenarios

No scenario is new or changed; 12 stay as they were.

## What changes

No behavior changes.


## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## What the reviewers noted

- R-4 of the brief is not shown to be covered: the elements named (Archive a note, List notes, Archive the note, Read again after archiving, Note archived, Archive the note, Archive tapped, Note lifecycle, Put away, archiveANote, archivedNoteCannotBeEdited, store Save, Note list, Keep the saved ones, Only saved notes) are not all in the files
- Notes feature is not shown to follow from decision D-001: Decision D-001 supports the description (users list, create, edit and archive short text notes kept on the device), but it says nothing about the feature's id, version 0.2.1, status draft, log name "notes", or the sherpa "0.2" format, so the statement as a whole is not supported.
- assets Texts of the notes feature is not shown to follow from decision D-010: Decision D-010 supports only the path .sherpa/strings/Notes csv, the English source language, and Italian as the translated language. It does not mention the id, title, the description "one column per language", the format "strings", the formatVersion "csv-1", or the hash, so the statement as a whole is not supported.
- useCases List notes is not shown to follow from decision D-003: D-003 supports that the list shows only saved notes, but it says nothing about ordering, so the claim that notes are given most recently stored first is not in the source.
- useCases Create a note is not shown to follow from decision D-001: Decision D-001 says the feature keeps short text notes on the device and that users create notes, but it never mentions a note having a title or body, so the title-and-body detail of the statement is not stated in the source.
- useCases Edit a note is not shown to follow from decision D-001: the quote given is not in the source
- useCases Archive a note is not shown to follow from decision D-003: D-003 supports the archive behaviour loosely (archived is final, and the list shows saved notes only), but it never says the archive use case produces a domain Note output, so the statement's output field is not supported.
- errors Validation failed is not shown to follow from decision D-006: D-006 supports the handling ("correct"), since a note that breaks a D-002 rule is reported beside the title field and the user corrects it. But it never says the rules cover the title or body. It only refers to "a rule of D-002", and D-002 is not in the source, so the description's "title or body" scope is missing.
- screens Note editor is not shown to follow from decision D-001: Decision D-001 says users create and edit short text notes and that there is no deletion, search, sharing or sync, but it never mentions a note editor screen, a title or body field, or a save or leave action, so the Note editor element is not supported by this source.
- navigation routes To the editor, new note is not shown to follow from decision D-001: Decision D-001 says users can list, create, edit and archive short text notes, but it says nothing about navigation routes, screens, a Note list-to-Note editor push, a "new note" entry point, or an editor opening on an empty draft, so the statement's specific details are not in the source.
- navigation routes To the editor, existing note is not shown to follow from decision D-001: Decision D-001 only says users list, create, edit and archive notes kept on the device, with no deletion, search, sharing or sync. It never mentions a navigation route, the Note list or Note editor screens, a push transition, or a Note tapped event, so it does not support the statement that a push route from Note list to Note editor opens the editor on the tapped note.
- navigation routes Back to the list is not shown to follow from decision D-001: Decision D-001 only says the feature keeps short text notes on the device and that users list, create, edit and archive notes; it never mentions navigation routes, the Note editor or Note list screens, a back action, or the editor closing and the list reloading.
- scenarios emptyListSaysSo is not shown to follow from decision D-001: Decision D-001 only describes the product scope: short text notes kept on the device, with list, create, edit and archive actions, and no deletion, search, sharing or sync. It says nothing about what the list shows when there are no saved notes, so the claim that an empty list displays a message is not supported.
- scenarios createANote is not shown to follow from decision D-001: D-001 says the feature keeps short text notes on the device and that a user lists, creates, edits and archives notes, which covers the storing and creating parts. It never says that a newly created note appears in the list, so that part of the statement is not in the source.
- scenarios blankTitleIsRejected is not shown to follow from decision D-002: D-002 requires the title to have at least one non-white-space character, so a white-space-only title is invalid. It does not say that such a title is reported beside the title input or that nothing is stored, so those parts of the statement are not supported.
- scenarios invalidEditIsRejected is not shown to follow from decision D-002: D-002 says a title must have at least one non-white-space character, so a white-space-only title is invalid, but it says nothing about an invalid edit being rejected, the note not being stored, or the editor showing a reason.
- scenarios editANote is not shown to follow from decision D-001: Decision D-001 says users can edit notes, but it says nothing about titles, storing an edited note under a new title, or keeping the note's ID. The statement's specific claims are not in the source.
- scenarios saveFailsThenSucceeds is not shown to follow from decision D-006: D-006 supports the title, that a storage failure while saving can be retried, but it does not say the editor stays open or that a second save goes through, so the description is not supported.
- scenarios archiveANote is not shown to follow from decision D-003: D-003 says the list shows saved notes only and that archived is final, but it never says an archived note leaves the list. Removal from the list is an inference from the lifecycle, not a stated rule.
- scenarios archiveFails is not shown to follow from decision D-006: D-006 says a storage failure while archiving is reported as a notice and the user may retry, but it never says the note stays in the list or that the notice lasts until dismissed.
- scenarios cancelKeepsTheNote is not shown to follow from decision D-001: Decision D-001 only says the feature keeps short text notes on the device and that users list, create, edit and archive notes, with no deletion, search, sharing or sync. It says nothing about cancel, the editor, save calls, or the list re-reading notes, so the scenario's behaviour is not in the source.
- scenarios archivedNoteCannotBeEdited is not shown to follow from decision D-003: D-003 says only that "Archived is final," which supports that an archived note should not change. It says nothing about an editor opened on an archived note, saving being refused, or the refusal being reported, so the statement's description adds details the source never gives.
- discretion Layout and visual form is not shown to follow from decision D-011: D-011 covers layout, spacing and visual form of each semantic node, left to the implementer within the target's pack rules, but it never mentions "two views", so the statement's scope claim about the two views is not in the source.

## Risk

The risk is low.

## Where people's code is used

- To the editor, new note is at rung L1, because the move from the list to the editor uses the motion token motion transition listToEdit.
- To the editor, existing note is at rung L1, because the move from the list to the editor uses the motion token motion transition listToEdit.

## How well the scenarios catch mistakes

They notice 90% of the small changes tried on the file.

- If “Archive the note” on Note list no longer set failure, no scenario would notice.
- If “Change the body” on Note editor no longer set failure, no scenario would notice.
- If “Store the new note” on Note editor no longer set failure, no scenario would notice.
- If “Store the changed note” on Note editor no longer set failure, no scenario would notice.
- If “Leave after saving” on Note editor led to another state, no scenario would notice.
- If “Leave without saving” on Note editor led to another state, no scenario would notice.
- If the step “Mark as saved” of create a note gave another failure, no scenario would notice.
- If the step “Store the note” of create a note gave another failure, no scenario would notice.
- If the step “Mark as archived” of archive a note gave another failure, no scenario would notice.

## References

```json
{
  "ir": "notes.feature",
  "kind": "feature",
  "version": "0.2.1",
  "since": "0.2.0",
  "scenarios": [
    "listShowsSavedNotes",
    "emptyListSaysSo",
    "loadFailsThenRetry",
    "createANote",
    "blankTitleIsRejected",
    "invalidEditIsRejected",
    "editANote",
    "saveFailsThenSucceeds",
    "archiveANote",
    "archiveFails",
    "cancelKeepsTheNote",
    "archivedNoteCannotBeEdited"
  ],
  "changed": [],
  "findings": [
    "g2.uncovered:R-4",
    "g2.untraced:notes.feature",
    "g2.untraced:assets.notesStrings",
    "g2.untraced:useCases.listNotes",
    "g2.untraced:useCases.createNote",
    "g2.untraced:useCases.editNote",
    "g2.untraced:useCases.archiveNote",
    "g2.untraced:errors.ValidationFailed",
    "g2.untraced:screens.NoteEdit",
    "g2.untraced:navigation.routes.newNote",
    "g2.untraced:navigation.routes.existingNote",
    "g2.untraced:navigation.routes.closeEditor",
    "g2.untraced:scenarios.emptyListSaysSo",
    "g2.untraced:scenarios.createANote",
    "g2.untraced:scenarios.blankTitleIsRejected",
    "g2.untraced:scenarios.invalidEditIsRejected",
    "g2.untraced:scenarios.editANote",
    "g2.untraced:scenarios.saveFailsThenSucceeds",
    "g2.untraced:scenarios.archiveANote",
    "g2.untraced:scenarios.archiveFails",
    "g2.untraced:scenarios.cancelKeepsTheNote",
    "g2.untraced:scenarios.archivedNoteCannotBeEdited",
    "g2.untraced:discretion.layout"
  ],
  "risk": {
    "level": "low",
    "review": "not required"
  },
  "unnoticed": [
    "dropAssign:NoteList.startArchive.failure",
    "dropAssign:NoteEdit.editBody.failure",
    "dropAssign:NoteEdit.saveNew.failure",
    "dropAssign:NoteEdit.saveExisting.failure",
    "retarget:NoteEdit.leaveAfterSave",
    "retarget:NoteEdit.leaveWithoutSaving",
    "swapError:createNote.markSaved",
    "swapError:createNote.storeIt.Unavailable",
    "swapError:archiveNote.markArchived"
  ]
}
```
````

### notes.app 0.2.1

````markdown
# Notes app, an app, version 0.2.1

This version follows version 0.2.0.

**What it is for.** An app with the notes feature alone.

## Scenarios

This file has no scenarios of its own.

## What changes

No behavior changes.


## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## What the reviewers noted

- Notes app is not shown to follow from decision D-008: D-008 supports only that the app has one feature and starts at the list, which loosely matches the description "An app with the notes feature alone," but it says nothing about the id Notes app, kind composition, version 0.2.1, status draft, title "Notes app," or log: notes, so the whole statement is not supported.
- features Notes is not shown to follow from decision D-008: Decision D-008 only says the app has one feature and starts at the list; it never mentions notes, an editor, or what the Notes contains, so the statement "The list of notes and the editor" is not supported.
- entry is not shown to follow from decision D-008: the quote given is not in the source
- wiring Note store for notes is not shown to follow from decision D-004: D-004 says notes are stored through a native Note store states port implemented per target, but it never says the notes feature gets "the one" store of the app or mentions app scope, so the claim of a single app-wide store is not stated.

## Risk

The risk is low.

## References

```json
{
  "ir": "notes.app",
  "kind": "composition",
  "version": "0.2.1",
  "since": "0.2.0",
  "scenarios": [],
  "changed": [],
  "findings": [
    "g2.untraced:notes.app",
    "g2.untraced:features.notesFeature",
    "g2.untraced:entry",
    "g2.untraced:wiring.noteStoreForNotes"
  ],
  "risk": {
    "level": "low",
    "review": "not required"
  }
}
```
````

## The diff of the IR files

Against the frozen files of `examples/notes`. The `frozen:` record goes, because a draft has none. `sherpa: "0.2"` is what `ir bump` writes.

````diff
--- examples/notes/.sherpa/ir/notes.domain.yaml
+++ docs/m9/proposal/notes.domain.yaml
@@ -1,8 +1,8 @@
-sherpa: "0.1"
+sherpa: "0.2"
 kind: domain
 id: notes.domain
-version: 0.1.0
-status: frozen
+version: 0.1.1
+status: draft
 title: Notes domain
 description: A note and its life from draft to saved to archived.
 origin: {type: decision, ref: D-001}
@@ -81,16 +81,12 @@
     ignored:
       - states: [draft]
         events: [archive]
-        rationale: A draft was never stored, so there is nothing to archive.
+        rationale: "A draft was never stored, so there is nothing to archive: archiving a draft ends the use case with the error its step names."
 
 errors:
   - id: InvalidNote
     title: Invalid note
-    description: A note breaks an invariant.
+    description: A note breaks an invariant. Its field invariant holds the ID of the first invariant of the note's type, in the order written, that does not hold.
     origin: {type: decision, ref: D-002}
     fields:
-      - {id: invariant, type: string, title: Invariant, description: The ID of the invariant that does not hold.}
-frozen:
-  hash: sha256:fee9f91fed3953ccd2d6fe101d13d490d02383a99dbe3eaf94d4ab072f5634bd
-  approval: G2-notes.domain-a7d80409ada7
-  at: 2026-12-10T16:20:30.978Z
+      - {id: invariant, type: string, title: Invariant, description: "The ID of the first invariant of the note's type, in the order written, that does not hold."}
--- examples/notes/.sherpa/ir/note-store.port.yaml
+++ docs/m9/proposal/note-store.port.yaml
@@ -1,8 +1,8 @@
-sherpa: "0.1"
+sherpa: "0.2"
 kind: port
 id: notes.note-store
-version: 0.1.0
-status: frozen
+version: 0.1.1
+status: draft
 title: Note store
 description: Keeps notes on the device and gives them back.
 origin: {type: decision, ref: D-004}
@@ -37,7 +37,7 @@
     as: domain
     uses: [Note, NoteStatus]
     snapshot:
-      version: 0.1.0
+      version: 0.1.1
       hash: sha256:76fa230c888a08e27eba324243ad1ac57c1b482e952653e3c68163387655e8bb
       elements:
         - id: Note
@@ -75,7 +75,7 @@
 operations:
   - id: list
     title: List notes
-    description: Gives every stored note, saved and archived, most recently stored first.
+    description: "Gives every stored note, saved and archived, most recently saved first: a note's place is the time of its last save that returned, so a note that is replaced moves to the front."
     origin: {type: decision, ref: D-004}
     input: []
     output: list<domain.Note>
@@ -90,7 +90,7 @@
 
   - id: save
     title: Save a note
-    description: Stores a note. A note with an empty ID is new and gets one; otherwise the stored note with that ID is replaced.
+    description: Stores a note. A note with an empty ID is new and gets one; otherwise it replaces the stored note with that ID, or is stored under that ID when no stored note has it. A save that returns is kept when the app is closed or killed.
     origin: {type: decision, ref: D-005}
     input:
       - {id: note, type: domain.Note, title: Note, description: "The note to store, with the status it must have once stored."}
@@ -104,7 +104,7 @@
     postconditions:
       - id: hasId
         title: Has an ID
-        description: The stored note has an ID.
+        description: The stored note has an ID. The ID a new note gets differs from the ID of every note already stored.
         expr: result.id != ""
       - id: keepsId
         title: Keeps its ID
@@ -112,7 +112,7 @@
         expr: note.id == "" || result.id == note.id
       - id: sameContent
         title: Same content
-        description: Title, body and status are stored as given.
+        description: Title, body and status are stored as given. A save cut short before it returns, because the caller cancels it or the app is closed or killed, has stored the whole note or nothing, and has no later effect.
         expr: result.title == note.title && result.body == note.body && result.status == note.status
     timing: {mode: suspending, timeoutMs: 5000, onTimeout: Unavailable}
     threading: {call: any, completion: caller}
@@ -120,7 +120,7 @@
 errors:
   - id: Unavailable
     title: Storage unavailable
-    description: The store could not read or write, or took longer than the timeout.
+    description: "The store could not read or write, or took longer than the timeout. An operation that ends with it changed nothing and has no later effect: the stored notes are as they were before the call."
     origin: {type: decision, ref: D-009}
 
 stateMachine:
@@ -137,7 +137,3 @@
   transitions:
     - {id: listWhenReady, from: ready, event: list, to: ready, title: List, description: list runs and the store stays ready.}
     - {id: saveWhenReady, from: ready, event: save, to: ready, title: Save, description: save runs and the store stays ready.}
-frozen:
-  hash: sha256:f5743acbe4ec93d0a47a7f68de3ccbae124b531c2588aa091d4276d196f5f023
-  approval: G2-notes.note-store-d657ef1c498d
-  at: 2026-12-10T16:20:31.862Z
--- examples/notes/.sherpa/ir/notes.feature.yaml
+++ docs/m9/proposal/notes.feature.yaml
@@ -1,8 +1,8 @@
-sherpa: "0.1"
+sherpa: "0.2"
 kind: feature
 id: notes.feature
-version: 0.2.0
-status: frozen
+version: 0.2.1
+status: draft
 title: Notes
 description: The user lists, creates, edits and archives short text notes.
 origin: {type: decision, ref: D-001}
@@ -42,7 +42,7 @@
     as: domain
     uses: [Note, NoteStatus, NoteLifecycle]
     snapshot:
-      version: 0.1.0
+      version: 0.1.1
       hash: sha256:ec911f2fae1511cf412b9725c64549f4b9a906dade77f684c5bb3aa9c78c9510
       elements:
         - id: Note
@@ -115,7 +115,7 @@
     as: store
     uses: [list, save, Unavailable]
     snapshot:
-      version: 0.1.0
+      version: 0.1.1
       hash: sha256:d5aba358501fd439c2b27c5d7fe540142cbf08a23cf93fa0be122fa1e685c08e
       elements:
         - id: list
@@ -258,7 +258,7 @@
         check: {value: changed, type: domain.Note, else: ValidationFailed}
       - id: markSavedAgain
         title: Mark as saved
-        description: Sends save to the lifecycle of the note; an archived note ignores it.
+        description: Sends save to the lifecycle of the note; an archived note has no transition on save, so the step ends with the error it names.
         apply: {machine: domain.NoteLifecycle, event: save, to: changed, as: toStore, else: NotEditable}
       - id: storeChanged
         title: Store the note
@@ -285,7 +285,7 @@
     steps:
       - id: markArchived
         title: Mark as archived
-        description: Sends archive to the lifecycle of the note; a draft or an archived note ignores it.
+        description: Sends archive to the lifecycle of the note; a draft or an archived note has no transition on archive, so the step ends with the error it names.
         apply: {machine: domain.NoteLifecycle, event: archive, to: note, as: toStore, else: NotEditable}
       - id: storeArchived
         title: Store the note
@@ -946,7 +946,3 @@
     origin: {type: decision, ref: D-011}
     scope: [NoteList, NoteEdit]
     bounds: [the rules and skills of the target's pack]
-frozen:
-  hash: sha256:6644de440bcbaf5711fc6bba9a9792e586cc2a682cad7d65c1fa549ed6c4342a
-  approval: G2-notes.feature-c5f71440ea8d
-  at: 2026-12-11T10:30:23.162Z
--- examples/notes/.sherpa/ir/app.composition.yaml
+++ docs/m9/proposal/app.composition.yaml
@@ -1,8 +1,8 @@
-sherpa: "0.1"
+sherpa: "0.2"
 kind: composition
 id: notes.app
-version: 0.2.0
-status: frozen
+version: 0.2.1
+status: draft
 title: Notes app
 description: An app with the notes feature alone.
 origin: {type: decision, ref: D-008}
@@ -16,7 +16,7 @@
     as: notes
     uses: [main]
     snapshot:
-      version: 0.2.0
+      version: 0.2.1
       hash: sha256:269dc250bb38cd60f848742c606a2ad58a3d85bdebeb3f022bcaaa816d48ef6c
       elements:
         - id: main
@@ -29,7 +29,7 @@
     as: store
     uses: []
     snapshot:
-      version: 0.1.0
+      version: 0.1.1
       hash: sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945
       elements: []
 
@@ -61,7 +61,3 @@
     scope: app
 
 navigation: []
-frozen:
-  hash: sha256:8fd0d191f344c472b570f1aae0c4ba8619867732bcb3df21eb7990080258d1f2
-  approval: G2-notes.app-ef92cebe0b96
-  at: 2026-12-11T10:48:18.130Z
````
