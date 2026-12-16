// Whether this machine holds the upload key the store knows (G5's local layer, 0147). The password comes in the
// environment (SHERPA_STORE_PASSWORD), never in an argument. Prints SHERPA-CHECK with the certificate's SHA-256, which the
// engine compares with the record's uploadCert, and its expiry.
// Usage: node check-keystore.mjs <keystore> <alias>
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";

const [keystore, alias] = process.argv.slice(2);
const say = (fact) => console.log(`SHERPA-CHECK ${JSON.stringify(fact)}`);
if (!keystore || !existsSync(keystore)) {
  say({ ok: false, message: `there is no keystore at ${keystore}` });
  process.exit(0);
}
let out = "";
try {
  out = execFileSync("keytool", ["-list", "-v", "-keystore", keystore, "-alias", alias, "-storepass:env", "SHERPA_STORE_PASSWORD"], { encoding: "utf8" });
} catch (error) {
  say({ ok: false, message: `keytool could not read the key ${alias}: ${String(error.stderr ?? error.message).trim().split("\n")[0]}` });
  process.exit(0);
}
const sha = /SHA256:\s*([0-9A-F:]+)/.exec(out)?.[1]?.replaceAll(":", "").toLowerCase();
const until = /until:\s*(.+)$/m.exec(out)?.[1];
const expires = until ? new Date(until).toISOString().slice(0, 10) : undefined;
if (!sha) say({ ok: false, message: `keytool printed no SHA-256 for ${alias}` });
else say({ ok: true, value: `sha256:${sha}`, fingerprint: `sha256:${sha}`, ...(expires ? { expires } : {}) });
