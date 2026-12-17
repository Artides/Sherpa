<div align="center">

<img src="docs/ide/design/logo/sherpa_logo.png" alt="sherpa" width="260">

### Describe the app. Answer the hard questions. Give one green light.<br>Get native iOS and Android.

**Spec-driven development for native mobile apps, where models write and programs judge.**

![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?logo=rust)
![Targets](https://img.shields.io/badge/targets-SwiftUI_%7C_Jetpack_Compose-f39c0b)
![Status](https://img.shields.io/badge/status-greenfield_rewrite-blue)
![License](https://img.shields.io/badge/license-MIT-green)

[How it works](#-how-it-works) · [Why it's different](#-why-its-different) · [The IDE](#%EF%B8%8F-the-ide) · [Architecture](#-architecture) · [Roadmap](#%EF%B8%8F-roadmap)

</div>

---

> [!IMPORTANT]
> Sherpa is being **rewritten from scratch in Rust**. The foundations, IR, semantics, packs and model layer are in place; the interview is being built. It can't yet take you from an interview to an app. See the [roadmap](#%EF%B8%8F-roadmap).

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

## 🗺️ Roadmap

| | Milestone | |
|:--:|---|---|
| ✅ | M0–M1 | Reset, foundations, atomic store |
| ✅ | M2 | IR format 1.0 and checks |
| ✅ | M3 | Reference interpreter, mutation testing, diagrams |
| ✅ | M4 | iOS and Android packs, generation, drift |
| ✅ | M5 | Model layer |
| 🚧 | M6 | Interview and brief |
| ⬜ | M7–M8 | Gates and flows |
| ⬜ | M9 | Protocol, server, CLI |
| ⬜ | M10–M11 | Reference app, acceptance |
| ⬜ | Next | The IDE |

In the first real-toolchain run, the template-written runtime, domain, ports and features built on both platforms. Model-written units were still stubs, so passing app tests are not yet proven.

## 🎒 The reference app: *Lend*

*"I want to keep track of the things I lend to friends, and be reminded when they're due."* Small on purpose, yet it needs a state machine, a port that can fail, device contacts, notifications, two languages and hand-written code. Every end-to-end scenario is proven on it.

## 🛠 Development

Requires Rust 1.100 or later.

```sh
cargo xtask ci                        # fmt, clippy, tests, deny, layering
cargo run -p sherpa-cli -- --version  # the CLI itself arrives at M9
```

The behaviour is defined by the [functional specification](docs/rewrite/spec/README.md): every rule has an ID and is proven by a test. The [plan](docs/rewrite/plan.md) and [milestone reports](docs/rewrite/reports/) tell the rest.

## 📄 License

[MIT](LICENSE) © 2026 Artides

<div align="center">
<sub>Models do the climbing. Programs check the ropes. You choose the summit.</sub>
</div>
