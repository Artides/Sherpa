# 0141 Pack settings by scope, one resolver, secrets only by reference, tools pinned in the packs

2026-12-13 · M16 · study `docs/m16/study-m16.md` §3.2, §3.6; owner's answers 0140 (q6). Amends 0082. Replaces the config's `adapters` block.

**Context.** A command of a pack needs values of five kinds: the app's identity (a team), the project's choices (the devices), this machine's paths (a simulator, an SDK), a person's accounts, and secrets. Before M16 all of them were free strings under `adapters.<target>` in the committed config, and "machine values never in the config" was a rule kept by hand.

**Decision.**

- A pack declares `settings.<field>` with a `scope` (`identity`, `project`, `machine`, `person`, `secret`), a `type`, a `group` (`build`, `release`, `publish`), and optionally `pattern`, `values`, `perEnvironment`, `unique`, `default`, `from` (where to look, e.g. `env:ANDROID_HOME`) and `provide: tool`. `environments` names the pack's configuration of each environment (`debug`, `release`).
- `src/core/settings.ts` resolves a field, first found wins: `SHERPA_<TARGET>_<FIELD>[_<ENV>]` (for an identity field only with `SHERPA_IDENTITY_OVERRIDE=1`, and then reported); this project's file in the person's settings (`projects/<root hash>.yaml`); this machine's `machine.yaml` (not for identity or project); then by scope the release record (identity, 0142), the config's `settings.<target>` (project), the person's `settings.yaml` (person); then the pack's `from`, its pinned tool, its default.
- **Correction to the study** (§3.2, §9 step 3 said `targets.<t>` in the config): the config key is `settings.<target>.<field>`, because `targets` is already the list of targets. The study is corrected.
- `settings/out-of-scope`: a machine, person, secret or identity value in the config, or an identity value in a machine's file, is an error; `adapters` still resolves for one engine version with `config/adapters-deprecated`, and a machine value there is out of scope too. `settings/unknown` for a field no pack declares.
- A secret is never a value. `target link` refuses one; `target secret` takes a reference (`keychain:<service>/<account>`, `env:<NAME>`, `file:<path>`, refused when others than its owner can read the file) or, at the command line, `--prompt`, which has `security add-generic-password -T ""` store it with an empty trusted-app list so every read asks the person (0140 q6). A secret reaches a command only through the command's `env` (`{secret:<field>}`); `pack/secret-in-argv` refuses a pack that puts one in `run`. Revealed values are registered with the redactor, so they never appear in output, logs or `--json`.
- **Tools** (amends 0082): `tools.<name>: {version, url, sha256, program}` in the pack; `ensureTool` downloads once into the user's cache, checks the hash, unpacks, and keeps the layout 0082 used (`gradle/gradle-8.11.1/bin/gradle`), so a machine that has it downloads nothing. A machine value wins over the pin; a config value is out of scope. `tools ensure` replaces `tools gradle`.
- A missing value says how to set it: "set it with sherpa target link <t> --set <field>=<value> or SHERPA_<T>_<FIELD>".

**What was checked.** `test/settings.test.ts`: the resolution order; the identity override; both out-of-scope cases; `pack/secret-in-argv`; a secret in a command's environment and never in its arguments, output or `target show`; `file:` refused when group-readable; the keychain through a stand-in `security`. `test/generate.test.ts`: the missing destination's message, and `adapters`/`settings` machine values refused. `test/tools.test.ts`: the pin read from the pack, the cache, a machine value winning.

**Limits.** `secret-service:` (Linux) references are recognized and refused as not read yet. `flag` (pack sugar such as `--team`) is declared and shown but parsed by the command line, which is the integrator's.

**Engine decisions not in 0140.** Taken by the integrator on the owner's standing instruction, to be reviewed. The config key is `settings.<target>` (above), not the study's `targets.<t>`; the config's `adapters.<target>` still resolves for one engine version, deprecated, and a machine value there is refused.
