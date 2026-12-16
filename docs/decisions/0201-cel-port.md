# 0201: CEL in the Rust engine: the TypeScript engine's library, ported

> **Superseded** by the greenfield rewrite (`docs/rewrite/plan.md`, decision 0206): this records the abandoned port of the TypeScript engine.

**Status:** accepted, 2026-12-16 (S7-R2, OD-30, 0194). Crate `sherpa-cel`. Replaces the plan's choice of a vendored
`cel-core` with patches (S7-R2 in `docs/followup/plan.md`, SR-3); `crates/vendor/cel-core` is removed.

## Decision

The Rust engine checks and evaluates CEL with a line-by-line port of the library the TypeScript engine uses,
`@marcbachmann/cel-js` 8.0.0 (MIT, Copyright (c) 2025 Marc Bachmann; the notice is kept in
`crates/sherpa-cel/LICENSE-cel-js`), configured as the engine configures it (`unlistedVariablesAreDyn: false`,
`homogeneousAggregateLiterals: false`, `enableOptionalTypes: false`), and a port of the engine's facade over it
(`src/core/cel/cel.ts`): IR types declared to CEL, JSON values converted at the boundary, `.matches` read with Unicode `\s`
(0059), errors in the engine's words (0191).

Ported: the lexer and parser (UTF-16 positions, the limits, macro expansion), the registry of types, functions and
operators in the library's order, overload resolution, the type checker, the evaluator (static and run-time dispatch,
comprehensions with the library's error absorption, `has`, `cel.bind`), the built-in functions with JavaScript's semantics
where the library leaves them to JavaScript (BigInt and Number arithmetic and comparison, `Date` and its local-time
getters, `Number(string)`, `String.prototype` methods in UTF-16, `Buffer` base64), and the library's own corners: an empty
list has the type `list<T>`, a bare placeholder is written `undefined`, an empty list's size in an error is `undefined`,
`duration + timestamp` is typed a duration and holds a `Date`, a JSON object that owns a `constructor` key defeats the
library's type tests, and `__proto__` keys are dropped from results.

### Why a port, not `cel-core`

Behaviour must be the oracle's, bug for bug (0194). A CEL library written to the specification differs from cel-js
wherever cel-js differs from the specification, and those places are many and small: what type-checks, which overload
applies, what an error says, how a number or a date is written. Each would be a patch on a vendored library and a
difference found one case at a time. A port reproduces them by construction; the property suite then has nothing to explain.

## How it is checked

`cargo xtask probe cel.check` and `cargo xtask probe cel.eval` generate typed expressions over a scope of every IR type
(int, double, string, bool, bytes, timestamp, duration, lists, maps, `unit`), mostly well typed, some with an operand of
another type and some damaged as text, and evaluate them with random values, wrong-typed and malformed ones included. On
2026-12-16: `cel.check` 100,000 requests (seed 10), 0 different; `cel.eval` 100,000 (seed 11) and 100,000 (seed 12),
0 different, 398 and 430 known gaps. The 80-request sample of R0 is identical byte for byte.

## Known gaps

What the port does not cover is refused with an error that starts `gap(0201)`, never answered differently; the probe counts
these apart. None occurs with values the engine passes: IR values are checked against their wire forms before evaluation.

- An integer beyond the 128-bit range (a JSON number such as `1e300` given as an `int`, or `int()` of such a double).
- A string cut inside a surrogate pair (`substring`, `split('')` on astral characters): Rust strings cannot hold a lone
  surrogate.
- A date V8 reads by its older, non-ISO rules (`new Date("yesterday")`, a zoned getter on a year below 1000); a value of
  that kind is a gap only when the expression reads it.
- A timestamp used as a map key (`Date.prototype.toString` names the local time zone in the words of ICU).

Not reproduced, and not reachable from the engine's expressions: asynchronous functions, optional types (disabled by the
engine), registered message types other than the facade's `$variable` schemas, the order of fields of a message instance
as JavaScript loads them lazily, time zones other than IANA names and `±HH:MM` offsets, and regular expressions outside the
JavaScript syntax that `fancy-regex` reads the same way (`crates/sherpa-cel/src/regexp.rs` translates the classes that
differ and refuses what JavaScript refuses in Unicode mode).
