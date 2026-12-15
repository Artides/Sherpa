# 0179 Acts are recorded; SSH signing is an option of the project

2026-12-15 · branch `sherpa/followup` · S1-17 of `docs/followup/plan.md` (P-D, OD-10, OD-4; finding S-8, key part). Amends 0046 and 0052.

**Decision.** A project says in `.sherpa/config.yaml` whether it signs the acts of people: `signing: none | ssh`, `none` when it says nothing.

- **`none`.** An approval, an answer, a decision, a Behavior or Result signature, an exception decision, a hand-code act and the G0 baseline are records: who gave them, from git (`git var GIT_AUTHOR_IDENT`: `by` is the name, `author` is `name <email>`), when, and the hash of the packet shown. No key and no approvers file are needed; a key given is not used. Every such record counts; an approval still counts only for the packet it names. With no git identity the act is refused (`act/no-author`): nobody is guessed.
- **`ssh`.** As before 0179: each act is signed with the person's key against the trusted approvers file, which this mode needs. The key is the one passed (`--key`, `key`) or the one in the person's settings, never `~/.ssh/id_ed25519` taken by default; with neither the act is refused with exit 5 (`signing/no-key`) and the message names the setting. A signed record says where its key came from (`keySource: given | settings`).
- The approvers chain, its ratification and the release record stay signed chains: they need a key in both modes.
- `approvers simulate` sets `signing: ssh` in the copy it is run on.
- A connection that is not loopback still cannot give an act (`-32004`): in `none` mode the act would record the git author of the server's machine.
- `capabilities.signing` in `rpc.hello` is now the project's mode (`none` or `ssh`); the old meaning, whether this connection may act, is `capabilities.acts` (`local` or `none`).

**Why.** Signatures stopped every act of a project without an approvers file, the sample's included, and the default key could sign for a person who never named it (OD-10). Who did what is in git.

**Tested.** `test/acts.test.ts`: with `signing: none` a spec flow runs to `done` with no key and no approvers file and every act records the git author; a key given is not used; with `signing: ssh` and no key an act is refused with exit 5 naming the setting, over the server too; a signed act records where its key came from. The test copies that sign keep `signing: ssh` (`signedProject`), so the rest of the suite still tests the signed mode.

**IDE impact.** `key` becomes optional and meaningful only with `ssh`; `capabilities.signing` changes meaning and `capabilities.acts` is new; the IDE drops "no approvers file, so signing is disabled" and the simulated-signer advice. Queued as RQ-23.
