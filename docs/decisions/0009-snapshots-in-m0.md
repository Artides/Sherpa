# 0009 Interface snapshots in the M0 samples are written by hand

2026-12-10 · temporary

The brief says snapshots are copied by the engine, never by a model. In M0 there is no linker, so the `snapshot` blocks of the sample IRs were written by hand, with a placeholder hash of zeros, to show the shape. From M1 the linker writes them from the frozen provider and the hand-written ones are replaced; until then they are not evidence of anything.
