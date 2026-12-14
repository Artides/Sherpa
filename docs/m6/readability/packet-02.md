# Packet 02: Notes, a feature, version 0.1.0

This is the first version.

**What it is for.** The user lists, creates, edits and archives short text notes.

## Scenarios

### The list shows the saved notes (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 2 (“Milk”, “Old”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).

### An empty list says so (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes, new note (“New note”).

### A failed load can be retried (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which fails (storage unavailable).
- Then the screen Note list is on top, failed; it shows load failure (“The notes could not be loaded.”), retry (“Try again”).
- When retry tapped, the app asks the store to list notes, which answers none.
- Then Note list becomes loaded; empty list (“No notes yet”), notes, new note (“New note”) appear; load failure (“The notes could not be loaded.”), retry (“Try again”) go away.

### Create a note (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes, new note (“New note”).
- When add tapped.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“Milk”).
- Then title is now “Milk”.
- When body changed (“2 litres”).
- Then body is now “2 litres”.
- When save tapped, the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).

### A blank title is rejected (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers none.
- Then the screen Note list is on top, loaded; it shows empty list (“No notes yet”), notes, new note (“New note”).
- When add tapped.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“   ”).
- Then title is now “   ”.
- When save tapped.
- Then failure is now Validation failed.
- When title changed (“Milk”).
- Then title is now “Milk”; failure is now an empty text.

### Edit a note (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“Oat milk”).
- Then title is now “Oat milk”.
- When save tapped, the app asks the store to save, which answers “Oat milk”; the app asks the store to list notes, which answers 1 (“Oat milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).

### A failed save can be retried (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When body changed (“today”).
- Then body is now “today”.
- When save tapped, the app asks the store to save, which fails (storage unavailable).
- Then storage notice (“The note could not be saved. Try again.”) appears; failure is now Storage failed.
- When save tapped, the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).

### Archive a note (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When archive tapped (“Milk”), the app asks the store to save, which answers “Milk”; the app asks the store to list notes, which answers 1 (“Milk”).
- Then empty list (“No notes yet”) appears; open the note (“…”), archive the note (“Archive”) go away; notes is now none.

### A failed archive is reported (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When archive tapped (“Milk”), the app asks the store to save, which fails (storage unavailable).
- Then storage notice (“The note could not be saved. Try again.”), dismiss (“Dismiss”) appear; failure is now Storage failed.
- When notice dismissed.
- Then storage notice (“The note could not be saved. Try again.”), dismiss (“Dismiss”) go away; failure is now an empty text.

### Cancel stores nothing (new)

- Given the person opens the app at Note list; the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).
- When note tapped (“Milk”).
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When title changed (“Changed”).
- Then title is now “Changed”.
- When cancel tapped, the app asks the store to list notes, which answers 1 (“Milk”).
- Then the screen Note list is on top, loaded; it shows notes, open the note (“…”), archive the note (“Archive”), new note (“New note”).

### An archived note cannot be edited (new)

- Given Note editor is opened with “Old”.
- Then the screen Note editor is on top, editing; it shows title input (“Title”), body input (“Body”), save (“Save”), cancel (“Cancel”).
- When save tapped.
- Then not editable notice (“This note can no longer be changed.”) appears; failure is now Not editable.

## What it does

- When Note list is loading and notes loaded happens, it becomes loaded; it sets notes.
- When Note list is loading and load failed happens, it becomes failed.
- When Note list is failed and retry tapped happens, it becomes loading.
- When Note list is loaded and add tapped happens, it becomes loaded; it goes to the editor, new note.
- When Note list is loaded and note tapped happens, it becomes loaded; it goes to the editor, existing note.
- When Note list is loaded and archive tapped happens, it becomes archiving; it sets failure; it runs archive a note.
- When Note list is archiving and note archived happens, it becomes loading.
- When Note list is archiving and archive failed happens, it becomes loaded; it sets failure.
- When Note list is loaded and editor closed happens, it becomes loading.
- When Note list is loaded and notice dismissed happens, it becomes loaded; it sets failure.
- Is empty holds when it is Loaded and the number of Notes is 0.
- Is busy holds when it is Loading or it is Archiving.
- Busy indicator is shown when Is busy.
- Load failure (“The notes could not be loaded.”) is shown when it is Failed.
- Retry (“Try again”) is shown with load failure; using it is retry tapped.
- Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed.
- Dismiss (“Dismiss”) is shown with storage notice; using it is notice dismissed.
- Not editable notice (“This note can no longer be changed.”) is shown when Failure is Not editable.
- Dismiss (“Dismiss”) is shown with not editable notice; using it is notice dismissed.
- Empty list (“No notes yet”) is shown when Is empty.
- Notes is shown when it is Loaded or it is Archiving.
- Open the note (“…”) is shown with notes; it can be used when it is Loaded; using it is note tapped.
- Archive the note (“Archive”) is shown with notes; it can be used when it is Loaded; using it is archive tapped.
- New note (“New note”) is shown when it is not Failed; it can be used when it is Loaded; using it is add tapped.
- When Note editor is editing and title changed happens, it becomes editing; it sets title, failure.
- When Note editor is editing and body changed happens, it becomes editing; it sets body, failure.
- When Note editor is editing and save tapped happens, if Is new, it becomes saving; it sets failure; it runs create a note.
- When Note editor is editing and save tapped happens, it becomes saving; it sets failure; it runs edit a note.
- When Note editor is saving and note saved happens, it becomes closed; it goes back to the list.
- When Note editor is saving and save failed happens, it becomes editing; it sets failure.
- When Note editor is editing and cancel tapped happens, it becomes closed; it goes back to the list.
- Is new holds when the status of Note is Draft.
- Title input (“Title”) is always shown; it can be used when it is Editing; using it is title changed.
- Body input (“Body”) is always shown; it can be used when it is Editing; using it is body changed.
- Saving is shown when it is Saving.
- Storage notice (“The note could not be saved. Try again.”) is shown when Failure is Storage failed.
- Not editable notice (“This note can no longer be changed.”) is shown when Failure is Not editable.
- Save (“Save”) is always shown; it can be used when it is Editing; using it is save tapped.
- Cancel (“Cancel”) is always shown; it can be used when it is Editing; using it is cancel tapped.
- Step 1 of list notes: read every stored note; it asks the store to list notes; if that fails (storage unavailable), list notes fails (load failed).
- Step 2 of list notes: keep the saved ones.
- Step 1 of create a note: make a draft.
- Step 2 of create a note: check the note.
- Step 3 of create a note: mark as saved.
- Step 4 of create a note: store the note; it asks the store to save; if that fails (storage unavailable), create a note fails (storage failed).
- Step 5 of create a note: give the stored note.
- Step 1 of edit a note: apply the changes.
- Step 2 of edit a note: check the note.
- Step 3 of edit a note: mark as saved.
- Step 4 of edit a note: store the note; it asks the store to save; if that fails (storage unavailable), edit a note fails (storage failed).
- Step 5 of edit a note: give the stored note.
- Step 1 of archive a note: mark as archived.
- Step 2 of archive a note: store the note; it asks the store to save; if that fails (storage unavailable), archive a note fails (storage failed).
- Step 3 of archive a note: give the stored note.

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
- If “Change the body” on Note editor no longer set failure, no scenario would notice.
- If “Store the new note” on Note editor no longer set failure, no scenario would notice.
- If “Store the changed note” on Note editor no longer set failure, no scenario would notice.
- If “Leave after saving” on Note editor led to another state, no scenario would notice.
- If “Leave without saving” on Note editor led to another state, no scenario would notice.
- If edit a note no longer made the check “Check the note”, no scenario would notice.

