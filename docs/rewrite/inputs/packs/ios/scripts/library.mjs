// The library form of an iOS composition (M17): one script, one step each, so the engine names one command per step.
//   build     stage the package, then build its one product for the simulator, as an app that uses it would
//   stage     copy the package as it is published under {work}/library/<Library>: the generated modules, the modules
//             people own (from the path each target names), and the library's own module; never the project around it
//   consumer  stage, copy the consumer app beside it ({work}/consumer) and build it against the staged package alone
//   declared  what the built consumer app declares (Info.plist, the library's privacy manifest): SHERPA-DECLARED lines
//   override  the contract the library ships, run on the consumer's own implementation of a port: SHERPA-CONTRACT lines
//   package   the published form: a source archive (spm) or the XCFrameworks with their checksum (xcframework)
// Usage: node library.mjs <step> <project> <generated root> <work> <Library> <spm|xcframework> [destination]
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [step, project, root, work, name, form, destination] = process.argv.slice(2);
const staged = join(work, "library", name);
const consumer = join(work, "consumer");
const run = (args, cwd) => execFileSync("xcodebuild", args, { cwd, stdio: ["ignore", "inherit", "inherit"] });
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

function stage() {
  rmSync(staged, { recursive: true, force: true });
  mkdirSync(join(staged, "Sources"), { recursive: true });
  for (const file of ["Package.swift", "Sherpa-InfoPlist.xcconfig", "INTEGRATION.md", "api.json"]) {
    if (existsSync(join(root, "Library", file))) cpSync(join(root, "Library", file), join(staged, file));
  }
  const manifest = readFileSync(join(staged, "Package.swift"), "utf8");
  const targets = [...manifest.matchAll(/\.target\(\s*name: "(\w+)"[^\n]*?(?:\/\/ from (\S+))?$/gm)].map((m) => ({ name: m[1], from: m[2] }));
  for (const t of targets) {
    const source = t.from ? join(project, t.from, "Sources", t.name) : existsSync(join(root, "Library", "Sources", t.name)) ? join(root, "Library", "Sources", t.name) : join(root, "Sources", t.name);
    if (!existsSync(source)) fail(`the library's target ${t.name} has no sources at ${source}`);
    cpSync(source, join(staged, "Sources", t.name), { recursive: true });
  }
}

function copyConsumer() {
  rmSync(consumer, { recursive: true, force: true });
  cpSync(join(root, "Consumer"), consumer, { recursive: true });
  if (form === "xcframework") {
    const frameworks = join(work, "xcframeworks");
    if (!existsSync(frameworks)) fail(`there are no XCFrameworks at ${frameworks}: package them first`);
    cpSync(frameworks, join(consumer, "Frameworks"), { recursive: true });
  }
}

const simulator = "generic/platform=iOS Simulator";
const app = () => join(work, "derived-consumer", "Build", "Products", "Debug-iphonesimulator", "Consumer.app");

function xcframeworks() {
  // Each module the library ships becomes its own framework, built for distribution, for the device and the simulator.
  const out = join(work, "xcframeworks");
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const manifest = readFileSync(join(staged, "Package.swift"), "utf8");
  const dynamic = manifest.replace(/\.library\(name: "(\w+)", targets:/, '.library(name: "$1", type: .dynamic, targets:');
  writeFileSync(join(staged, "Package.swift"), dynamic);
  for (const [platform, sdk] of [["generic/platform=iOS", "iphoneos"], [simulator, "iphonesimulator"]]) {
    run(["archive", "-scheme", name, "-destination", platform, "-archivePath", join(work, `${name}-${sdk}.xcarchive`), "-derivedDataPath", join(work, "derived-xcframework"), "SKIP_INSTALL=NO", "BUILD_LIBRARY_FOR_DISTRIBUTION=YES", "-quiet"], staged);
  }
  const frameworkOf = (sdk) => {
    const base = join(work, `${name}-${sdk}.xcarchive`, "Products", "usr", "local", "lib");
    const found = existsSync(base) ? readdirSync(base).find((f) => f === `${name}.framework`) : undefined;
    if (!found) fail(`the archive for ${sdk} has no ${name}.framework: SwiftPM made no framework of the product`);
    return join(base, found);
  };
  run(["-create-xcframework", "-framework", frameworkOf("iphoneos"), "-framework", frameworkOf("iphonesimulator"), "-output", join(out, `${name}.xcframework`)], work);
  return out;
}

const say = (kind, value) => console.log(`SHERPA-DECLARED ${JSON.stringify({ kind, value })}`);
const plist = (file) => JSON.parse(execFileSync("plutil", ["-convert", "json", "-o", "-", file], { encoding: "utf8" }));

function walk(dir, found = []) {
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (entry === "PrivacyInfo.xcprivacy") found.push(path);
    else if (statSync(path).isDirectory()) walk(path, found);
  }
  return found;
}

switch (step) {
  case "build":
    stage();
    if (form === "xcframework") xcframeworks();
    else run(["build", "-scheme", name, "-destination", simulator, "-derivedDataPath", join(work, "derived-library"), "-quiet"], staged);
    break;
  case "stage":
    stage();
    break;
  case "consumer":
    stage();
    if (form === "xcframework") xcframeworks();
    copyConsumer();
    run(["build", "-project", "App/Consumer.xcodeproj", "-scheme", "Consumer", "-destination", simulator, "-derivedDataPath", join(work, "derived-consumer"), "CODE_SIGNING_ALLOWED=NO", "-quiet"], consumer);
    console.log(`SHERPA-ARTIFACT ${JSON.stringify({ path: app(), kind: "app" })}`);
    break;
  case "declared": {
    if (!existsSync(app())) fail(`there is no built consumer app at ${app()}: the consumer build did not run`);
    const info = plist(join(app(), "Info.plist"));
    for (const key of Object.keys(info).filter((k) => /^NS\w+UsageDescription$/.test(k))) say("usage", key);
    for (const mode of info.UIBackgroundModes ?? []) say("background", mode);
    // The library's privacy manifest is in its resource bundle inside the app, or in its framework.
    for (const file of walk(app())) {
      const manifest = plist(file);
      say("privacy", "manifest");
      for (const d of manifest.NSPrivacyCollectedDataTypes ?? []) say("privacy", d.NSPrivacyCollectedDataType);
      for (const a of manifest.NSPrivacyAccessedAPITypes ?? []) for (const r of a.NSPrivacyAccessedAPITypeReasons ?? []) say("reason", `${a.NSPrivacyAccessedAPIType}:${r}`);
    }
    break;
  }
  case "override":
    if (!existsSync(consumer)) {
      stage();
      copyConsumer();
    }
    run(["test", "-scheme", "SherpaConsumer", "-destination", destination || "platform=iOS Simulator,name=iPhone 16", "-derivedDataPath", join(work, "derived-consumer-tests")], consumer);
    break;
  case "package": {
    stage();
    const release = JSON.parse(readFileSync(join(root, "Library", "release.json"), "utf8"));
    const dist = join(work, "dist");
    mkdirSync(dist, { recursive: true });
    if (form === "xcframework") {
      const out = xcframeworks();
      const zip = join(dist, `${name}-${release.version}.xcframework.zip`);
      execFileSync("ditto", ["-c", "-k", "--keepParent", join(out, `${name}.xcframework`), zip]);
      const checksum = execFileSync("swift", ["package", "compute-checksum", zip], { cwd: staged, encoding: "utf8" }).trim();
      console.log(`SHERPA-ARTIFACT ${JSON.stringify({ path: zip, kind: "xcframework", checksum })}`);
    } else {
      const zip = join(dist, `${name}-${release.version}.zip`);
      execFileSync("ditto", ["-c", "-k", "--keepParent", staged, zip]);
      console.log(`SHERPA-ARTIFACT ${JSON.stringify({ path: zip, kind: "source" })}`);
    }
    break;
  }
  default:
    fail(`library.mjs: no step ${step}`);
}
