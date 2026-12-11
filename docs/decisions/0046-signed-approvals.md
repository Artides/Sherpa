# 0046 Approvals are signed with SSH keys listed in a signed approvers file

2026-12-12 · M6a · D1 of the bilateral brief (`docs/review/6-spec-brief.md`); answers of 2026-12-11 in `docs/m6/study.md` §3; supersedes the free `--by` of 0010 and 0039

**Context.** An approval named whoever typed `--by`: anything that could run the CLI, an agent included, could approve any gate as anyone. The same held for the G0 baseline (`eval --accept --by`). Approving also ran the gate and recorded what it showed in one step, so a person could approve a packet they had never seen.

**Decision.**

- **Keys, not names.** A person signs with their SSH key (`ssh-keygen -Y sign`, namespace `sherpa-approval`); the engine checks with `ssh-keygen -Y verify`. The engine never holds a private key: it is given the key file (`--key`, else `key` in the person's settings, else `~/.ssh/id_ed25519`), or the public key of a key an agent holds. What is signed is the canonical JSON of gate, artifact, artifact hash, packet hash, who and when.
- **Two steps.** `sherpa gate packet` runs the gate and shows the packet and its hash. `sherpa gate approve --packet <hash>` runs the gate again and refuses when the packet now has another hash. `--by` is gone; passing it is an error that says so.
- **The approvers file** is a chain of versions under `.sherpa/approvers/` (`0001.yaml`, `0002.yaml`, …): people with an id, a name, an SSH public key and roles (`owner`, `platform-expert:<target>`, `port-owner:<port>`). Each version names the hash of the one before and is signed (namespace `sherpa-approvers`) by an owner of the one before; the first by an owner it lists. It is checked without git. A version edited, removed or signed by someone else breaks the chain, and then nobody may approve.
- **The root of trust is outside the repository.** The engine trusts a chain only when the hash of its first version is in the person's settings (`~/.config/sherpa/settings.yaml`, or `SHERPA_HOME`; `SHERPA_TRUSTED_ROOTS` adds roots for CI). `sherpa approvers trust` writes it there after the person has checked who the file lists. A repository cannot hand a person a new chain of strangers.
- **Roles.** G1 and the G0 baseline: an owner. G2: an owner, or for a port its port owner. G3: an owner, the platform expert of the target, or for a port its port owner. A record counts only while its signer is in the current trusted file with such a role: someone removed from the file stops counting.
- **The G0 baseline** is signed by an owner (namespace `sherpa-baseline`). A baseline that does not count stops every run that calls a real model, as a model G0 did not measure does.
- **What was made before M6a** is ratified once by an owner (`sherpa approvals ratify`, namespace `sherpa-ratification`): every approval record with no signature, and the unsigned baseline, by the hash of their text. A record edited afterwards no longer counts. A ratification is given once.
- **Policies** never approve through these commands; a key named `policy@…` is refused. No policy writes approvals yet.

**What is not done here.** The person's answers (finding uphold and dismiss, question close, decision add) still take a free `--by`; they are signed in M6b, as agreed. The sample has no approvers file: the people and keys of the project are not yet given (question 1 of the study). Its G0 baseline counts once an owner signs the file and ratifies; its G3 approvals are given again, signed, at the end of M6b. The demo scripts make a throwaway key and a settings folder for the run, and never touch the person's own.

**The limit.** A key with no passphrase and no hardware confirmation can be used by any program running as the person on the same machine, an agent included. A signature proves the key, not the hand. A key that needs a touch (`ed25519-sk`) or a passphrase held only by the person closes that; the engine cannot require it, and says so.

**Rejected.** Signed git commits of the approvers file: they tie trust to the hosting and to git configuration, and a clone without the history could not check it. Signing only the approvals and not the approvers file: whoever can edit the file can add a key and approve.
