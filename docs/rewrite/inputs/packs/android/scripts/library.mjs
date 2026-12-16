// The library form of an Android composition (M17): one script, one step each, so the engine names one command per step.
//   build     assemble the library's release AAR
//   stage     publish the library, and every module it needs, generated or owned, to a Maven repository under {work}/m2,
//             as the registry would hold them; an init script gives each module a publication, and changes no file
//   consumer  stage, copy the consumer app beside it ({work}/consumer) and build it against {work}/m2 alone
//   declared  the consumer's merged manifest, as SHERPA-DECLARED lines: what the library brings in through the merge
//   override  the contract the library ships, run on the consumer's own implementation of a port: SHERPA-CONTRACT lines
//   package   publish the release, signed, to {work}/dist/m2: the signing key and its passphrase come in the environment only
// Usage: node library.mjs <step> <project> <generated root> <work> <Library> <gradle> <sdk>
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [step, , root, work, , gradle, sdk] = process.argv.slice(2);
const library = join(root, "library");
const consumer = join(work, "consumer");
const m2 = join(work, "m2");
const fail = (message) => {
  console.error(message);
  process.exit(1);
};
const env = { ...process.env, ANDROID_HOME: sdk };
const run = (dir, args) => execFileSync(gradle, ["-p", dir, "--console=plain", ...args], { cwd: dir, env, stdio: ["ignore", "inherit", "inherit"] });

// What the consumer asks for: sherpa.stage:<artifact>:0.0.0-stage, from its own build file.
const wanted = () => {
  const m = /"sherpa\.stage:([^:"]+):([^"]+)"/.exec(readFileSync(join(root, "consumer", "build.gradle.kts"), "utf8"));
  if (!m) fail("the consumer's build file names no staged library");
  return { artifact: m[1], version: m[2] };
};

// Every module of every build gets a publication to the repository named on the command line; the library has its own.
const INIT = `
gradle.allprojects { p ->
  if (p.findProperty("sherpa.stageRepository") == null) return
  p.version = p.findProperty("sherpa.version")
  if (!p.group || p.group == p.rootProject.name || p.group.toString().isEmpty()) p.group = "native"
  p.pluginManager.withPlugin("com.android.library") {
    if (p.name == "${"$"}{p.rootProject.name}" && p.rootProject.name.endsWith("-library")) return
    p.apply plugin: "maven-publish"
    p.android { publishing { singleVariant("release") } }
    p.afterEvaluate {
      p.publishing {
        publications { sherpa(MavenPublication) { from p.components.release } }
        repositories { maven { name = "sherpaStage"; url = p.uri(p.findProperty("sherpa.stageRepository")) } }
      }
    }
  }
  p.pluginManager.withPlugin("org.jetbrains.kotlin.jvm") {
    p.apply plugin: "maven-publish"
    p.afterEvaluate {
      p.publishing {
        publications { sherpa(MavenPublication) { from p.components.java } }
        repositories { maven { name = "sherpaStage"; url = p.uri(p.findProperty("sherpa.stageRepository")) } }
      }
    }
  }
}
`;

// The generated modules, then each module people own, then the library: each build publishes what it has, at one version.
function publishAll(repository, version, library_) {
  const init = join(work, "sherpa-stage.gradle");
  writeFileSync(init, INIT);
  const props = [`-Psherpa.stageRepository=${repository}`, `-Psherpa.version=${version}`];
  run(root, ["-I", init, ...props, "publishAllPublicationsToSherpaStageRepository"]);
  const settings = readFileSync(join(library, "settings.gradle.kts"), "utf8");
  for (const m of settings.matchAll(/includeBuild\("\.\.\/([^"]+)"\)/g)) run(join(library, "..", m[1]), ["-I", init, ...props, "publishAllPublicationsToSherpaStageRepository"]);
  run(library, ["-I", init, ...props, `-Psherpa.repository=${repository}`, ...library_, "publishReleasePublicationToSherpaRepository"]);
}

function stage() {
  rmSync(m2, { recursive: true, force: true });
  mkdirSync(m2, { recursive: true });
  const { artifact, version } = wanted();
  publishAll(m2, version, ["-Psherpa.group=sherpa.stage", `-Psherpa.artifact=${artifact}`]);
}

function copyConsumer() {
  rmSync(consumer, { recursive: true, force: true });
  cpSync(join(root, "consumer"), consumer, { recursive: true });
}

function find(dir, name) {
  if (!existsSync(dir)) return undefined;
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (entry === name) return path;
    if (statSync(path).isDirectory()) {
      const found = find(path, name);
      if (found) return found;
    }
  }
  return undefined;
}

const say = (kind, value) => console.log(`SHERPA-DECLARED ${JSON.stringify({ kind, value })}`);

switch (step) {
  case "build":
    run(library, ["assembleRelease"]);
    break;
  case "stage":
    stage();
    break;
  case "consumer":
    stage();
    copyConsumer();
    run(consumer, ["assembleDebug", "processReleaseMainManifest"]);
    break;
  case "declared": {
    const merged = find(join(consumer, "build", "intermediates", "merged_manifest", "release"), "AndroidManifest.xml") ?? find(join(consumer, "build", "intermediates", "merged_manifests"), "AndroidManifest.xml");
    if (!merged) fail(`there is no merged manifest of the consumer under ${consumer}/build: the consumer build did not run`);
    const xml = readFileSync(merged, "utf8");
    for (const m of xml.matchAll(/<uses-permission(?:-sdk-23)?\s+[^>]*android:name="([^"]+)"/g)) say("permission", m[1]);
    break;
  }
  case "override":
    if (!existsSync(consumer)) {
      stage();
      copyConsumer();
    }
    run(consumer, ["testDebugUnitTest"]);
    break;
  case "package": {
    const dist = join(work, "dist", "m2");
    mkdirSync(dist, { recursive: true });
    if (!process.env.SHERPA_SIGNING_KEY) fail("the signing key is not in the environment: set it with sherpa target secret android signingKey --prompt");
    const release = Object.fromEntries(readFileSync(join(library, "release.properties"), "utf8").split("\n").filter((l) => /^\w+=/.test(l)).map((l) => l.split("=")));
    publishAll(dist, release.version, ["-Psherpa.sign=true"]);
    const files = [];
    const walk = (d) => readdirSync(d).forEach((e) => (statSync(join(d, e)).isDirectory() ? walk(join(d, e)) : e.endsWith(".aar") && files.push(join(d, e))));
    walk(dist);
    if (files.length === 0) fail(`no .aar in ${dist}`);
    console.log(`SHERPA-ARTIFACT ${JSON.stringify({ path: files[0], kind: "aar" })}`);
    break;
  }
  default:
    fail(`library.mjs: no step ${step}`);
}
