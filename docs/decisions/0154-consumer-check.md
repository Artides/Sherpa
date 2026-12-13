# 0154 G4 layer 5 `consumer`: an app the engine writes uses the library as an outsider would

2026-12-13 · M17 · study §3.2. Details taken by the integrator on the owner's standing instruction; approved by the owner on 2026-12-13 (0160).

**Decision.**

- Layer 5 runs per target in the form the composition is delivered there: `project` for an app (M16, unchanged), `consumer` for a library; a composition delivered both ways names the layer `project+consumer`. The packet key is the layer's name.
- The consumer app is a set of library units (`Consumer/` on iOS, `consumer/` on Android), never shipped and outside the library's product. It wires `make{App}` as `INTEGRATION.md` says and overrides the first port a module people own implements with `Consumer{Port}`, a stub that forwards to the library's own factory.
- The steps, each a pack command (`node <pack>/scripts/library.mjs <step>`, so each is a named command a fake tool can stand for):
  1. the surface still holds (G3's check again);
  2. `stage`: the packaged library is put under `{work}`, the build folder, as an outsider gets it: on iOS a package of its own at `{work}/library/{Library}` with every module's sources copied in (the modules people own from the path each target names); on Android every module published to a Maven repository at `{work}/m2` through an init script that changes no file (`library/stage`);
  3. `buildConsumer`: the consumer app, copied to `{work}/consumer`, built against what was staged and nothing else (`library/consumer-build`);
  4. `declared`, on the consumer's product: the same comparison as the app's, under `library/undeclared` and `library/extra`, with the form's own `implicit` list; a library has no icon or name check;
  5. `override`: the contract the library ships, run on the stub (`{Port}Contract.observe`), checked against the port's vectors like a module's contract (`library/override`).
- On iOS the usage descriptions reach the consumer only through `Sherpa-InfoPlist.xcconfig`, which the consumer's settings include; on Android the library's manifest carries the permissions and the merge brings them in.
