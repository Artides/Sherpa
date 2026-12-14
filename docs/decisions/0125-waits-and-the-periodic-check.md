# 0125 Waits for a person, the periodic check, and the names kept for M16 and M13

2026-12-13 · M15 · study §1.9, question 10. Plan §M15 ("the periodic check of signing deadlines in `serve`, event `release`, is M15's"); `docs/m16/study-m16.md` §3.6.

**Decision.**

- **`waiting`** when a call ends because a person must act (exit 3): a result `needs-human`, a question, a change that stopped. It carries the call, the method, the artifact, the reason, and for a question its subject and IDs.
- **The periodic check.** `RpcServer.tick()` runs every `--watch` seconds (30 by default, 0 for none). It looks for files changed outside the server (the `workspace` event, by `outside`) and for inbox entries born, changed or gone (the `inbox` event), and runs the `PeriodicCheck`s it was given. Each check's event is sent when its findings change. The first tick sets the state the next ones compare with.
- **Reserved now**, refused with `-32601` and `data.reserved`: `target.show|link|unlink|secret|check`, `release.cut|show`, `tools.ensure` (M16), and the event `release` (M16, a `PeriodicCheck` on signing deadlines plus the calls of `target.*` and `release.*`). The parameter `change` is reserved for M13 on every method that does not declare it. When a milestone lands, its names move from `RESERVED` to `METHODS`, and a test fails if a name is in both.

**What was checked.** A G2 run that ends `needs-human` sends `waiting`. A question closed over the server is told as an inbox entry `gone` at the next tick, and a tick with nothing new tells nothing.

**Amended at M16's merge** (same day). M16's names left `RESERVED` for `METHODS`: `target.show|link|unlink|secret|check`, `release.cut|show`, `tools.ensure` (`tools.gradle` is a deprecated alias for one version), `app.facts` (named by the protocol's rule, family then verb, for `api.appFactsOf`), and G5 in the gate methods. `target.secret` takes only `ref`. The event `release` is sent after a `target.*` or `release.*` call, and by `RELEASE_CHECK`, the default periodic check (`releaseDeadlines`: store floors past or within 90 days, signing material from G5's last approval expiring within 30 days, no tool run). An `UnknownField` of M16 is a parameter error (`-32602`, exit 2). Only `change` (M13) stays reserved.

**Amended at M13's merge** (same day). M13's steps joined the `change` family: `change.start`, `change.verify`, `change.resultPacket`, `change.result`, `change.ready`, `change.status`, `change.rebase`, `change.count`, `change.cost`. A `ChangeBehind` ends with exit 3 and `waiting` (`data.waiting: "behind"`), as M8's stops do. M13 keeps a worktree's Change in the worktree, so the parameter `change` (one server for both folders) stays reserved, for a later minor version; today the IDE starts a second server with `--root <worktree>`.
