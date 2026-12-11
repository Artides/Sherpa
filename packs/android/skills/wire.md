The IR types `timestamp`, `duration` and `bytes` are `generated.sherpa.Timestamp`, `generated.sherpa.TimeSpan` and
`generated.sherpa.Bytes` here. Write them with their package, as the stub does; do not import them.

- `Timestamp` is an instant to the millisecond. Compare with `<`, `<=`, `==`. `a - b` of two instants is a `TimeSpan`;
  `t + span` and `t - span` are instants. The CEL literal `timestamp("2026-01-02T03:04:05Z")` is
  `generated.sherpa.Timestamp.parse("2026-01-02T03:04:05Z")!!`.
- `TimeSpan` is a length of time to the nanosecond and may be negative. Compare with `<`, `<=`, `==`; add and subtract
  with `+` and `-`. The CEL literal `duration("90s")` is `generated.sherpa.TimeSpan.ofSeconds(90)`; `duration("1h30m")`
  is `TimeSpan.ofSeconds(5400)`; `duration("0.25s")` is `TimeSpan.ofMilliseconds(250)`.
- `Bytes` holds bytes and is equal to another when their content is. CEL `size(b)` is `b.size`.

Never use `System.currentTimeMillis()`, `Instant.now()` or a clock: an instant comes from the state, an event or a port.