## References

```json
{
  "ir": "notes.feature",
  "kind": "feature",
  "version": "0.1.0",
  "scenarios": [
    "listShowsSavedNotes",
    "emptyListSaysSo",
    "loadFailsThenRetry",
    "createANote",
    "blankTitleIsRejected",
    "editANote",
    "saveFailsThenSucceeds",
    "archiveANote",
    "archiveFails",
    "cancelKeepsTheNote",
    "archivedNoteCannotBeEdited"
  ],
  "changed": [
    "screen/NoteEdit/derived/isNew",
    "screen/NoteEdit/node/bodyInput",
    "screen/NoteEdit/node/cancel",
    "screen/NoteEdit/node/lockedNotice",
    "screen/NoteEdit/node/save",
    "screen/NoteEdit/node/saveNotice",
    "screen/NoteEdit/node/saving",
    "screen/NoteEdit/node/titleInput",
    "screen/NoteEdit/transition/editBody",
    "screen/NoteEdit/transition/editTitle",
    "screen/NoteEdit/transition/leaveAfterSave",
    "screen/NoteEdit/transition/leaveWithoutSaving",
    "screen/NoteEdit/transition/reportSaveFailure",
    "screen/NoteEdit/transition/saveExisting",
    "screen/NoteEdit/transition/saveNew",
    "screen/NoteList/derived/isBusy",
    "screen/NoteList/derived/isEmpty",
    "screen/NoteList/node/addNote",
    "screen/NoteList/node/archiveRow",
    "screen/NoteList/node/busy",
    "screen/NoteList/node/dismissNotEditableNotice",
    "screen/NoteList/node/dismissStorageNotice",
    "screen/NoteList/node/emptyList",
    "screen/NoteList/node/loadError",
    "screen/NoteList/node/notEditableNotice",
    "screen/NoteList/node/noteRows",
    "screen/NoteList/node/openNote",
    "screen/NoteList/node/retry",
    "screen/NoteList/node/storageNotice",
    "screen/NoteList/transition/dismissNotice",
    "screen/NoteList/transition/openExisting",
    "screen/NoteList/transition/openNew",
    "screen/NoteList/transition/reloadAfterArchive",
    "screen/NoteList/transition/reloadAfterEdit",
    "screen/NoteList/transition/reportArchiveFailure",
    "screen/NoteList/transition/retryLoad",
    "screen/NoteList/transition/showLoadFailure",
    "screen/NoteList/transition/showNotes",
    "screen/NoteList/transition/startArchive",
    "useCase/archiveNote/step/giveArchived",
    "useCase/archiveNote/step/markArchived",
    "useCase/archiveNote/step/storeArchived",
    "useCase/createNote/step/draftIt",
    "useCase/createNote/step/giveStored",
    "useCase/createNote/step/markSaved",
    "useCase/createNote/step/storeIt",
    "useCase/createNote/step/validateDraft",
    "useCase/editNote/step/changeIt",
    "useCase/editNote/step/giveChanged",
    "useCase/editNote/step/markSavedAgain",
    "useCase/editNote/step/storeChanged",
    "useCase/editNote/step/validateChanged",
    "useCase/listNotes/step/keepSaved",
    "useCase/listNotes/step/readAll"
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
    "retarget:NoteEdit.leaveWithoutSaving",
    "dropCheck:editNote.validateChanged"
  ]
}
```
