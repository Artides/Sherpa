// What a built iOS product declares (M16, 0146): one SHERPA-DECLARED line per fact, read with plutil, compared by the engine.
// Usage: node declared.mjs <path to the .app> [<what only the test host may hold, separated by commas>]
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const app = process.argv[2];
if (!app || !existsSync(app)) {
  console.error(`there is no built product at ${app}`);
  process.exit(2);
}
const say = (kind, value) => console.log(`SHERPA-DECLARED ${JSON.stringify({ kind, value })}`);
const plist = (file) => JSON.parse(execFileSync("plutil", ["-convert", "json", "-o", "-", file], { encoding: "utf8" }));
const info = plist(join(app, "Info.plist"));
say("name", info.CFBundleDisplayName ?? info.CFBundleName);
say("id", info.CFBundleIdentifier);
say("version", info.CFBundleShortVersionString);
say("build", info.CFBundleVersion);
for (const key of Object.keys(info).filter((k) => /^NS\w+UsageDescription$/.test(k))) say("usage", key);
for (const mode of info.UIBackgroundModes ?? []) say("background", mode);
const privacy = join(app, "PrivacyInfo.xcprivacy");
if (existsSync(privacy)) {
  const manifest = plist(privacy);
  say("privacy", "manifest");
  for (const d of manifest.NSPrivacyCollectedDataTypes ?? []) say("privacy", d.NSPrivacyCollectedDataType);
  for (const a of manifest.NSPrivacyAccessedAPITypes ?? []) for (const r of a.NSPrivacyAccessedAPITypeReasons ?? []) say("reason", `${a.NSPrivacyAccessedAPIType}:${r}`);
}
// What only the test host of the view tests may hold (0109), such as a private API: one line for each found in a file of the product.
const hostOnly = (process.argv[3] ?? "").split(",").filter((name) => name !== "");
const files = (dir) => readdirSync(dir).flatMap((name) => (statSync(join(dir, name)).isDirectory() ? files(join(dir, name)) : [join(dir, name)]));
if (hostOnly.length > 0) {
  const found = new Set();
  for (const file of files(app)) {
    const bytes = readFileSync(file);
    for (const name of hostOnly) if (bytes.includes(name)) found.add(name);
  }
  for (const name of found) say("private-api", name);
}
const icons = readdirSync(app).filter((f) => /^AppIcon.*\.png$/.test(f));
if (icons.length === 0 && !existsSync(join(app, "Assets.car"))) say("icon", "placeholder");
