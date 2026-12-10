# 0016 Frozen versions and how dependents see them

2026-12-10 · proposed at M1

Freezing writes the hash, the approval and the time into the file and copies it to `.sherpa/ir/frozen/<id>/<version>.yaml`. The copy is never edited (`freeze/tampered`); the working file changes only after `sherpa ir bump`, which makes it a draft of the next version and writes an impact report. A frozen dependent keeps resolving its provider to the frozen copy of the version in its snapshot, so bumping a provider never invalidates what is frozen.

- patch: the vectors of the new version must equal those of the frozen one, and what the file provides must not change.
- minor: may add; may not remove or change what it provides.
- major: anything; the impact report sends every dependent back to G2.

An IR freezes only when every IR it requires is frozen (`freeze/provider`).
