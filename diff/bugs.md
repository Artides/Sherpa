# Defects of the oracle (0194)

Each defect found in the TypeScript engine after `ts-oracle` is listed here, reproduced by the Rust engine, and fixed after the
cutover. Security, data-loss and nondeterminism defects are the exception: they are fixed in both engines with a new tag.

| ID | What | Where (oracle) | Case | Fixed |
|---|---|---|---|---|
| BUG-01 | `canonicalJson` drops every key named `__proto__`, at any depth: it builds the sorted copy by assignment, and `out["__proto__"] = v` sets the prototype instead of a key. Two values that differ only under `__proto__` have the same hash. No IR schema admits the key. | `src/core/util.ts` `sortKeys` | `cargo xtask probe json.canonical` (any seed; e.g. `{"__proto__": null}` gives `{}`) | after the cutover |

## Defects of the oracle's runtime (not reproduced)

| ID | What | Where | Case | Handling |
|---|---|---|---|---|
| ENV-01 | V8's `JSON.parse` in Node 26.0.0 can return a wrong key, depending on what the process parsed before (also with `--jitless`): after `JSON.parse('{"-1":"x","\\\\":null,"10":null}')`, parsing `{"-1":null,"\\u0000":1}` gives the key `"\\"` (a backslash) instead of NUL; keys `"\\n"` and `"\\t"` likewise. No sherpa document has such keys. | Node 26.0.0 (V8) | `cargo xtask probe json.canonical --n 1000000 --seed 7` (a few lines in a million) | not reproduced in Rust; the probe suite asks the oracle again for a differing request alone and counts such lines apart |
