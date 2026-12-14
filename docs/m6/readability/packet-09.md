# Packet 09: Notes domain, a domain model, version 0.1.0

This is the first version.

**What it is for.** A note and its life from draft to saved to archived.

## Scenarios

This file has no scenarios of its own.

## What it does

- When note lifecycle is draft and save happens, it becomes saved.
- When note lifecycle is saved and save happens, it becomes saved.
- When note lifecycle is saved and archive happens, it becomes archived.
- Note must satisfy: title is not blank (The title has at least one character that is not white space).
- Note must satisfy: title length (The title has at most 120 characters).
- Note must satisfy: body length (The body has at most 10,000 characters).

## Assumptions

None.

## Open questions

- Can archived notes be looked at somewhere later? If nobody answers: No, archived notes are not shown anywhere.

## Risk

The risk is low.

## References

```json
{
  "ir": "notes.domain",
  "kind": "domain",
  "version": "0.1.0",
  "scenarios": [],
  "changed": [
    "machine/NoteLifecycle/transition/firstSave",
    "machine/NoteLifecycle/transition/putAway",
    "machine/NoteLifecycle/transition/saveAgain",
    "type/Note/invariant/bodyLength",
    "type/Note/invariant/titleLength",
    "type/Note/invariant/titleNotBlank"
  ],
  "findings": [],
  "risk": {
    "level": "low",
    "review": "not required"
  }
}
```
