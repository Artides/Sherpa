# M16: the native project and the release identity — study before code

2026-12-13 · lead architect · worktree `sherpa-integration`, branch `integration` at 385811c, read with the integrator's uncommitted edits to `examples/notes/.sherpa/config.yaml`, `scripts/demo.sh` and `test/support/stand-in.ts` (line numbers below are of the working tree). This study harmonizes two independent proposals, one on the generated project (A) and one on release identity (B). The owner asked for the step to be planned and queued, with no decision written until the questions in §8 are answered. Plan: `docs/review/3-piano-rivisto.md` §5.2 (line 278), §7, §M10, §M14, §M15. Decisions read: 0023, 0028, 0029, 0030, 0041, 0046, 0082, 0083, 0090, 0100–0105. Studies read: `docs/m9`, `docs/m10`, `docs/m12`, `docs/m14`. Also read: `docs/followups.md`. Decisions of this milestone: 0140–0149.

[V] marks what I verified in the code. [P] marks what I propose. [C] marks a claim of A or B that I corrected. Nothing was built or run, and no Xcode or Gradle command was run.

## 0. In one paragraph

Sherpa's deliverable becomes, on each target whose pack has `deliver.app`, a native app project that can be built, signed and published. Only neutral facts go into the IR: on the composition, the display name (it exists), the icon and the launch look; on ports, `capabilities` and `data` uses. Every permission, usage text and privacy declaration is derived from those facts by the pack, never written twice. Every other value a target needs is a **setting declared by its pack**, in one of five scopes (`identity`, `project`, `machine`, `person`, `secret`). The engine knows the scopes, never the fields. This one settings model replaces `adapters`. The values that say whose app it is (team, app ids per environment, upload certificate) and which release it is (version, build) live in **one owner-signed release record per app**, a chain built like the approvers file. Generated **release units**, a small data file per target, carry them into the project's bytes; those units are outside the G3 code hash. Machine, person and secret values reach the tools only when a command runs. G4 gains a reproducible fifth layer, `project`: an unsigned release build, and a comparison of what the product declares with what the IR derives. A new **G5** holds everything that depends on a machine, a secret or the date: the record, store floors, local signing checks, the signed package, and the owner's approval. `sherpa target show|link|unlink|secret|check` handles settings, and `sherpa release cut|show` handles versions. Pinned tools move into packs. 0041 is superseded, and the host apps go.

**M16 delivers the app only** (the owner narrowed the scope after 0140). It is Sherpa's first deliverable ready for mobile app development. Library delivery is designed and deferred to **M17** (`docs/m17/study-m17.md`, which starts from the text moved out of this study). M16 leaves the door open in the cheap, explicit ways listed in §3.9, so that M17 is additive and breaks nothing.

## 1. Where the milestone sits, and why

- **Number M16, run before M15** [P]. Numbers in the plan are identities, not an order: M14 already runs before M12 and M13 (`docs/m14/study-m14.md`, header). No slot between M10 and M15 is free without renumbering three milestones, and renumbering would break the decision ranges of `docs/parallel.md`. So: M16, stream H, branch `s/m16-project`, decisions 0140–0149 (0130–0139 are M11's, 0120–0129 are M15's).
- **What it depends on, all already on `integration`.**
  - M14: optional ports and their `Default{Port}` (0102), hook bodies (0101), view tests by target (0105), the IR format 0.2 (0104).
  - M10's code: `examples/steps`, the port owner (0080), pinned Gradle (0082), the hosts M16 replaces (0083).
  - M12: template units cannot be adopted (0090); drift states.
- **What depends on it.**
  - M15 (the IDE server), because the IDE needs `target.*`, `release.*` and G5 over RPC.
  - The integrator's **M10 real-model run** (`docs/m10/study-m10.md` §5), so that the pilot is written with `capabilities` and delivered as a project (question 9).
  - M11 (E1 on the pilot) follows that run.
  - M13 does not depend on it. M13 can run in parallel, and it rebases on M16's G4 layer if M16 merges first.
