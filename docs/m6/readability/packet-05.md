# Packet 05: Notes, a feature, version 0.2.0

This version follows version 0.1.0.

**What it is for.** The user lists, creates, edits and archives short text notes.

## Scenarios

8 other scenario(s) stay as they were.

### A blank title is rejected (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes, new note (“New note”).
- When add tapped.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“   ”).
- Then title is now “   ”.
- When save tapped.
- Then storage notice (“The note could not be saved. Try again.”), save again (“Try again”) appear; failure is now Storage failed.
- When title changed (“Milk”).
- Then title is now “Milk”.

### An edit that makes a note invalid is rejected (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“   ”).
- Then title is now “   ”.
- When save tapped.
- Then storage notice (“The note could not be saved. Try again.”), save again (“Try again”) appear; failure is now Storage failed.

### A failed save can be retried (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When body changed (“today”).
- Then body is now “today”.
- When save tapped, the app asks the store to save, which fails (storage unavailable).
- Then storage notice (“The note could not be saved. Try again.”), save again (“Try again”) appear; failure is now Storage failed.
- When save tapped, the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).

### An archived note cannot be edited (changed)

- Given Note editor is opened with “Old”.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When save tapped.
- Then storage notice (“The note could not be saved. Try again.”), save again (“Try again”) appear; failure is now Storage failed.

## What changes

- **Storage notice, on Note list.** Before: Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed. After: Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed and it is Loaded.
- **Not editable notice, on Note list.** Before: Not editable notice (“This note can no longer be changed.”) is shown when Failure is Not editable. After: Not editable notice (“This note can no longer be changed.”) is shown when Failure is Not editable and it is Loaded.
- New. Save again (“Try again”) is shown with storage notice; it can be used when it is Editing; using it is save tapped.
- New. Leave (“Cancel”) is shown with not editable notice; using it is cancel tapped.

## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## Risk

The risk is low.

## Where people's code is used

- To the editor, new note is at rung L1, because the move from the list to the editor uses the motion token motion transition listToEdit.
- To the editor, existing note is at rung L1, because the move from the list to the editor uses the motion token motion transition listToEdit.

## How well the scenarios catch mistakes

They notice 88% of the small changes tried on the file.

- If “Archive the note” on Note list no longer set failure, no scenario would notice.
- If “Change the title” on Note editor no longer set failure, no scenario would notice.
- If “Change the body” on Note editor no longer set failure, no scenario would notice.
- If “Store the new note” on Note editor no longer set failure, no scenario would notice.
- If “Store the changed note” on Note editor no longer set failure, no scenario would notice.
- If “Leave after saving” on Note editor led to another state, no scenario would notice.
- If “Leave without saving” on Note editor led to another state, no scenario would notice.

## References

```json
{
  "ir": "notes.feature",
  "kind": "feature",
  "version": "0.2.0",
  "since": "0.1.0",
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
  "changed": [
    "screen/NoteEdit/node/leaveLocked",
    "screen/NoteEdit/node/retrySave",
    "screen/NoteList/node/notEditableNotice",
    "screen/NoteList/node/storageNotice"
  ],
  "findings": [],
  "risk": {
    "level": "low",
    "review": "not required"
  },
  "unnoticed": [
    "dropAssign:NoteList.startArchive.failure",
    "dropAssign:NoteEdit.editTitle.failure",
    "dropAssign:NoteEdit.editBody.failure",
    "dropAssign:NoteEdit.saveNew.failure",
    "dropAssign:NoteEdit.saveExisting.failure",
    "retarget:NoteEdit.leaveAfterSave",
    "retarget:NoteEdit.leaveWithoutSaving"
  ]
}
```
