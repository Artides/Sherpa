# 0151 The library's surface, derived and written as `api.json`

2026-12-13 · M17 · study §3.2.

**Decision.**

- In library delivery the composition is the library. Its surface is computed from the frozen IR (`src/core/library.ts`): the composition (its wiring, features and entry, as one element), and every element the surface's IRs provide (`snapshotOf`): the wired ports and the domains their signatures reach. A feature is never in it: it is reached through the composition alone.
- The pack names the declarations each kind of element makes public (`deliver.library.surface`, 0152), so the surface has elements (the IR's, the same on both targets) and declarations (each language's). Both go into the data unit `api.json`, whose key is its bytes.
- The library's one wiring entry is `make{App}(environment, overrides)`, beside `SherpaEnvironment` and `{App}Overrides`: every wired port is made by the module the library ships, and the consuming app may replace any port with its own implementation, which passes the contract the library ships as a test kit (0140 q11). No port is left for the consumer to implement.
- The library's name is the app's product name, or `<Product>Kit` when a module of the library already has that name.

**Why.** One derived surface drives G3's surface check, the semver of a release (0153) and the G5 packet; a declaration list per pack keeps the engine free of language rules.
