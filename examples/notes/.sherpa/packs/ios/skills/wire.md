The IR types `timestamp`, `duration` and `bytes` are `Timestamp`, `TimeSpan` and `Bytes` here. They are visible in
every file of the module without an import; do not import `SherpaRuntime` or `Foundation` for them.

- `Timestamp` is an instant to the millisecond. Compare with `<`, `<=`, `==`. `a - b` of two instants is a `TimeSpan`;
  `t + span` and `t - span` are instants. The CEL literal `timestamp("2026-01-02T03:04:05Z")` is
  `Timestamp(wire: "2026-01-02T03:04:05Z")!`. `t.date` is the Foundation `Date`.
- `TimeSpan` is a length of time to the nanosecond and may be negative. Compare with `<`, `<=`, `==`; add and subtract
  with `+` and `-`. The CEL literal `duration("90s")` is `TimeSpan(seconds: 90)`; `duration("1h30m")` is
  `TimeSpan(seconds: 5400)`; `duration("0.25s")` is `TimeSpan(milliseconds: 250)`.
- `Bytes` is Foundation's `Data`. CEL `size(b)` is `b.count`.

Never use `Date()`, `Date.now` or a clock: an instant comes from the state, an event or a port.
