# 0006: The base of a flow act is the record's version, read with the status

**Status:** accepted for I3, 2026-12-14 (the IDE's own choice inside plan rule 3.4).

## Context

Plan rule 3.4: a write that declares `base` sends the version last read, and on `-32001` the IDE reads again and shows,
without retrying. For `flow.*` the server compares `base` with the version of `.sherpa/changes/CH-n.yaml`
(`artifactVersion`, `src/core/ide.ts:37`): `sha256:` of the file's bytes. `flow.status` does not return that version, and
`workspace` events give it only for the files a call changed.

## Decision

- `Acts::observe` reads the record file's version, then `flow.status`, then the version again, and repeats until the two
  versions agree: the act is based on exactly the status the person was shown. The IDE reads the file; it never writes it.
- The window compares, just before an act, the status it showed with one read again; when they differ the act is not sent
  and the person sees "moved", with their typed text kept.
- A person's act that the engine fails while the flow has moved is reported as moved too (F-15: in the interview the
  record does not change, so no `-32001` comes).

## Verified

`ide-core/tests/flows_live.rs`: the version computed by the IDE was accepted by the real engine as `base`; an act based on
a version older than one machine step was refused with `-32001`, naming that version.

## Alternatives refused

- **Send no `base`:** a second window's act would be overwritten silently in phases where the record moves.
- **Take versions only from `workspace` events:** a flow started before the window opened has no event to read from.
