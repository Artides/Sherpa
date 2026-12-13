# 0143 App facts in the IR: capabilities, data uses, icon and launch, lowered by the packs

2026-12-13 · M16 · study §3.1, §3.5; owner's answer 0140 (q10). Answers plan §5.2's wait for the lowering of marks; amends 0083 (permissions in the hosts).

**Decision.**

- Port IR, additive at format 0.2: `capabilities: [{capability, purpose: {<lang>: text}, required?}]` from a neutral set (motion, location, camera, … `background.after-restart`), and `data: [{kind, leaves, linked, tracking}]` from a neutral set of kinds. Composition: `app.icon` (`flat` required, `foreground`, `monochrome`, png assets) and `app.launch` (`background`, a colour token; `mark`, a png). Asset format `png`.
- A pack's `deliver.capabilities.<c>` and `deliver.data.<k>` say what each becomes on its target: `declares` by kind (`usage` keys, `permission`s, `background` modes), `apis` (regular expressions of the calls that need it), `entitlement`, `category` (the privacy category). `deliver.reasons` lists required-reason APIs with their codes; `deliver.marks` names the schema of `annotations.marks.<target>`.
- `src/core/app.ts` `appFacts(ws, composition, target)` is the neutral, per-target view every project template, G4's comparison and G5's packet read. A capability counts only from a port with a module on that target (an optional port's default declares nothing, 0102).
- G2: `app/lowering` (a capability or data kind without a pack entry on a target where it has a module; tracking data must be linked), `app/purpose` (a purpose in every language of the app's catalogs; no capability twice), `app/icon` (the PNG header: square, at least 1024 for flat and 432 otherwise, the flat one opaque), `app/launch` (the token exists), `ladder/mark` (a mark is valid against the pack's mark schema and its reason codes are the pack's). `l0Strings` now skips only `app.targets`, so a platform word in a purpose is `l0/platform-name`.
- P6 (0140 q10): a capability or data use new in a version, or a purpose said in other words, is a reason of the exception packet a person signs.

**Limits.** The data-safety form of Google Play is filled in its console; the Android pack gives only the category.
