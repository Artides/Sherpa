# Packet 07: Note store, a port, version 0.1.0

This is the first version.

**What it is for.** Keeps notes on the device and gives them back.

## Why a person signs this

- The file is high risk: l4-port.
- It is a port to code people write (rung L4): its owner, notes-platform-team, signs.

Who signs: the owner of the port, or an owner of the project.

## Scenarios

This file has no scenarios of its own.

## What it does

- When note store states is ready and list notes happens, it becomes ready.
- When note store states is ready and save a note happens, it becomes ready.
- List notes, with after: no drafts; it may fail (storage unavailable).
- Save a note, with before: not a draft, after: has an id, after: keeps its id, after: same content; it may fail (storage unavailable).

## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## Risk

The risk is high; l4-port.

## Where people's code is used

- Note store states is at rung L4, because notes are stored through a native port, Note store states, implemented by a human-owned module per target.

## References

```json
{
  "ir": "notes.note-store",
  "kind": "port",
  "version": "0.1.0",
  "scenarios": [],
  "changed": [
    "machine/NoteStore/transition/listWhenReady",
    "machine/NoteStore/transition/saveWhenReady",
    "operation/list",
    "operation/save"
  ],
  "findings": [],
  "risk": {
    "level": "high",
    "review": "run"
  }
}
```
