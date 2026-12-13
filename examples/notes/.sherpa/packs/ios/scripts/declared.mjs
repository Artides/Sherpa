// What a built iOS product declares (M16, 0146): one SHERPA-DECLARED line per fact, read with plutil, compared by the engine.
// Usage: node declared.mjs <path to the .app>
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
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
const icons = readdirSync(app).filter((f) => /^AppIcon.*\.png$/.test(f));
if (icons.length === 0 && !existsSync(join(app, "Assets.car"))) say("icon", "placeholder");
