# 0001: The toolkit

**Status:** proposed, 2026-12-14 (end of I0). **Waits for the owner's choice** (plan, I0: "Needs: the owner's choice of
toolkit. Stop.").

## Context

D1: a pure-Rust GUI, no webview. Spike S1 compared GPUI (through gpui-kit 0.13 on the `gpui-pre` 0.3.16 line) and egui
0.38 on the plan's three probes; iced 0.14 and Slint 1.19 were left out with reasons. Measurements, criteria and sources:
`docs/ide/reports/S1.md`.

## Proposed decision

GPUI through gpui-kit, on the line gpui-kit pins. `ide-ui` is the only crate that depends on it; `ide-core`, `ide-editor`
and `ide-canvas` stay free of toolkit types (plan 8.1), so a change of line (official `gpui`, `gpui-pre`, GPUI Fast) or of
toolkit touches `ide-ui` alone. `deny.toml` allows MPL-2.0 for the crates GPUI's graph brings, if the owner agrees.

## Alternatives refused

- **egui 0.38**: steady and simple, cheaper in binary size and crates, but its text widget is not a code editor: the
  gutter, folding and visible-line layout would be built by the IDE, and it already holds 156 MB idle with the 5,000-line
  file against a 200 MB budget for the whole IDE.
- **iced 0.14**: no built-in AccessKit, IME composition not reachable from its editor's public API (third-party report).
- **Slint 1.19**: its royalty-free licence adds an attribution duty to an MIT tool; GPL otherwise.

## Consequences

- The IDE follows a pre-1.0, fast-moving stack: pin gpui-kit exactly, upgrade in a commit of its own with the probes run
  again.
- If the owner chooses egui, this file is rewritten with that choice and the editor work of I5 grows (gutter, folding,
  visible-line layout).
