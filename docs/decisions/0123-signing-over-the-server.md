# 0123 Signing over the server: the key stays where it is

2026-12-13 · M15 · study §1.7, question 2. Keeps 0046 and 0052.

**Decision.**

- The server signs as the CLI does: `ssh-keygen -Y sign`, on the server's machine. `key` is a **path**: a private key file, or the public key file of a key `ssh-agent` holds. With no `key`, the person's settings name the key. The recommended flow for an IDE is an agent-held key added with `ssh-add -c`, given as its `.pub`: the agent asks the person to confirm each signature, and no file the server opens holds a secret.
- A `key` that holds key material (a line break, `BEGIN`, `PRIVATE KEY`, a public key line) is refused with `-32602` before anything runs.
- A method that signs (`signs` in the table) is refused with `-32004` on a connection that is not on this machine: on WebSocket, a remote address that is not loopback. `rpc.hello` says `signing: local` or `none`.
- Every answer and event passes a last guard: a message that holds a private key's armour is not sent. An answer is replaced by an error that says why; an event is dropped.
- A detached flow, in which the server gives the bytes, the client signs and the server verifies, is left for a minor version. The bytes are made inside each use case, with times of their own, so two passes would not sign the same bytes.

**What was checked.** A key given as its bytes, or as a public key line, is refused. A G2 approval signed with the test owner's key path goes through, and nothing the client received holds `PRIVATE KEY` or a line of the key. An approval with a stranger's key, or with a packet hash the person was not shown, is refused, and no approval is recorded. A connection that is not local cannot approve but can read. A file holding a private key, read with `file.read`, is not sent.

**Limits.** As 0046 says: a key with no passphrase and no confirmation is usable by any program running as the person, the server included.
