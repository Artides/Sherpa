// What a built Android product declares (M16, 0146): one SHERPA-DECLARED line per fact of the merged release manifest,
// compared by the engine. Usage: node declared.mjs <merged AndroidManifest.xml>
import { existsSync, readFileSync } from "node:fs";

const file = process.argv[2];
if (!file || !existsSync(file)) {
  console.error(`there is no merged manifest at ${file}: the release build did not run`);
  process.exit(2);
}
const xml = readFileSync(file, "utf8");
const say = (kind, value) => console.log(`SHERPA-DECLARED ${JSON.stringify({ kind, value })}`);
const attr = (name) => new RegExp(`${name}="([^"]*)"`).exec(xml)?.[1];
say("id", attr("package"));
say("version", attr("android:versionName"));
say("build", attr("android:versionCode"));
say("targetSdk", attr("android:targetSdkVersion"));
for (const m of xml.matchAll(/<uses-permission(?:-sdk-23)?\s+[^>]*android:name="([^"]+)"/g)) say("permission", m[1]);
