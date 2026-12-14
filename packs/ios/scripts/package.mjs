// The signed package of an iOS app (G5's package layer, 0147): a signed archive, exported with ExportOptions.plist into
// {work}/dist. Prints SHERPA-ARTIFACT with the .ipa's path; the engine hashes it.
// Usage: node package.mjs <generated root> <work> <Product>
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";

const [root, work, product] = process.argv.slice(2);
const archive = join(work, `${product}-signed.xcarchive`);
const dist = join(work, "dist");
const run = (args) => execFileSync("xcodebuild", args, { cwd: root, stdio: ["ignore", "inherit", "inherit"] });
run(["archive", "-project", `App/${product}.xcodeproj`, "-scheme", product, "-configuration", "Release", "-destination", "generic/platform=iOS", "-derivedDataPath", join(work, "derived-app"), "-archivePath", archive, "-allowProvisioningUpdates", "-quiet"]);
run(["-exportArchive", "-archivePath", archive, "-exportPath", dist, "-exportOptionsPlist", "App/ExportOptions.plist", "-allowProvisioningUpdates"]);
const ipa = existsSync(dist) ? readdirSync(dist).find((f) => f.endsWith(".ipa")) : undefined;
if (!ipa) {
  console.error(`no .ipa in ${dist}`);
  process.exit(1);
}
console.log(`SHERPA-ARTIFACT ${JSON.stringify({ path: join(dist, ipa), kind: "ipa" })}`);