- **One bump of everything, together** [P]. The G0 fingerprint hashes the whole `schemas/` tree, which blocks every role, and the pack folders, which block the implementer and the verifier (`src/core/eval/run.ts:73-81`, M9's groups) [V]. The pack version is in every model unit's key (`src/core/generate/plan.ts:220-225`) [V]. So M16 lands in one merge:
  - every schema change: IR (additive at format 0.2, no format bump), config, pack and release record;
  - one pack bump of both packs, 0.2.0 → 0.3.0;
  - one prompt change: the IR writer learns `capabilities` and `data`. The interviewer and brief-writer prompts and the `notes-interview-vague` case do not change in M16 (they change in M17).

  **The interviewer is still blocked until the re-acceptance** [V]. Its own role group does not change, but the `schemas` group blocks every role (`SHARED = {schemas: "all", …}`, `src/core/eval/run.ts:116`), and M16 changes schemas. Nothing is added by this: the one re-acceptance of the M10 run re-runs every case anyway, `notes-interview-vague` included, unchanged.
  
  After that merge:
  - the sample `examples/notes` is regenerated once, with no model call (template and data units are written; model units are revalidated by a build, as in M6a);
  - G0 is re-accepted once. That re-acceptance is the one the M10 run already plans and budgets ($1.5–3, `docs/m10/study-m10.md` §5 step 2), and it also covers `notes-interview-vague` as M10 wrote it.
  
  No frozen IR file of the sample changes (§3.1: the identifier is no longer IR, and the icon is optional until G5).

## 2. What was verified, and what was corrected

| Claim | Status |
|---|---|
| `app` holds only `name`, `targets` (`schemas/ir/composition.schema.json:10-17`) | [V] |
| Marks are checked only for a ladder justification and a pack (`checks.ts:808-812`; the plan's line 278 still cites 772-776) | [V] The plan's line number is stale |
| `l0Strings` skips the key `app` (`checks.ts:833`) | [V] It skips the key **wherever it appears**, so the fix is to skip `app.targets` only |
| The core names platforms in `checks.ts:22-26`, `checks.ts:860`, `api.ts:814`, `adapter.ts:64-66` and `gradle.ts` | [V] [C] The two word lists in `checks.ts` are **deny-lists**, a guard of neutrality, not knowledge of a platform. Moving them to the packs (A §1.7) would stop "Android" being caught in a workspace that has only the iOS pack. They stay. `api.ts:814`, `adapter.ts:64-66` and `gradle.ts` go (§3.6). Also: tool folders are named in `api.ts:428`, `api.ts:878` and `eval/run.ts:36`, and they become the packs' `ignore` |
| Every workspace unit is in every IR's G3 hash (`g3.ts:104`, `g4.ts:178`) | [V] So a new workspace unit would reopen all 8 G3 approvals of the sample, unless its gates are scoped (§3.4) |
| The lock's content hash is of the body without its header | [V] (`write.ts:46`). A pack bump alone does not reopen G3 |
| Drift ignores only hidden folders, `build`, `DerivedData` (`drift.ts:28-39`) | [V] `xcuserdata/` would be `unknown` |
| `when:` on workspace units is only `usesWire` (`plan.ts:307`; A cites 288) | [V] Line moved |
| The fake exec sends `archive` and `bundleRelease` to `"test"`, and `args.find(-only-testing)!` throws (`test/support/code-side.ts:85,99`) | [V] |
| `adapter.ts:52-54`: `adapters` and `~/`; `:72` error "set adapters.<target>.<key>" | [V] |
| The packs declare their settings only in comments (`packs/ios/pack.yaml:70-71`, `packs/android/pack.yaml:76`) | [V] |
| `pack.schema.json:202` "Only the adapter reads secrets", with no mechanism | [V] |
| `rpc.ts:224` events | [C] At `rpc.ts:232` |
| `rolesFor` needs `if (gate === "G5") return ["owner"]` (B §4) | [C] `rolesFor` already returns `["owner"]` for any gate other than G2 and G3 (`approvers.ts:144`). G5 needs no code there, only a test |
| "A human approval of G4 is still required" (A §1.4) | [C] **G4 has no approval of its own.** `gate approve` takes G1–G3 (`src/cli/main.ts:19`). G4's layer 4 `pipeline` is `needs-human` until every G3 below it is approved (`g4.ts` layer 4). So G5 would be the first gate after G3 with an approval of its own, which is one more reason to keep G4 reproducible and put the release in G5 |
| `parseArgs` keeps the last value of a flag (`main.ts:90-98`) | [V] A repeated `--set` needs a list |
| `gradle.test.ts:63-92` edits the config | [V] It strips and re-adds `adapters.android.gradle` with a regular expression |
| Hosts: `targetSdk = 35`, `versionCode = 1`, `applicationId` (`examples/*/app/android/build.gradle.kts:9-14`); `INFOPLIST_KEY_NSMotionUsageDescription` (`StepsHost.xcodeproj/project.pbxproj:282,306`) | [V] |
| The pack is below Play's floor | [V] `packs/android/pack.yaml:7` pins `compileSdk 35` and AGP 8.9.1 and has **no `targetSdk`**; the hosts set 35. The owner's wiki (`topics/android-platform.md`, re-checked 2026-12-02) says Play requires target API 36 for new apps and updates since 2026-08-31, and API 37 from August 2027. An app built today could not be uploaded. See §3.8 |
| Xcode 27.2 has a JSON project format; XcodeGen 2.46 still writes `pbxproj` | [V] Wiki, observed once. [C] The iOS pack pins **Xcode 27.1** (`packs/ios/pack.yaml:7`), and the format was introduced in 27.2. Whether 27.1 reads it is a measurement, and the 0.3.0 bump may move the pin to 27.2 |
| iOS view tests read an empty tree in an SPM test (0105), while a field note read full trees with `UIWindow` plus automation | [V] The two do not agree. A hosted test in a real app process is the measurement that settles it (question 8) |
| `stand-in.ts` "copies `app/`" (A §7.1) | [C] `bareCopy` copies the whole sample (`stand-in.ts:47`). Deleting `app/` needs no change there. Only `steps.ts:18` names `app` |

## 3. The design, harmonized

### 3.1 App facts in the IR (A, without the identifier)

- [P] **Composition.** `app.name` exists and is translated in the app catalog. New, optional: `app.icon: {asset}` (roles `flat`, `foreground`, `monochrome`) and `app.launch: {background, mark?}`, bound to L2 assets and DTCG tokens. The locales are derived from the catalogs and never written. Orientation is not a choice, because both stores now refuse locks.
- [P] **Ports.**
  - `capabilities: [{capability, purpose, required?}]`, from a closed, neutral list in `common.schema.json`: `motion`, `location`, `camera`, `microphone`, `photos`, `contacts`, `calendar`, `health`, `notifications`, `network`, `local-network`, `bluetooth`, `biometrics`, `speech`, `background.*`.
  - `data: [{kind, leaves, linked, tracking}]`.
  
  The app inherits the capabilities of the ports it wires, on each target that has a module. An optional port with no module on a target declares nothing there (0102).
- [P] **What is not IR, and why.**
  - The identifier (A had `app.identifier`) and the version: they change with no change of behaviour. They differ per environment and white-label, and in the IR every change would reopen G2–G4. They go in the release record (§3.3).
  - Required-reason codes, data protection and backup rules: L3 marks, now validated against the pack's mark schema (`ladder/mark`). That is the lowering the plan's line 278 waits for.
- [P] **G2 checks, by program.**
  - `app/lowering`: every capability and data kind has a pack entry, the twin of `ladder/lowering`.
  - `app/purpose`: a text is present and translated.
  - `app/icon`: the PNG header is read for size, opacity and alpha, when an icon is bound.
  - `ladder/mark`.
  - `l0/platform-name` on purpose texts: `l0Strings` skips only `app.targets`.
  
  The behavior packet says, in words, what the app will ask the user for and what data leaves the device.
- [P] `appFacts(ws, composition, target)` is one neutral object, the scope of every project template and of the packet section.

### 3.2 One settings model (B), with `project` beside it (A)

- [P] **Pack `settings`.** Every field a command or a template needs is declared with `scope`, `type` (`string`, `enum`, `path`, `secret`, `file`), `pattern`, `perEnvironment`, `group` (`build`, `release`, `publish`), `default` or `from` (`env:ANDROID_HOME`, …), `provide: tool`, and `flag`. Pack `environments` maps neutral `debug` and `release` to the pack's configurations. The engine reads scopes and types and knows no field.
- [P] **Where each scope lives.**
  - `identity`: the release record (§3.3).
  - `project`: `settings.<t>.<field>` in `.sherpa/config.yaml`. *Corrected while building (0141): the study said `targets.<t>`, but the config's `targets` is already the list of targets, so the key is `settings`.*
  - `machine`: `<settings>/machine.yaml`, or `<settings>/projects/<root-hash>.yaml` for one project.
  - `person`: `<settings>/settings.yaml`.
  - `secret`: a reference only (`keychain:`, `env:`, `file:`; `secret-service:` next; `wincred:` later).
  
  `<settings>` is `settingsDir()` (`signing.ts:66-67`) [V].
- [P] **Resolution order.** `SHERPA_<TARGET>_<FIELD>`, then the per-project file, then `machine.yaml`, then the committed source of the field's scope, then the pack's `default` or `from` or `provide`.
- [P] **Refusals.**
  - A `machine`, `person` or `secret` field found in the config or in the record is `settings/out-of-scope`. This turns `docs/parallel.md`'s hand-kept rule into a check.
  - An identity field in machine settings is refused, except through the environment with `SHERPA_IDENTITY_OVERRIDE=1`, which `target show` and the G5 packet then report.
- [P] **Secrets.**
  - They reach a child process only through its environment: a command names one as `{secret:<field>}` in an `env` map, and naming one in `run` or `cwd` is `pack/secret-in-argv`.
  - They are added to the run's redaction list (`src/core/model/redact.ts`).
  - They never cross JSON-RPC: `target.secret` takes a reference.
- [P] **Pack `deliver`**, with one form in M16, `app` (A's `project`, A §1.3). `library` becomes a second form in M17 (§3.9). The shared part sits at the `deliver` level, not inside `app`; the form adds its own units and commands. In the rest of this study, "`project`" means the `app` form. The shared part holds:
  - the capability and data tables, with `declares` (an explicit `{}` for nothing) and `apis` patterns;
  - the privacy categories, and `marks`, the mark schema;
  - the icon roles;
  - `ignore`, the tool state that drift, copies and G0's tree hash skip, which replaces the three hard-coded lists of §2;
  - `floors`, the form's dated rules (the stores', for an app).
  
  New adapter commands for the `app` form: `buildApp`, `release` (unsigned), `declared`, `package` (signed, G5 only), and `launch` (optional). New `read.declared`. They live under `deliver.app`.
- [P] **Pack `tools`**: `{name: {version, url, sha256, program}}`, with one generic `ensureTool`. A setting with `provide: tool` gets the pinned download. The hash is the one shipped with the installed pack, which G0's `packs` group covers, so 0082's guarantee holds.

### 3.3 One signed record per app: identity and release

[P] `.sherpa/release/<composition>/NNNN.yaml`, namespace `sherpa-release`. It has the shape and the checks of the approvers chain (`approvers.ts:73-125`): `version`, `previous: sha256:…`, `signedBy`, `signature`. A record version counts only while its signer is an owner in the current approvers file (0046). Each version holds the whole state:

```yaml
version: 4                       # of the record
previous: sha256:…
release: {version: 1.2.0, build: 17}        # one build number for every target, monotonic
targets:
  ios:     {team: ABCDE12345, signing: automatic, appId: {debug: com.acme.notes.debug, release: com.acme.notes}}
  android: {appId: {debug: com.acme.notes.debug, release: com.acme.notes}, uploadCert: "sha256:…"}
signedBy: owner-id
signature: "-----BEGIN SSH SIGNATURE-----…"
```

- **One pattern for A's release record and B's identity chain.** `target link` of an identity field and `release cut` each append a version. Both are validated against the packs' `settings`.
- **Per app, not per project** [C on B]. B's `.sherpa/identity/` had no composition, so it could not hold two apps in one workspace. `--app` defaults to the only composition.
- **Build numbers.** `release cut <app> --version x.y.z` sets `build` to the previous build plus 1, the same number on every target. `release/monotonic` checks that the version grows, and that the build grows and stays at most 2,100,000,000 (Android's limit).
- **No record.** This is the committed sample's state while signatures are deferred (`docs/followups.md`). The release units write an explicit local placeholder: identifier `local.sherpa.<app-slug>`, no team, version `0.0.0`, build `0`. G3 and G4 build with it; G5 is `release/unlinked`, `needs-human`. Nobody's team is guessed.

### 3.4 The generated project

- [P] **Units of kind `project`**, made from the composition, `writer: template | data` only, so a project is never a model unit. New data kinds:
  - `asset`: a binary copy, with no header;
  - `privacy`: the derived privacy manifest;
  - `release`: the identity and version unit, `Config/Release.xcconfig` on iOS and `release.properties` on Android.
- [P] **Identity in the bytes, outside the G3 hash.** The release units carry the record head's `identity` and `project` values and the version, so the project opens and archives in Xcode and Android Studio as it is, and drift guards it (B question 4). `codeHashOf` (`g3.ts:62-68`) skips units of data kind `release`. A team change or a release cut therefore rewrites one data unit per target, reopens **no** G3, and is approved at G5, whose packet hash includes the record version. Machine, person and secret values never enter bytes: they are passed at command time (`-destination`, `CODE_SIGN_IDENTITY=`, `-authenticationKeyPath`, `-Psherpa.keystore=`, env).
- [P] **Gate scoping of workspace units.** A workspace unit may say `gates: [port, composition]`, for the generated `SherpaEnvironment`, or `gates: [feature]`, for the iOS test host. Only the IRs of those kinds then hash it. Without this, §2's finding reopens every G3 of the sample. `when:` on workspace units widens beyond `usesWire`.
- [P] **iOS** (A §1.3):
  - the `.xcodeproj` is a pack template (question 7), with object IDs from `sha256(<unit>/<role>)`;
  - the entry `{App}App.swift`;
  - `Info.plist` and the `InfoPlist.strings` files;
  - `.entitlements` only when a capability needs one;
  - `PrivacyInfo.xcprivacy`, merged with every wired port's reasons, because a static library's manifest does not reach the app;
  - `Assets.xcassets` (`AppIcon`, `AccentColor`, `LaunchBackground`);
  - `Config/Base.xcconfig` and `Config/Release.xcconfig`, plus `ExportOptions.plist` as a `release` unit.
- [P] **Android**: an app build of its own with `includeBuild("..")` and one `includeBuild` per native module, which is how the measured hosts build. It has:
  - `build.gradle.kts` (`applicationId`, `versionCode` and `versionName` read from `release.properties`; R8 on in release; a `signingConfig` read from Gradle properties and env);
  - the manifest, derived from capabilities;
  - `MainActivity.kt` with `adjustResize` (0041's keyboard lesson);
  - the adaptive and monochrome icon, the splash theme and `locales_config.xml`.
  
  `declared` reads the **merged** manifest.
- [P] **People's code** (supersedes 0041).
  - People keep the `native/<target>/` modules, and each exports one factory, `make{Port}(environment)`, checked at the port's G3 (`port/provider`) and inside its folder hash. 0041's "the constructor of every module" is then known.
  - Hook bodies (M14) are compiled into the app (this answers M14 question 4).
  - `Default{Port}` is passed by the generated entry (0102).
  - Runtime permission requests go through the environment's requester, from inside the module.
  - There is no free app-level folder, and template units stay non-adoptable (0090). Library delivery comes in M17 (§3.9).
- [P] **iOS view tests** (question 8): a generated test host, with one hosted test bundle per feature. The `viewTests` units move from `Tests/{Module}Tests/` to `App/TestHost/{Module}ViewTests/`. They use the same `SHERPA-VIEW` lines and the same comparator as Android.

### 3.5 Gates

- [P] **G2**: §3.1. P6 gains two reasons, a capability or data use new in this version and a changed purpose text (question 10).
- [P] **G3 of a port, per target.** `capability/undeclared`: the module's sources, or the hook bodies, match a capability's `apis` that the port does not declare. `privacy/reason`: a required-reason API is used without its mark. `port/provider`: the factory.
- [P] **G3 of a composition, per target with a project.** `buildApp`, a debug build that needs no device. Project units are template or data only, so 0075's policy may attest the result.
- [P] **G4, layer 5 `project`.** It comes after `pipeline`, and only for project delivery. It needs Xcode or Gradle and nothing else: no record, no secret, no date.
  1. `release`: an unsigned build (`xcodebuild archive … CODE_SIGNING_ALLOWED=NO`; `:app:bundleRelease` with R8).
  2. `declared`: the engine compares the product with `appFacts`. A derived capability the product lacks is `project/undeclared`; anything nobody explains is `project/extra` (the pack lists what AGP adds as `implicit`). Privacy categories and icons are present; a placeholder icon is a warning.
  
  The pack observes and the engine compares, as with `SHERPA-OBSERVED` and `SHERPA-VIEW`. G4 stays what 0029 says: reproducible on any Mac and with no approval of its own.
- [P] **G5, release**, on a frozen composition, a target and an environment (default `release`). Its layers:
  1. `record`: the chain holds, an owner signed it, every required `identity` and `project` field is present and matches its pattern, app ids are distinct per environment, the release units on disk carry exactly the head's values, `release/monotonic` holds, and the icon is not a placeholder. Pure: it joins `replay`.
  2. `g4`: G4 is complete for the composition.
  3. `floors`: the dated rules of the pack's form (the stores, for an app). A floor whose date has passed fails; one due within 90 days warns.
  4. `local`: the pack's `release.checks` scripts print `SHERPA-CHECK` lines (identity in the keychain, profile matching the team, app id and entitlements, keystore certificate equal to `uploadCert`, expiry dates). These are bound to the machine's fingerprints, valid until the earliest expiry, and never part of a lock or a replay.
  5. `package`: a signed archive and export, or a signed bundle, into `{work}/dist`, with the artifact hash.
  6. `online`, only with `--online` (question 5).
  7. `approval`: `needs-human` until an owner approves the packet. The packet carries the record version and what changed since the last approval, the version and build, the fingerprints, the earliest expiry, the artifact hash, the prompts and data uses "as the store will see them", and the kind of key that signed the record.
  
  Uploading is out of scope.

### 3.6 CLI and RPC

```
  target show [<target>] [--app <composition>] [--env <env>] [--group <g>]   every setting: value or reference, scope, where it came from
  target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--key <file>]   identity fields write a new record version (an owner's key); others go to your settings
  target unlink <target> <field>[@<env>] ... [--app <composition>] [--key <file>]
  target secret <target> <field> (--ref <ref> | --prompt)                    where a secret is; --prompt stores it in your OS store and records the reference
  target check [<target>] [--app <composition>] [--env <env>] [--online]     what G5's record, store and local layers would say; changes nothing
  release cut <composition> --version <x.y.z> [--key <file>]                 a new record version with the next build number
  release show <composition>                                                 the record's head and history
  tools ensure [<target>] [--tool <name>]                                    fetch the tools a pack pins (replaces "tools gradle")
  gate run G5 <composition> --target <target> [--env <env>] [--online]
```

- **Naming, resolved** [P]. One family for every pack-declared setting, `target` (B): the simulator, the SDK, the team and the keystore are one kind of thing, read by one resolver. `release` is kept for what is not a setting of a target but a fact of the app, its version (A's `release cut`). The owner's sketch "link the provisioning, team ID" is then `sherpa target link ios --set team=ABCDE12345` (a pack `flag` makes `--team` sugar). A per-machine profile path is `--set profile@release=<path>`, which goes to machine settings.
- RPC: `target.show|link|unlink|secret|check`, `release.cut|show`, `tools.ensure` (it replaces `tools.gradle`, `rpc.ts:139`). G5 goes through `gate.run|packet|approve`. A fifth event type, `release`, is sent after `target.*` and `release.*` calls. The periodic check in `serve` belongs to M15.
- Exit codes are the house ones: 1 fail, 3 a person must act, 5 refused, 2 unknown field.

### 3.7 Scaling to another platform

A future pack (web, desktop, watch) delivers a project when it has `project`. Its contract:

- a table entry for every capability and data kind (an entry may be an explicit `{}`);
- `project` units, template and data only;
- `buildApp`, `release`, `declared` and `read.declared`, with `package` for G5 and `launch` optional;
- icon roles from the neutral set;
- a mark schema;
- `ignore`, `floors` with dates, `settings` with scopes, `tools`, and `release.checks`;
- optionally `embeds: <target>`, a watch app inside the phone's, where the engine only orders the builds.

The engine does not change: a web pack's `domain` is an `identity` field, its `deployToken` a `secret`.

A `library` form (M17) uses the same contract, under `deliver.library`, for mobile, web (an npm package) and desktop alike.

### 3.8 The Android floor

The 0.3.0 bump moves the pack to `compileSdk` and `targetSdk` 36, with an AGP that supports 36; whether 8.9.1 does is the first measurement. The pack's `floors` then say:

- `{after: "2026-08-31", targetSdk: 36}`;
- `{after: "2027-08-31", targetSdk: 37}`;
- R8 for more than 10 MB of DEX from February 2027;
- for iOS, the iOS 27 SDK from April 2027 and `PrivacyInfo.xcprivacy` always.

Targeting 36 changes runtime behaviour (orientation and resizability are ignored on large screens, and predictive back). So 0105's Android measure, 5 of 5 seeded defects found, is run again after the bump.

### 3.9 The open door: what M16 does now so that library delivery is additive

M16 does only what follows for the library. Each item says what it costs.

| # | What M16 does | Why it keeps the door open | Cost |
|---|---|---|---|
| 1 | The pack capability is `deliver`, with the shared part (capability and data tables, privacy, marks, `ignore`, `settings`, `tools`) at the `deliver` level and the app's units and commands under `deliver.app` | `library` becomes one more key beside `app`, and the shared tables are not duplicated | Nothing: it is naming and nesting |
| 2 | One engine seam, `deliveryOf(ws, composition, target)`, which returns `"app"` in M16. The project units, G3's `buildApp`, G4's layer 5 and G5's layers all ask it which form's commands to run | M17 adds a branch and moves no call site | A little: one function and its call sites, about half a day |
| 3 | **No `delivery` key in the config yet; `app` is implied.** This is more canonical than a key that admits one value. A one-value enum says nothing a reader can act on, and since the config schema is closed (`additionalProperties: false`), adding the key in M17 is an additive schema change, the house rule | Old configs stay valid in M17 | Nothing |
| 4 | **No `delivery` section in the brief, and the interviewer does not ask.** The brief schema is closed too, so M17's optional `delivery` section is additive. A brief without it (notes) means `app` | The notes brief, its G1 approval and the recording stay valid | Nothing |
| 5 | The release record is keyed by composition (`.sherpa/release/<composition>/`). Its `targets.<t>` is an open map validated against the pack's `identity` settings, not a fixed schema. `release.build` is required only when the form's pack settings declare it (an app does) | A library's `coordinates` and `registry` are new pack settings in M17. They need no change to the record's schema, and a library needs no build number | Nothing for the map; a little for `build` being declared by the pack rather than required by the engine |
| 6 | G4's layer 5 is named by the form: the layer runs `deliver.<form>.check` and is reported under the form's check name (`project` for an app). G5's layers are generic: `record`, `g4`, `floors` (the form's dated rules: the stores for an app), `local`, `package`, `online`, `approval` | M17 adds `consumer` as the library's layer 5, and registry rules as its floors, without renaming a layer the tests assert | Nothing: it is naming. `floors` replaces the word `store` |
| 7 | The generated app entry is a function, `make{App}(environment)`, with `SherpaEnvironment` and its public initializer, called from a thin platform `main`. It is not a body inside `main` | In M17 the library's public wiring entry is this same function, made public | A little: the shape of two templates |
| 8 | `appFacts` stays neutral and per target | M17's `INTEGRATION.md` and the consumer's `declared` are made from it | Nothing |

Not done in M16: the brief and interview change; the public surface and `api.json`; semver; registry forms; the consumer check; G5's library variant; the library fixture. They are M17's (`docs/m17/study-m17.md`).

## 4. Conflicts between A and B, resolved

| Point | A | B | Resolved | Why |
|---|---|---|---|---|
| CLI | `release cut` | `target show\|link\|unlink\|secret\|check` | Both: `target` for settings, `release cut\|show` for versions | One resolver for every setting (B). A version is a fact of the app, not of a target |
| Where identity lives | `app.identifier` in the IR | Signed chain, per project | Signed record **per app**, not IR | No behaviour change, so no G2–G4. Per app, because a workspace may have several |
| Where version and build live | Signed release record | (A's record) | The same record as identity | One signed-record pattern, one namespace, one chain check |
| Release check | G4 layer 5 | G5 | Both, split by what each needs: G4 layer 5 is reproducible (unsigned build, declared vs derived); G5 depends on machine, secret or date (record, floors, keychain, signing, approval) | G4 stays reproducible in CI with no secret. G4 has no approval of its own today [V] |
| Store floors and monotonic version | G4 | — | G5 | They depend on the date and the record |
| Identity in the bytes | Templates read the record; version files outside the hash | Yes for identity and project scopes, in the templates | Yes, but only in `release` data units outside the G3 hash | Opens in Xcode as it is, guarded by drift. A team change or a cut reopens no G3 |
| Tool pins | `tools:` in the pack | `tools:` plus `provide: tool` | Merged; `tools ensure` replaces `tools gradle` | Both amend 0082 the same way |
| Core platform words | Move to the packs | — | Kept in the core | A deny-list must work without the pack (§2) |
| `rolesFor` for G5 | — | Add a line | No code; one test | Already the default (`approvers.ts:144`) |
| Who signs the record | Owner, through the cut | Owner, with `guard: platform-expert` for some fields | Owner (question 3) | One rule is simpler. In a one-person project it is the same person |
| Online checks, periodic check | — | `--online`; serve every 24 h | `--online` in M16; the periodic check in M15 | M15 owns `serve` |
| An icon for the sample | A new `notes.app` version now | — | Optional until G5; a placeholder warns at G4 and fails at G5 | No frozen file of the sample changes |
| Library delivery (owner's extension, then narrowed) | An opt-out in the config (A Q4) | — | Deferred to M17 as a first-class form; M16 only keeps the door open (§3.9) | The MVP is the app (owner) |

## 5. Conflicts with recorded decisions

| Decision or text | What it says | What M16 changes |
|---|---|---|
| 0041 | Hosts are people's; the Xcode project and the activity are rejected ("a signing team is nobody's to guess", "the constructor of every module") | Superseded: the team is linked and signed; the factories answer the constructors; the template answers the format; library delivery comes in M17 |
| 0023, 0028 (`Root.swift.tpl:8-9`) | No app shell; "whoever hosts the app creates the modules" | One shell per pack; the generated entry makes them. The template comment is left alone, so the root's key does not move |
| 0029 | G4 is the last gate | G4 gains layer 5. G5 follows, for distribution only |
| 0046 | Two signed chains | A third, the release record, under the same trust root |
| 0082 | The engine holds Gradle's hash; "a value in the config still wins" | The installed pack holds it; a machine value wins; a machine value in the config is refused |
| 0083, M10 study §1.5 and §5 step 7, the steps decision D-004 | Permissions in the hosts; a device line "does not crash at the first sensor call" | Derived from `capabilities`; checked as `capability/undeclared` (G3) and `project/undeclared` (G4) |
| 0102 Limits | The host passes the default | The generated entry does |
| 0105 "Next for iOS" | XCUITest on the host app | Hosted unit tests in a generated test host (question 8) |
| M14 study Q3, Q4 | XCUITest needs the host; hook bodies installed by the host | Generated test host; bodies compiled into the app |
| 0033 | Four event types; parity | Five; secret values never on the wire |
| 0057, 0075 P6 | Exception reasons | Two more (question 10) |
| 0090 | Template units cannot be adopted | Unchanged, now also said of project files |
| Plan §5.2 line 278 | Platform facts in the hosts until marks have lowering | Marks get a schema and lowering; most facts become L0 capabilities |
| `docs/parallel.md` | Machine values never in the config, kept by hand | A check, `settings/out-of-scope` |
| 0140 question 1 | Library delivery is an opt-out in the config | Amended: the app only in M16; the library is M17, with the open door of §3.9 |

## 6. Test-suite impact (verified)

| File:line | What changes | Why |
|---|---|---|
| `test/support/code-side.ts:79-99` | New branches for `buildApp`, `release`, `declared`, `package`, `launch`. A `declared` fake built from `appFacts`, with an override hook like `observed` and `view`. `SHERPA-CHECK` stand-ins | `archive` and `bundleRelease` fall into `"test"`, and `:99` throws |
| `test/support/stand-in.ts:54-57` (working tree) | Write `<SHERPA_HOME>/machine.yaml` (`ios.destination`, `android.gradle`) once per run, not a regular expression on the copy's config | `adapters` is deprecated. Simpler. The answers do not change |
| `test/support/steps.ts:18` | Drop `app\|` from the copy filter | `examples/steps/app/` is deleted |
| `test/g3.test.ts:51,261`, `test/generate.test.ts:292` | Hold, if the fake names the app's build `buildApp`, not `build` | They count runs named `build` |
| `test/generate.test.ts:383-387` | Removes a machine value. Expects "sherpa target link ios --set destination=… or SHERPA_IOS_DESTINATION". New case: `adapters.ios.destination` in the config is `settings/out-of-scope` | The resolver replaces `adapters` (`adapter.ts:72`) |
| `test/gradle.test.ts:6,26,45,57-92` | Becomes `tools.test.ts`: the pin is read from `packs/android/pack.yaml` `tools.gradle`; the message no longer names `adapters.android.gradle` (`gradle.ts:45`); "a machine value wins" in place of the config edit | Generic `ensureTool` (0082 amended) |
| `test/g4.test.ts:68` | Gains `["project","pass"]` once the sample delivers a project. `:75` keeps four entries, but the hashes of `notes.app@*` and `notes.note-store@*` move. Every G4 test needs the fake `release` and `declared`. `:126` holds (drift returns early). `:328` holds | Layer 5, project units in the composition's hash, the factory in the module |
| `test/g4.test.ts:243-300`, `test/lock.test.ts:44,129` | Hold. New: binary `asset` units, pack `ignore`, an edited project file is `edited`, a `release` unit outside the G3 hash | Lock and drift cover project units |
| `test/hooks-g3.test.ts:44` | The iOS paths move to `App/TestHost/NotesFeatureViewTests/` (question 8). `:39` (Android) holds | Test host |
| `test/server.test.ts:25-50` | The new lines map by the default rule (`target.*`, `release.*`, `tools.ensure`); `tools.gradle` goes | Parity (0033) |
| `test/server.test.ts:61` | `[..., "release"]` | Fifth event type (`rpc.ts:232`) |
| `test/server.test.ts:86` | Holds (G9). New: G5 returns `needs-human` with `release/unlinked` on the sample | `freeze.ts:35-36` gains G5 and its message |
| `test/signing.test.ts:54-59` | Add `rolesFor("G5", "notes.app@ios")` equal to `["owner"]`, passing with no code change | §2 correction |
| `test/docs.test.ts:8-11,25-31` | `docs/ir-reference.md` regenerated (app icon and launch, port capabilities and data); the README names `target`, `release`, `tools ensure` and G5 | Schema and CLI |
| `test/cli.test.ts:129` | Add: an identity `target link` with a non-owner key exits 5; `target check` with nothing linked exits 3 | Exit codes |
| `test/profile.test.ts:13,39` | Cases for `settings`, `project` and `tools`: an unknown scope, a reserved `flag` and `pack/secret-in-argv` are refused | Pack schema |
| `test/model.test.ts:89` | Neighbours: `settings/out-of-scope`, `config/adapters-deprecated` | Config diagnostics |
| `test/checks.test.ts`, `test/kinds.test.ts` | Rules `app/lowering`, `app/purpose`, `app/icon`, `ladder/mark`; `app.targets` still not flagged while a platform word in a purpose text is | `checks.ts:833` narrowed |
| `test/packets.test.ts:84`, `test/pilot.test.ts:122` | Packets gain "what the app asks for", which must still pass `packet/language` | §3.1 |
| `test/fixtures/steps/` | The port gains `motion` (today's usage text) and `background.after-restart` | The pilot's facts leave the host |
| New `settings.test.ts`, `release.test.ts`, `g5.test.ts`, `project.test.ts` | Resolution order; a secret never in argv, `--json` or logs; `file:` refused if others can read it; the keychain through a stand-in `security`; the record chain (edited, out of order, non-owner, signer removed); G5 layers; `capability/undeclared`, `project/undeclared`, `project/extra`, `release/monotonic`, `port/provider`, `xcuserdata/` ignored | Tests first (§9) |
| `test/fixtures/packs/*/pack.yaml` | Unchanged | A pack without `settings` or `project` works as today |
| `views`, `walks`, `mutants`, `cold-proof`, `replay` tests | Unchanged | No CEL in project units. `replay` gains the record layer only as one more line |
| `scripts/demo.sh:23,30` (working tree) | `:30`, the `node -e` patch, is deleted: the resolver reads `SHERPA_IOS_DESTINATION`. `:23` may become `sherpa target check ios --group build` | Machine values arrive by scope |
| New, for the open door (§3.9) | `deliveryOf` returns `app` for each target of the sample, and G4's layer 5 and G5's layers are reached through it; the layer names `project` and `floors` are asserted as M17 keeps them for apps | Items 2 and 6 |
| `prompts/interviewer.md`, `brief-writer.md`, `evals/cases/notes-interview-vague.yaml`, `test/eval.test.ts`, `examples/notes/fixtures/recording.yaml` | Unchanged in M16 | The delivery choice is M17's |

## 7. Plan and decision assertions that become simpler, more canonical or obsolete

| Assertion | Today | After |
|---|---|---|
| 0041 host apps, and its "launched once by hand", "outside every gate" | People's code, ungated | **Obsolete**: the app is G3 (composition) and G4 layer 5 code; the launch is G4's optional `launch` |
| `adapters` block (`schemas/config.schema.json:335-344`, `docs/packs.md:114`, README `:55`, `:157`) | Free strings per target | **Replaced** by pack `settings` and scopes; deprecated for one engine version, then refused |
| "Machine values never in the config" (`docs/parallel.md`, comments at `examples/*/.sherpa/config.yaml`) | A rule kept by hand; `adapters.android.sdk` still committed in notes | **A check**, `settings/out-of-scope`; `sdk` comes from `from: [env:ANDROID_HOME]` |
| Scripts patching the config (`scripts/demo.sh:30`, `stand-in.ts:57`, `gradle.test.ts:67-68`) | Regular expressions on YAML | **Gone**: environment or `machine.yaml`. `scripts/e0.sh:36` (budgets) stays, since budgets are project values |
| M10 device checklist "does not crash at the first sensor call" | Checked on a device only | **Programmatic**: `capability/undeclared` (G3) and `project/undeclared` (G4). Denied and restricted stay device lines |
| Platform names in the engine core | `api.ts:814`, `adapter.ts:64-66`, `gradle.ts`; tool folders in `api.ts:428,878`, `eval/run.ts:36`, `drift.ts:28` | **Canonical**: `tools` and `ignore` in the packs. The deny-lists `checks.ts:22-26,860` stay on purpose |
| View tests per target (0105, `viewTests: [android]`) | One config value depends on the target | **Can become `true`** once the hosted iOS measure passes (question 8) |
| `pack.schema.json:202` "Only the adapter reads secrets" | No mechanism | **True**: `env` with `{secret:…}`; `pack/secret-in-argv` |
| Plan §5.2 line 278 (and its stale `772-776`) | Facts wait for marks' lowering | **Answered**: capabilities in L0, marks validated and lowered |
| 0102 "the host passes the default"; M14 Q4 "installed by the host" | Hand wiring | **Generated** by the entry |
| 0082 "a value in the config still wins" | Config | **Machine scope** wins; the hash lives in the pack |
| `rolesFor` (`approvers.ts:144`) | Owner for every other gate | **Already right** for G5 |
| Android pack below Play's floor (§2, §3.8) | `compileSdk 35`, hosts at `targetSdk 35`; the floor has been 36 since 2026-08-31 | **Dated floors** in the pack, checked at G5 |
| M10 study §1.5 "a program check is left as a follow-up" | Follow-up | **Done** by M16 |

## 8. Questions for the owner

1. **Supersede 0041: the engine writes the app.** *Answered (0140), then narrowed by the owner:* M16 delivers the app on every target whose pack has `deliver.app`. People keep their modules (each with a factory) and hook bodies, and have no app-level folder. Library delivery is M17, and M16 keeps the door open (§3.9).
2. **Where identity and version live.** [Recommended] One owner-signed release record per app, outside the IR, carried into the project by `release` units outside the G3 hash. *Alternative:* the identifier and the version in the composition IR. That needs no new chain, but every team change or release is a new IR version through G2–G4.
3. **Who signs a record version.** [Recommended] An owner, for every change. *Alternative:* a platform expert of the target for fields that do not re-point ownership (signing style, store app id) and for version cuts; team, app ids and upload certificate stay with the owner.
4. **The release check.** [Recommended] G4 gains a reproducible layer `project`, and a new G5 holds what depends on machine, secret or date, with an owner's approval. *Alternative:* everything in G4's layer 5, skipped when no record exists. G4 would then depend on the machine and the date, and CI would need secrets to call it complete.
5. **Online checks** (App Store Connect, Play). [Recommended] Advisory, run only with `--online`; `release: {online: required}` in the config makes them blocking at G5. *Alternative:* always required for G5.
6. **Keychain access on a person's machine.** [Recommended] Items with an empty trusted-app list, so every read asks the person; `env:` references in CI. *Alternative:* the default access list. No prompt on every build, but any local program, an agent included, can read the keystore password.
7. **How the Xcode project is made.** [Recommended] A pack template: the JSON format if the pinned Xcode builds and archives it, else property-list with synchronized folders, decided by the first measurement. *Alternative:* XcodeGen 2.46, pinned through `tools`, with a new "tool output" writer.
8. **iOS view tests** (amends your choice in 0105). [Recommended] Hosted unit tests in a generated test host, measured on 0105's five seeded defects before iOS is turned on. *Alternative:* XCUITest on the generated app, with a step driver inside it: slower, but it reads the tree exactly as assistive technology does.
9. **The pilot's real run waits for M16.** [Recommended] Yes. The pilot's port is then written with `capabilities`, the hosts never ship, and G0 is accepted once for M10 and M16 together. The cost is about 3–4 weeks of delay. *Alternative:* run the pilot now with its hosts and migrate later: a second G0 run ($1.5–3), a new port version with G2 and risk review again ($1–2.5), and G3 again on both targets.
10. **New capabilities and P6.** [Recommended] A capability or data use new in a version, or a changed purpose text, is a P6 exception that a person signs. *Alternative:* information in the packet only, so the policy may attest it.

Questions 1–10 are answered with their recommended options (0140). Question 11, on libraries, moved to M17 with its answer.


Decided here without a question: the CLI naming (§3.6); the composition, not a new `app` kind, for the app facts; the factories; tools in the packs; the deny-lists kept in the core; no `delivery` key until M17 (§3.9 item 3); decisions 0140–0149.

## 9. Order of work

1. **Measurements first**, on copies, when Xcode is free. No model is called; this decides questions 7 and 8 and §3.8.
   - A hand-written template project for notes, built and archived unsigned with the pinned Xcode, in JSON and property-list formats.
   - A hosted view test on one screen.
   - `bundleRelease` with R8, the merged manifest read back, and `targetSdk 36` with the pinned AGP.
2. **Tests first, the negatives**, one rule each:
   - `settings/out-of-scope`, `pack/secret-in-argv`;
   - a record that is edited, out of order, or signed by a non-owner; `target.secret` with a value;
   - `capability/undeclared`, `app/lowering`, `app/purpose`, `l0/platform-name` in a purpose, `app/icon`, `ladder/mark`, `port/provider`;
   - `project/undeclared`, `project/extra`, `release/monotonic`, a passed store floor;
   - a keystore that is not `uploadCert`; a G5 approval that stops counting when a fingerprint or the record head changes;
   - `xcuserdata/` ignored, and an edited project file reported `edited`.
3. **Schemas, in one batch**: IR (additive at 0.2), config (`settings.<t>`, corrected from `targets.<t>` by 0141; `release.online`, `adapters` deprecated; no `delivery` key, §3.9), pack (`settings`, `environments`, `deliver` with `deliver.app`, `tools`, `release.checks`, command `env`), `release.schema.json` (`targets.<t>` an open map validated against the packs' settings; `build` as the form declares). The brief schema, the interviewer and brief-writer prompts and `notes-interview-vague` do not change.
4. **Engine**:
   - the resolver and the secret backends (`keychain`, `env`, `file`);
   - `Adapter` reading the resolver;
   - `gradle.ts` → `tools.ts`;
   - the release record and its chain;
   - `appFacts`;
   - `deliveryOf`, returning `app` (§3.9 item 2);
   - project units, binary data units, `gates:` on workspace units, pack `ignore`;
   - `codeHashOf` skipping `release` units;
   - the commands in `api.ts` (added, not reordered).
   
   The integrator adds the CLI lines, RPC methods and README rows (`docs/parallel.md`).
5. **Packs 0.3.0**, both at once:
   - iOS: the project template, entry (`make{App}(environment)` called from a thin `main`, §3.9 item 7), plist, privacy manifest, assets, xcconfigs, test host;
   - Android: the app build, manifest, R8, icons, entry and requester, `targetSdk 36`;
   - both: `settings`, `tools`, `release/*.sh`, `floors`;
6. **Gates**: the G2 rules, the G3 port and composition rules, G4 layer 5 `project` reached through `deliveryOf`, and G5 with generic layer names (§3.9 item 6).
7. **Migration, once**:
   - notes: factories in `native/`, `app/` deleted, the sample regenerated with no model call, `adapters` removed from its config, `demo.sh:30` deleted;
   - steps: the fixture port with capabilities, the writer's prompt, `app/` deleted, D-004 superseded in the decisions log, the device checklist without its crash line;
   - decisions 0140–0149; 0083, 0102 and 0105 amended; README, `docs/packs.md`, `docs/ir-reference.md`.
8. **Handed to the integrator's M10 run** (question 9): one G0 re-acceptance, then the pilot from the brief to G4 with the project on both targets, then G5 to `needs-human` on a copy with a debug record signed by `approvers simulate`.

## 10. Cost and measurements

- **The owner removed the spending cap on model runs** (0140). Every run still reports what it cost, and the figures below are estimates to report against, not limits.
- **Building calls no model.** Everything is schemas, programs and templates, tested with the stand-in, the fake tools and a stand-in `security`. Estimate: 20–23 days of agent work: the app's 19–22, plus half a day to a day for the open door of §3.9 (items 2, 5 and 7; the rest is naming). The library's 8–9 days are M17's.

  | Part | Days |
  |---|---|
  | Schemas, checks, `appFacts`, packet | 2.5 |
  | Settings resolver and secrets | 2.5 |
  | Release record | 1.5 |
  | Engine units and tools | 3 |
  | iOS pack | 3.5 |
  | Android pack | 2.5 |
  | Gates G2–G5 | 3 |
  | Migration and docs | 1.5 |
  | Open door (§3.9) | 0.5–1 |


- **Machine measurements, $0 in models.**
  - §9 step 1: about half a day of Xcode and Gradle.
  - The iOS view-test measure: 5 seeded defects, at least 4 found.
  - 0105's Android measure again, after `targetSdk 36`.
  - G4 layer 5 on both targets of the sample.
- **Model measurements: $2–5.**
  - G3 of `notes.app` and `notes.note-store` on both targets, on a copy: verifiers and the port's risk review (Fable, $0.3–0.5 a read). This is the G3 that `docs/followups.md` item 3 already asks to redo.
  - The G0 re-acceptance rides M10's budget ($1.5–3); `notes-interview-vague` runs in it unchanged. The pilot's measure, whether the writer declares `motion` unprompted, is inside M10's $7–17.
- **Human hours: 3.** The answers here, and reading the measurements. With real keys: linking a record and one G5 approval, which wait for the signatures follow-up.
- **To report**, in three numbers (dollars, machine minutes, human decisions and minutes):
  - the cost of `generate` and of G4 layer 5 against today's G4;
  - the wall time of an unsigned archive and of `bundleRelease`;
  - the number of G3 approvals reopened in the sample (expected: 4 of 8).

## 11. Stop rule

Stop and bring the choice to the owner when:

- the pinned Xcode neither builds nor archives a template project in either format. Then XcodeGen (question 7's alternative) is measured;
- the hosted iOS view test finds fewer than 4 of 5 seeded defects. iOS view tests stay off, and 0105 stands for iOS;
- regenerating the sample reopens a G3 approval other than those of `notes.app` and `notes.note-store`, or calls a model;
- a secret value appears in argv, a log, a finding, `--json` or an RPC message in any test;
- G4 layer 5 needs anything but the pinned tools, so that it is no longer reproducible on a clean Mac without keys;
- the work passes 25 days. There is no dollar stop (0140); cost is reported.
