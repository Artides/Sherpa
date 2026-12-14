# 0082 The engine downloads the Gradle a pack pins, checked against a hash it holds

2026-12-12 · M10 · `docs/m5/answers.md` §5 ("the engine downloads a pinned Gradle version, so builds are reproducible on any machine and in CI"); `docs/m10/study-m10.md` §1.7, question 6.

**Context.** The Android pack's commands name `{gradle}`, and its only source was `adapters.android.gradle` in the project's config: the sample's holds a path under one machine's `~/.gradle/wrapper/dists/<hash>/`. A config of the repository then names one machine, and another machine or CI must find a Gradle of the right version by hand. The pack already pins the version (`platform.gradle: "8.11.1"`).

**Decision** (`src/core/generate/gradle.ts`).

- `PINNED_GRADLE`: for each version the engine can fetch, the SHA-256 of the official `gradle-<v>-bin.zip`, as services.gradle.org publishes it (8.11.1: `f397b287…51c6`, read 2026-12-12 from `services.gradle.org` and `downloads.gradle.org`, which agree). The hash is the engine's, not the download server's: a file the server changed is refused.
- `ensureGradle(version)`: the program `<cache>/gradle/gradle-<v>/bin/gradle`, where the cache is `SHERPA_CACHE` or `~/.cache/sherpa`, outside every project. When it is not there: download, refuse a hash that is not the pinned one (nothing is unpacked), `unzip` into a temporary folder of the cache, and move the folder into place in one step, so a half-done download is never taken for a tool. A version with no pinned hash is refused before any download, with what to do.
- The adapter fills `{gradle}` this way when the config sets none and the pack pins a version; a value in the config still wins (a machine with no network, a mirror). The download happens at the first command that needs it.
- `toolsGradle(version?)` in the API, for a command `sherpa tools gradle` that fetches it ahead (CI); the integrator adds the command.

**What was checked** (`test/gradle.test.ts`, no download: the fetch and `unzip` are stand-ins): the pinned hash is the one of the version the Android pack pins; a pinned version is fetched once, unpacked into the cache and then taken from it; a download with another hash is refused and nothing unpacked; an unknown version is refused before any fetch; the Android pack's build runs the cached Gradle when the config names none, and the config's when it names one.

**Limits.** Not run against the real server here (stream rule: no builds, no network in tests). One version pinned; a pack that pins another needs its hash added. The notes config keeps its machine path until the integrator removes it; the pilot's config names none.
