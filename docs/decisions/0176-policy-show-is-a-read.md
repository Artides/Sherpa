# 0176 `policy.show` is a read

2026-12-14 · branch `sherpa/followup` · S0-16 of `docs/followup/plan.md` (N-2); closes `docs/sherpa.md` Appendix A #30 and the IDE plan's follow-up candidate 11.

**Decision.** `policy.show` gets `reads: true`, like `policy.showG3`. `api.policyShow` only loads the workspace and reads the stored verdicts (`loadVerdict` reads `.sherpa/policy/…` and parses it); it writes nothing. So it is answered at once and no longer waits in the write queue behind a long write.

**Tested.** `test/ide.test.ts` "policy.show is a read": sent while a `gate.run` writes, its answer arrives first. Before the flag it arrived after the write.

**Under P-E** the policy becomes the measured high-confidence criterion (S5-06); this decision fixes only the flag.

**IDE impact.** The method's flag in `rpc.describe` and `docs/protocol.md` changes ("reads, answered at once"). Queued as RQ-07 (the IDE's bindings are regenerated in Stream I).
