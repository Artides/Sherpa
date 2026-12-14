# 0114 Cancel, progress, a budget per Change, three numbers

2026-12-13 · M13 · plan §M13, 6.2; study m13 §1.7, §1.8, §3 questions 9, 10.

> **Amended, by what the code does (2026-12-14, `docs/sherpa.md` Appendix A, items 7 and 10).** Past a cap the step stops with exit 3 and a `waiting` event; only `budgets.run`, `ir` and `gate` pause with exit 4. The stop between parts (`Steps`) exists for Verify, the Result packet, the Result and `ready` only, and a model call under way is not waited for: the engine stops waiting instead of letting it finish.

**Decision.** Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

- Every long step of a Change takes an `AbortSignal`. It is read between parts and passed to tool runs; a model call in flight finishes and its answer is cached. A cancelled step throws `ChangeCancelled` and leaves the Change at its last step done.
- Progress: `{event: "progress", change, step, done, of, what, at}` through `onProgress` and the session's `onEvent`. The RPC server maps `rpc.cancel` to the signal and forwards `progress` (M15's file).
- Budget: the change caps of 6.2 (`budgets.change`, the high-risk pair for a high-risk IR) are checked before Verify and Result; past the soft cap a person decides, past the hard one nothing more is spent.
- Three numbers per Change: dollars (calls of its run log), machine minutes (durations of its gates, generations and checks, staged ones included), and people (decisions, interactions, human minutes). Human minutes: from shown or asked to the signed answer, at most 15 each, an upper estimate. They appear in `changeCost` and in `metrics --run CH-n` as `change`.

**Limits.** Human minutes are an estimate from timestamps; the integrator's measured minutes go in `measures.yaml` (0064).
