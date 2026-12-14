# Packet 03: Notes, a feature, version 0.2.0

This version follows version 0.1.0.

**What it is for.** The user lists, creates, edits and archives short text notes.

## Scenarios

### The list shows the saved notes (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 2 (“Milk”, “Old”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).

### An empty list says so (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes.

### A failed load can be retried (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which fails (storage unavailable).
- Then the screen Note list is on top, failed; it shows load failure (“The notes could not be loaded.”), retry (“Try again”), new note (“New note”).
- When retry tapped, the app asks the store to list notes, which answers none.
- Then Note list becomes loaded; empty list (“No notes yet”), notes appear; load failure (“The notes could not be loaded.”), retry (“Try again”), new note (“New note”) go away.

### Create a note (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes.
- When add tapped.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“Milk”).
- Then title is now “Milk”.
- When body changed (“2 litres”).
- Then body is now “2 litres”.
- When save tapped, the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).

### A blank title is rejected (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes.
- When add tapped.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“   ”).
- Then title is now “   ”.
- When save tapped.
- Then failure is now Validation failed.
- When title changed (“Milk”).
- Then title is now “Milk”; failure is now an empty text.

### An edit that makes a note invalid is rejected (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“   ”).
- Then title is now “   ”.
- When save tapped.
- Then failure is now Validation failed.

### Edit a note (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“Oat milk”).
- Then title is now “Oat milk”.
- When save tapped, the app asks the store to save, which answers “Oat milk”; the app asks the store to list notes, which answers 1 (“Oat milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).

### A failed save can be retried (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When body changed (“today”).
- Then body is now “today”.
- When save tapped, the app asks the store to save, which fails (storage unavailable).
- Then storage notice (“The note could not be saved. Try again.”), save again (“Try again”) appear; failure is now Storage failed.
- When save tapped, the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).

### Archive a note (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).
- When archive tapped (“Milk”), the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then empty list (“No notes yet”) appears; open the note (“…”), archive the note (“Archive”) go away; notes is now none.

### A failed archive is reported (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).
- When archive tapped (“Milk”), the app asks the store to save, which fails (storage unavailable).
- Then storage notice (“The note could not be saved. Try again.”), dismiss (“Dismiss”) appear; failure is now Storage failed.
- When notice dismissed.
- Then storage notice (“The note could not be saved. Try again.”), dismiss (“Dismiss”) go away; failure is now an empty text.

### Cancel stores nothing (changed)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“Changed”).
- Then title is now “Changed”.
- When cancel tapped, the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”).

### An archived note cannot be edited (changed)

- Given Note editor is opened with “Old”.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When save tapped.
- Then not editable notice (“This note can no longer be changed.”), leave (“Cancel”) appear; failure is now Not editable.

## What changes

- **Storage notice, on Note list.** Before: Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed. After: Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed and it is Loaded.
- **Not editable notice, on Note list.** Before: Not editable notice (“This note can no longer be changed.”) is shown when Failure is Not editable. After: Not editable notice (“This note can no longer be changed.”) is shown when Failure is Not editable and it is Loaded.
- **New note, on Note list.** Before: New note (“New note”) is shown when it is not Failed; it can be used when it is Loaded; using it is add tapped. After: New note (“New note”) is shown when it is Failed; it can be used when it is Loaded; using it is add tapped.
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

They notice 90% of the small changes tried on the file.

- If “Archive the note” on Note list no longer set failure, no scenario would notice.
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
    "screen/NoteList/node/addNote",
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
    "dropAssign:NoteEdit.editBody.failure",
    "dropAssign:NoteEdit.saveNew.failure",
    "dropAssign:NoteEdit.saveExisting.failure",
    "retarget:NoteEdit.leaveAfterSave",
    "retarget:NoteEdit.leaveWithoutSaving"
  ]
}
```
