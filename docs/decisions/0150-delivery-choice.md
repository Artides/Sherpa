# 0150 Who chooses the delivery: the brief, the config, or an app by default

2026-12-13 · M17 · study §3.1; owner's answers 0140 (q1, q11).

**Decision.**

- One seam, `deliveryOf(ws, composition, target)` (`src/core/app.ts`), says how a composition is delivered on a target: `app`, `library`, or nothing when the pack offers neither form or the composition does not name the target. The choice comes from, in order: the config's `delivery.<target>`, the brief's `delivery` section, and `app` by default. `deliveryChoice` gives the form with its source (`config`, `brief`, `default`); `status` and `target show` report both, so the IDE reads them over RPC with no new method.
- The brief of a composition is found through its decision log (`.sherpa/decisions/<log>.yaml`, field `brief`), else the brief with the log's name.
- The brief gains an optional `delivery: [{target, form, turns}]`, written only when the developer settled it. The interviewer asks it with two options, an app to publish (the default) or a library for an app the developer already has. A brief with no section is an app everywhere, as the notes brief is: its G1 packet, and so its approval, do not change.
- G1 checks the section (`brief/delivery`): one entry per target of the project, each citing a turn of the developer, and a form the target's pack offers (`delivery/unsupported`). Each entry is traced like a statement (`g1.trace:<brief>:delivery.<target>`); an entry the verifier cannot trace is a **blocking** finding, since it decides what is built and published. The packet says it in one sentence, `delivery`.
- `delivery/mismatch` (error): the config and the brief disagree on a target. The IR check reports it, `sherpa generate` refuses to write that target, and G4's drift layer fails on it. `delivery/unsupported` is also reported by the IR check for a composition delivered in a form its pack lacks.
- A composition may be delivered differently on each target; the release keeps a build number when any target is an app.

**Why.** The delivery is intent, so it belongs in the brief and is approved at G1 (study §6); the config stays the place to override it per project, but never silently.
