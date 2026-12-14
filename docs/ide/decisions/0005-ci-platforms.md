# 0005: CI runs on macOS only for now; Linux and Windows on request

**Status:** accepted, 2026-12-14 (owner, at the I0 stop).

## Context

D5 asks for macOS, Linux and Windows, all built and tested in CI. The owner does not want the Linux and Windows pipelines
yet, and wants the way to them kept open.

## Decision

- `.github/workflows/ide.yml` runs `test` and `deny` on macOS on every trigger.
- A manual run (`workflow_dispatch`) with `platforms = all` runs `test` (and, for the probes, `spikes`) on macOS, Linux and
  Windows: the matrix is one expression, and making `all` the default turns them on for every push.
- The code stays portable: no macOS-only API outside `cfg(target_os = "macos")`, paths through `std::path`, the engine
  started by program and arguments (never a shell line). What only Linux or Windows can prove (the engine there, packaging)
  is listed as not verified in each report until the owner turns the platforms on.

## Alternatives refused

- **Delete the Linux and Windows jobs**: the way back would be rewriting them.
- **Keep them on every push**: the owner said not for now.

## Consequence for "done" (plan, section 12)

v1's criterion "both flows run from the window … on Linux and Windows as far as I0 allows" and I9's three packages wait for
the platforms to be turned on; the reports say so.
