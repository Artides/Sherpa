# sherpa IDE

A desktop client of the Sherpa engine: it shows a project's brief, IR, flows, generated code and hand code, drives the
flows of `docs/sherpa.md` §6 through the engine's JSON-RPC protocol (`sherpa serve`), and writes nothing a person did not
ask for. Rust and GPUI (decision 0001). v1 is built and tested on **macOS only** (plan 0.4); the code stays portable.

The plan is `docs/ide/plan.md`; decisions are `docs/ide/decisions/`, milestone reports `docs/ide/reports/`, what the IDE
needs from the engine `docs/ide/followups.md`, and the IDE's own open gaps `docs/ide/refinement.md`.

## Install

You need the engine and Node 22 or later, then either the packaged app or a build from source.

**The engine.** Its package is private (follow-up F-26): clone this repository and build it once:

```sh
npm install && npm run build      # in the repository's root; makes dist/, which the IDE prefers
```

or put a `sherpa` command on your `PATH` (`npm link` in the repository).

**The app.** `cargo xtask package` (in `ide/`) builds `target/package/sherpa IDE.app` and
`target/package/sherpa-IDE-<version>-macos-arm64.zip`. Copy the app to `/Applications`.

- With no identity it is signed **ad hoc**: macOS will not open it from the Finder the first time it was downloaded or
  copied from another machine. Right-click it, choose **Open**, then **Open** again; or run
  `xattr -dr com.apple.quarantine "/Applications/sherpa IDE.app"`. A build made on your own Mac opens directly.
- To sign it for distribution, set `SHERPA_IDE_SIGN_IDENTITY` to a "Developer ID Application" identity of your keychain
  before `cargo xtask package`: it is then signed with the hardened runtime and a timestamp. Notarize the zip with
  `xcrun notarytool submit <zip> --keychain-profile <profile> --wait`, then `xcrun stapler staple "sherpa IDE.app"`. The
  bundle identifier `local.sherpa.ide` (`xtask/src/package.rs`) is a placeholder: change it before signing for real.

**From source.** Rust from `rust-toolchain.toml`; then in `ide/`: `cargo run --release -p ide-app -- <project folder>`.

## Run

```sh
sherpa-ide [project folder] [--open <path from the project root> | flow:<CH-id> | packet:<CH-id> | inbox | ir:<IR>[:markdown|graph|vectors|views|<version>] | ir-edit:<IR>:<address> | bump:<IR> | rename:<IR>:<element> | story[:<feature>[:<screen>]]]
```

- With no folder, from a terminal, it opens the current folder. Opened from the Finder or the Dock, it opens the project
  you opened last, or asks for a folder.
- **⌘O** opens another project in a window of its own. **⌘P** goes to anything. **⌘,** opens the settings.
- A folder with no `.sherpa/` opens as an empty project: starting a new app (Ask) creates it.

## How it finds the engine

In this order (plan 7.1, `crates/sherpa-client/src/discover.rs`); the status bar says which rule found it:

1. the **Engine command** setting, a full command line (`serve --root …` is added);
2. the **Engine repository** setting, or the repository the IDE was built in: `node <repo>/dist/cli/main.js` when
   `dist/` is at least as new as `src/`, else the sources in one Node process (`node --import <repo>/node_modules/tsx/dist/loader.mjs <repo>/src/cli/main.ts`);
3. a `sherpa` on the `PATH`.

Node is the **Node** setting, else `node` on the `PATH`. An app opened from the Finder gets macOS's short `PATH`, so the
IDE asks your login shell for yours (`$SHELL -i -l`, at most 3 s, while the window draws) and gives it to the engine,
which runs `git`, `ssh-keygen` and the platform tools with it.

Signing needs a key **path** in the settings; the IDE never reads or sends the key. Signing is off, with the reason shown,
when the project has no approvers file.

## Your files

All in one folder per person, never in a project: `~/Library/Application Support/Sherpa IDE` (`SHERPA_IDE_HOME` moves it; the folder keeps the name it had in I9, so settings are not lost).

| What | Where |
| --- | --- |
| Settings | `settings.json` |
| The project opened last | `last-project` |
| Logs, one per launch, the newest 10 kept | `logs/<UTC time>-<pid>.log`: the launch, the engine's connection and exits, failed calls, start-up timings. No keys, signatures or file contents. |
| Crash reports | `crashes/<UTC time>-<pid>.txt`: where, the message, the backtrace, the log of that launch. The next launch says so once. Nothing is sent anywhere. |
| Copies kept when you unlock a generated file (the diff base) | `snapshots/` |
| Storyboard positions you moved | `storyboard/` |
| The Swift language server's build | `lsp/` |

## Develop

```sh
cargo build --workspace
cargo test --workspace          # live tests start the engine of this repository on copies of examples/notes, with recorded models
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cargo deny check
cargo xtask describe            # snapshot rpc.describe and regenerate the protocol bindings
cargo xtask package             # the macOS app and its zip
cargo xtask budget 3            # the budget of plan 8.1 on the packaged app, 3 runs; opens and quits windows
```

No test calls a real model or needs a real key. Tests that open windows (`budget`, the captures in the reports) are run by
hand; CI runs the headless suite (`.github/workflows/ide.yml`).
