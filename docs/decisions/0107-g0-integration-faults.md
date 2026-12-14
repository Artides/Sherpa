# 0107 Two faults the integration's G0 found: a file the schema refuses, and a node's error in the view

2026-12-13 · integration · from the second G0 run on a copy of the sample (`notes-write-golden` and `notes-generate` failed; the other eight cases passed).

**1. The IR writer never rewrote a file its schema refused.**
- The writer named an assumption of the port `A-1`, as the brief names it. An IR ID has no hyphen, so the file did not load.
- From the second attempt on, the loop repairs with the reviser's operations every file that parses. But operations reach only a file that loads, and the repair skipped the port without a word.
- The two attempts left made no call. The writer stopped with the port refused, and no feature was ever written.
- **Fix:** a file that does not load is written again by the writer, with the schema's diagnostics as its feedback (`loads`, `src/core/spec/writer.ts`). Test: `test/writer.test.ts`, "asks the writer again, not the reviser, for a file its schema refuses".

**2. The packs said nothing about a node's `error`.**
- Android's implementer (Haiku) stopped at a specification gap on `titleInput`, which has `error: {when: failure == "ValidationFailed", text: noteInvalid}`. The skill allows no condition on fields in a view, only `state.visible` and `state.enabled`, and it does not say how an error is shown.
- In the first run the model happened to write what the sample has.
- **Fix:** both implementer skills now say it. The error is shown right after its node while `when` holds, and `when` is the only condition on fields a view writes. On Android a text field takes `isError` and `supportingText`; on iOS a red `Text` follows the node.
- The sample's model units only revalidate: their bytes are checked again, and no model is called.
