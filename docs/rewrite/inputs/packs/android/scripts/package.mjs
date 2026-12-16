// The signed package of an Android app (G5's package layer, 0147): the release bundle, signed with the upload key with
// jarsigner, into {work}/dist. Passwords come in the environment, never in an argument. Prints SHERPA-ARTIFACT.
// Usage: node package.mjs <app build> <work> <keystore> <alias>
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const [app, work, keystore, alias] = process.argv.slice(2);
const bundle = join(app, "build", "outputs", "bundle", "release", "app-release.aab");
if (!existsSync(bundle)) {
  console.error(`there is no release bundle at ${bundle}: G4 builds it`);
  process.exit(1);
}
const dist = join(work, "dist");
mkdirSync(dist, { recursive: true });
const signed = join(dist, "app-release.aab");
copyFileSync(bundle, signed);
execFileSync("jarsigner", ["-keystore", keystore, "-storepass:env", "SHERPA_STORE_PASSWORD", "-keypass:env", "SHERPA_KEY_PASSWORD", signed, alias], { stdio: "inherit" });
console.log(`SHERPA-ARTIFACT ${JSON.stringify({ path: signed, kind: "aab" })}`);
