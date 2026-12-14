# 0042 Timestamps, durations and bytes: one form in JSON, and a runtime a pack brings only where they are used

2026-12-11 · closing pass · the three core types had no form in vectors, Swift or Kotlin

**Decision.**

- **One wire form**, the same in an IR, a vector and on every target: a timestamp is RFC 3339 in UTC with at most milliseconds (`2026-01-02T03:04:05.250Z`; whole seconds have no fraction); a duration is seconds with an `s` (`90s`, `0.25s`, `-3.5s`); bytes are base64 with padding. The reference interpreter turns these into the values CEL computes on and back, so comparison, arithmetic and `size()` work in expressions, and a value that is not in the form is a diagnostic.
- **Samples at the edges.** The values the vectors try include every instant and duration written in an expression, and a millisecond to either side, as they already do for numbers.
- **A runtime per pack, written by a template.** The platforms' own types do not encode to the wire form (a Swift `Date` is a number in JSON; a Kotlin `ByteArray` is equal only to itself). Each pack has `Timestamp`, `TimeSpan` and `Bytes` that do, in a module of the generated project.
- **Only where used.** A unit with `when: usesWire` exists only for an IR that declares one of the types, itself or through what it needs. A project that uses none has no runtime module and its files are byte for byte what they were.
- **The implementer is told only then.** `skills/wire.md` of the pack is given to the implementer for the units of such an IR and is part of their key, so adding the page did not make one unit of the sample stale.

**Verified.** A value type with all three and four invariants, added to the sample's domain in a scratch copy: Haiku 5.5 wrote the invariants at the first attempt on both targets, and the generated tests pass on the 19 vectors of the type (Xcode on the simulator, Gradle on the JVM).

**What the first real run found.** On iOS the model added `import SherpaRuntime`, which the architecture rule refuses, and five attempts with two models did not recover: the true cause was that a package with one library has no `-Package` scheme, so the build failed for a reason no file of the implementer could fix. The package now always has an umbrella product, and a module that uses the types gets aliases, so nothing needs the import.

**Limits.** No CEL function on parts of a timestamp (`getFullYear` and the like) is translated by guidance; an implementer meeting one has only the stub to go by. Time zones do not exist: an instant is UTC. Sub-millisecond instants are refused, not rounded. No view shows one of these types yet, so nothing says how a pack formats a date for a person.
