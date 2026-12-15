# 0180 A Result is applied in a copy, then swapped in, or not at all; one writer at a time

2026-12-15 · branch `sherpa/followup` · S1-02 and S1-04 of `docs/followup/plan.md` (P-A, P-B; findings C-1, C-15, the partial half of S-6, S-3). Amends what `docs/sherpa.md` §6.6–6.7 said ("a freeze is not undone").

**Decision.**

- **The apply.** After a person signs a Result, the whole of it (the freezes in order, the dependents, the token's new value, the fate of the person's code, generation on every target, the G3 approvals) runs in a fresh copy of the project. Only when every step passed are the files that differ brought into the project, in one recorded step: the new files are copied under `.sherpa/changes/<id>/apply/`, a journal naming them is written whole, then each is renamed into place (the change record first). A failure anywhere leaves the project byte-identical; the change record says why the Result was not applied, and it can be asked for again.
- **Before the swap** the person's code of the flow (`change.files`) is copied to `.sherpa/changes/<id>/before-apply/`, committed with the flow.
- **A crash.** A process that dies before the journal leaves the project as it was; one that dies after it leaves a swap that the next writer finishes when it takes the lock.
- **One writer at a time** (S1-04): a command that writes, and each write `sherpa serve` runs, holds `.sherpa/.lock` (made with O_EXCL; pid, host, start and command in it). Another writer stops with exit 4 and the holder's details; reads take no lock. A lock whose process is gone on the same host is taken over. Every engine write goes to a temporary file renamed over the old one, so a file is whole or unchanged.

**Not done here.** The apply does not yet reuse the tree staged for the packet when nothing moved (it stages twice, S-5); the failure is not yet a question of the flow's next iteration, which comes with the green light (S2-01, S2-05).

**Tested.** `test/writer-lock.test.ts` (a second process holding the lock: exit 4 with the holder for a write, a read answered; a dead holder's lock taken over; a write killed before its rename leaves the old file); `test/swap.test.ts` (a swap stopped after its journal is finished by the next writer; one stopped before is removed); audit tests C-1a and C-1b (a Result failing on its second target changes nothing).

**IDE impact.** No "partially applied" state exists (RQ-10); "another process is writing", exit 4 with the holder (RQ-12).
