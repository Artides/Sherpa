// Whether this Mac can sign for the team of the release record (G5's local layer, 0147). Prints SHERPA-CHECK lines;
// the identity's certificate fingerprint binds the approval to this machine's key, never the key itself.
// Usage: node check-signing.mjs <automatic|manual> <team>
import { execFileSync } from "node:child_process";

const [signing, team] = process.argv.slice(2);
const say = (fact) => console.log(`SHERPA-CHECK ${JSON.stringify(fact)}`);
let out = "";
try {
  out = execFileSync("security", ["find-identity", "-v", "-p", "codesigning"], { encoding: "utf8" });
} catch (error) {
  say({ ok: false, message: `the keychain could not be read: ${error.message}` });
  process.exit(0);
}
const mine = out.split("\n").filter((l) => l.includes(`(${team})`) || (signing === "automatic" && /Apple Development|Apple Distribution/.test(l)));
if (mine.length === 0) say({ ok: false, message: `no code-signing identity for the team ${team} is in this Mac's keychain: sign in to Xcode with an account of the team, or install its certificate` });
for (const line of mine) {
  const m = /\)\s+([0-9A-F]{40})\s+"([^"]+)"/.exec(line);
  if (m) say({ ok: true, fingerprint: `sha1:${m[1]}`, value: m[2] });
}
