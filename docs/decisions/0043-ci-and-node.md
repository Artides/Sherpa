# 0043 CI runs what needs no model and no platform tool, on the LTS release

2026-12-11 · closing pass

**Decision.** `.github/workflows/ci.yml` runs on every push and pull request, on Ubuntu with the Node.js release `.nvmrc` names (24, the LTS line): `npm ci`, the type check, the tests, `sherpa ir check` and `sherpa drift` on the sample. `package.json` asks for Node.js 22 or later.

**Why not more.** G3 and G4 need Xcode and a simulator, and a JDK with the Android SDK; the reviews need a model. A CI that ran them would need a macOS runner and a credential, and would spend money on every push. The tests already cover the gates with stand-ins for the tools and the models, and the drift check is the part of G4 that needs neither.

**Limits.** The workflow has never run: nothing here can push. The suite was run on Node.js 25.9, the release on this machine, not on 24. No test uses anything newer than Node.js 22 offers, as far as reading the code can tell.
