# 0142 One owner-signed release record per app: identity and version

2026-12-13 · M16 · study §3.3; owner's answers 0140 (q2, q3). A third signed chain beside 0046's two, under the same trust root.

**Decision.**

- `.sherpa/release/<composition>/NNNN.yaml`, schema `schemas/release.schema.json`: `version`, `previous` (the sha256 of the version before, `null` for the first), `app`, `release: {version: x.y.z, build}`, `targets.<target>.<field>` (an open map, checked against the packs' identity settings, study §3.9 item 5), `signedBy`, `signature` (SSH, namespace `sherpa-release`).
- Every read checks the chain (`release/chain`: order, file names, `previous`), the shape (`release/shape`), that the signer is an owner in the current trusted approvers file and the signature holds (`release/signer`), and that the version and build only grow (`release/monotonic`). A record with any problem has no head: nothing in it counts, and nobody can add to it until it is repaired.
- Values: each field is an identity setting of its target's pack, matches its pattern or values, has a value per environment when the pack says so, and differs between environments when `unique` (`release/field`).
- Only an owner signs, for every change (0140 q3): `target link` of identity fields and `release cut` write the next version; any other key is refused (exit 5).
- The release units of a project (`data: release`, 0145) carry the head's values into the bytes, outside the G3 hash: a team change or a cut reopens no G3 approval. With no record, a placeholder (`local.sherpa.<app>`, `.debug`, 0.0.0, build 0) builds and runs locally, and no store accepts it.

**What was checked.** `test/release.test.ts`: link and two cuts (build 1, 2); a reviewer's and a stranger's key refused with nothing written; a version edited after signing (`release/signer`), renamed out of order (`release/chain`), an earlier version edited (`release/chain`); a signer who stops being an owner; a release below the current one; bad patterns, a shared id between environments, an unknown field.

**Engine decisions not in 0140.** Taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160). Only `release` units see the record (`release`, `identity`, `release.is`); every other unit is made and keyed without it, so a release or a team change makes no other unit stale on any target. Found by `test/project.test.ts`: before, a release on iOS left the Android units stale at G4.
