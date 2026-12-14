The notes sample delivered as a library on both targets (M17, `docs/m17/study-m17.md`). The sample stays an app; these
files turn a copy of it into a library:

- `interview.yaml`: the sample's interview with a ninth answer, on delivery.
- `native/`: the modules people own, with their implementation classes internal, as a library that ships them keeps them
  out of its surface (`library/extra-public`); each module's factory stays public.

`test/support/library.ts` makes the copy.
