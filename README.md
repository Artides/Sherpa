# sherpa

A headless engine for spec-driven development of native mobile apps. It turns a developer interview into a versioned intermediate representation (IR), and the IR into SwiftUI and Jetpack Compose code, through gates that programs enforce.

This is a restart from zero. Milestone M0 is in the repository: the IR schemas, one hand-written IR of each kind for a sample notes feature, and a prototype that validates them. Nothing else exists yet: no interview, no gates, no generation.

- `docs/m0/report.md`: what M0 contains, how it was verified, what is open.
- `docs/prior-state.md`: the earlier implementation, kept outside this repository.
- `docs/decisions/`: one entry per choice that is not obvious.

## Try it

Node.js 20 or later.

```sh
npm install
npm test                                              # schemas, sample IRs, negative cases
npm run typecheck
npm run sherpa -- ir check examples/notes/.sherpa/ir  # 4 file(s), 0 finding(s)
npm run sherpa -- ir check examples/notes/.sherpa/ir --json
```

## Layout

| Path | Holds |
| --- | --- |
| `schemas/ir/` | JSON Schemas of the four IR kinds and their shared definitions |
| `schemas/pack.schema.json`, `schemas/profile.schema.json` | Manifests of a platform pack and of a profile |
| `profiles/motion/` | The `motion` profile (L1) |
| `src/core/` | The library: so far diagnostics and IR validation |
| `src/cli/` | The `sherpa` command: so far `ir check` |
| `examples/notes/` | The sample app's repository: `.sherpa/ir`, `.sherpa/decisions`, `.sherpa/tokens` |
| `test/` | Tests |

## License

MIT.
