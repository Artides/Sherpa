<div align="center">

<img src="docs/ide/design/logo/sherpa_logo.png" alt="sherpa" width="260">

### Describe the app. Answer the hard questions. Give one green light.<br>Get native iOS and Android.

**Spec-driven development for native mobile apps, where models write and programs judge.**

![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?logo=rust)
![Targets](https://img.shields.io/badge/targets-SwiftUI_%7C_Jetpack_Compose-f39c0b)
![Status](https://img.shields.io/badge/status-greenfield_rewrite-blue)
![License](https://img.shields.io/badge/license-MIT-green)

[How it works](#-how-it-works) · [Why it's different](#-why-its-different) · [The IDE](#%EF%B8%8F-the-ide) · [Architecture](#-architecture) · [Status](#-project-status)

</div>

---

> [!IMPORTANT]
> Sherpa is being **rewritten from scratch in Rust**. Milestones M0–M6 are done, including the interview, the brief and the IR writer, and the gates (M7) are being built. All of it runs on scripted answers, never a real model, so it can't yet take you from an interview to an app. See [project status](#-project-status).

## 🏔 What is sherpa?

A sherpa doesn't climb the mountain for you. It knows the route, carries the load, and stops you before the crevasse.

Sherpa interviews you about your app, turns your answers into a **versioned specification** (the IR: plain YAML you review in git), and turns that specification into **real native code**: SwiftUI on iOS, Jetpack Compose on Android. Between each stage stands a gate, and every gate is a program.

The engine is **headless**: a CLI and a JSON-RPC server over one library. The **Sherpa IDE** is a client of it.

## 🧭 How it works

```mermaid
flowchart LR
    A([💬 Interview]) --> B[📝 Brief]
    B -- G1 --> C[🧩 IR]
    C -- G2 --> D{{🟢 Green light}}
    D --> E[⚙️ Generate]
    E -- G3 --> F[📱 iOS + Android]
    F -- G4 --> G[✅ Done]
    G -- G5 --> H([🚀 Release])
```

1. **Talk.** A two-phase interview, functional then architecture, with no cap on questions. Don't want to choose the architecture yourself? Ask for proposals, each with its consequence and downside.
2. **Specify.** Domain, ports, features and composition, written by the engine. When the writer is unsure, it asks.
3. **Approve once.** One green light per attempt, bound to the hash of exactly what you were shown.
4. **Generate.** After the green light only programs run. A failure comes back to you as a question.
5. **Change your mind, either way.** Start from a new intent, or edit the generated code and let sherpa carry the change back into the spec and across to the other platform.

| Gate | Guards | Asks |
|:--:|---|---|
| **G0** | The engine itself | Have these prompts and models been measured and accepted? |
| **G1** | The brief | Is it consistent and traceable to what you said? |
| **G2** | The IR | Is the specification complete, testable and unambiguous? |
| **G3** | Each target's code | Does it build, pass the frozen tests and respect the architecture? |
| **G4** | The composed app | Do iOS and Android behave the same? |
| **G5** | The release | Is it ready to ship, and do you approve? |

## ✨ Why it's different

| | |
|---|---|
| 🎯 **The spec is the truth** | Code, tests and diagrams derive from the IR. When they disagree, the output is wrong, not the spec. |
| 🔁 **Deterministic** | Unchanged inputs mean **zero model calls and zero diff**. A clean clone replays. |
| 🙋 **No silent defaults** | Anything sherpa would have to guess becomes a question. Time and models never answer it for you. |
| 🧪 **Behaviour before code** | A reference interpreter runs the IR, computes test vectors and mutation-tests your scenarios. |
| 🪶 **No lock-in in the app** | Generated apps build and run without sherpa, and hold no reference to it. |
| 🔌 **Platforms are data** | Everything about iOS and Android lives in *packs*. The engine names neither. |
| 💥 **Crash-proof** | Every step resumes after a kill. Writes are all or nothing. |
| 🔐 **Secrets stay out** | The repository holds references, never values. SSH signing of approvals is opt-in. |

## 🤖 Models write, programs judge

Each model role runs on a pinned model and effort, chosen by tier. Reviewers must bring evidence a program can check before a finding can block. Calls are cached by content, secrets are caught before a prompt leaves, and tests never call a real model.

Providers: Claude Code (your subscription), the Anthropic API, and OpenAI-compatible endpoints.

## 🖥️ The IDE

> [!NOTE]
> **Planned.** The IDE is rewritten after the engine. What follows is its design target.

A lightweight desktop app written in Rust, macOS first:

- 🗣️ **Interview cockpit** with a topic map of what is settled, open and untouched, and a live cost meter
- 📥 **One inbox** for every question, whoever asks it, with evidence and a proposed answer
- 🗺️ **Living UML diagrams**: state machines, navigation, sequences, components and more, derived from the IR
- 🔍 **Traceability** from a sentence in your brief to the elements that implement it
- 🟢 **The green-light drawer**: what you are approving, and where each decision came from
- 🔒 **A read-only spec**: you propose a change, a flow makes it

## 🧱 Architecture

```mermaid
flowchart TB
    IDE[Sherpa IDE] --> P[sherpa-protocol]
    CLI[sherpa-cli] --> E
    S[sherpa-server · JSON-RPC] --> E
    P -.- S
    E[sherpa-engine] --> IR[ir · sem · uml]
    E --> M[model]
    E --> K[pack · tools]
    E --> ST[store · sign]
    IR --> B[base · text · expr]
```

Crate dependencies point downward only, and CI refuses an upward edge. Expressions are [CEL](https://cel.dev), schemas are generated from the Rust types, and hashes are taken over canonical JSON (RFC 8785).

Exit codes are the same from the CLI and over JSON-RPC:

| `0` | `1` | `2` | `3` | `4` | `5` |
|:--:|:--:|:--:|:--:|:--:|:--:|
| done | failed | usage | waiting for you | paused | refused |

## 📍 Project status

*Snapshot of 17 December 2026, branch `sherpa/rewrite`.*

| | Milestone | What it delivers | State |
|:--:|---|---|---|
| ✅ | [M0](docs/rewrite/reports/M0.md) | Reset to a Rust workspace, library spikes | Done |
| ✅ | [M1](docs/rewrite/reports/M1.md) | Canonical JSON, IDs, YAML, atomic store, one-writer lock, tool runner | Done |
| ✅ | [M2](docs/rewrite/reports/M2.md) | IR format 1.0, CEL checker, linker, recorded operations, `ir check` / `refs` / `replay` | Done |
| ✅ | [M3](docs/rewrite/reports/M3.md) | Reference interpreter, test vectors, mutation testing, diagrams | Done |
| ✅ | [M4](docs/rewrite/reports/M4.md) | iOS and Android packs, generation, lock and drift, recipes | Done |
| ✅ | [M5](docs/rewrite/reports/M5.md) | Model roles and tiers, three providers, cache, redaction, cost meter | Done |
| ✅ | [M6](docs/rewrite/reports/M6.md) | Two-phase interview, brief, G1, IR writer, first G0 cases | Done |
| 🚧 | M7 | Gates G2–G5, signed acts, release and delivery | **In progress**, starting from G2 |
| ⬜ | M8 | Flows, green light, apply, resume, code back to spec | Planned |
| ⬜ | M9 | JSON-RPC protocol, server, full CLI | Planned |
| ⬜ | M10 | The *Lend* app end to end, second real-toolchain run | Planned |
| ⬜ | M11 | Documentation, the first real-model run, acceptance | Planned |
| ⬜ | After | The IDE | Planned |

### What you can rely on today

- **IR:** load, check, list references and replay recorded operations.
- **Semantics:** scenarios run on the reference interpreter, with vectors, walks, mutation reports and diagrams.
- **Generation:** both packs write the template-based part of *Lend*.
- **Interview to IR:** a scripted developer drives *Lend* from the first request to its eight IR files.
- **Crash recovery:** the interview and the IR writer resume after a stop at any tested failpoint.

### Not proven yet

- **No real model has been called.** The prompts are untested until G0 accepts them at M11.
- **Generated app tests have not passed yet.** In the first real-toolchain run, the template-written runtime, domain, ports and features built on both platforms; model-written units were still stubs.
- **No end-to-end flow.** Green light, apply and release are not built.
- **No server.** The protocol and server crates are placeholders.

<details>
<summary><b>Specification coverage: 467 of 698 rules referenced by a test</b></summary>

| Area | Rules | | Area | Rules |
|---|--:|---|---|--:|
| IR | 85 / 86 | | Brief and interview | 44 / 45 |
| Expressions | 40 / 40 | | IR writing | 32 / 35 |
| Semantics | 61 / 61 | | Gates | 39 / 51 |
| Generation | 40 / 44 | | Evaluation (G0) | 23 / 39 |
| Packs | 37 / 42 | | Flows | 0 / 77 |
| Models | 42 / 42 | | Targets and release | 0 / 46 |
| Records | 13 / 22 | | Reference app | 8 / 48 |
| Principles | 3 / 20 | | | |

Counted from the `// spec:` annotations in the working tree, M7 work in progress included. A reference is not proof that the test passes. The protocol and diagram specifications are not written yet.

</details>

## 🎒 The reference app: *Lend*

*"I want to keep track of the things I lend to friends, and be reminded when they're due."* Small on purpose, yet it needs a state machine, a port that can fail, device contacts, notifications, two languages and hand-written code. Every end-to-end scenario is proven on it.

## 🛠 Development

Requires Rust 1.100 or later.

```sh
cargo xtask ci                        # fmt, clippy, tests, deny, layering
cargo run -p sherpa-cli -- --version  # the full command set arrives at M9
```

The behaviour is defined by the [functional specification](docs/rewrite/spec/README.md): every rule has an ID and is proven by a test. The [plan](docs/rewrite/plan.md) and [milestone reports](docs/rewrite/reports/) tell the rest.

## 📄 License

[MIT](LICENSE) © 2026 Artides

<div align="center">
<sub>Models do the climbing. Programs check the ropes. You choose the summit.</sub>
</div>
