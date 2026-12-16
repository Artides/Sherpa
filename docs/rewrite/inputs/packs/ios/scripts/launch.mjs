// Installs and starts the debug app on a simulator, for a person to look at (sherpa run). Never part of a gate.
// Usage: node launch.mjs <derived data> <Product> <destination>
import { execFileSync } from "node:child_process";
import { join } from "node:path";

const [derived, product, destination] = process.argv.slice(2);
const name = /name=([^,]+)/.exec(destination ?? "")?.[1];
if (!name) {
  console.error(`the destination ${destination} names no simulator`);
  process.exit(2);
}
const app = join(derived, "Build", "Products", "Debug-iphonesimulator", `${product}.app`);
const id = execFileSync("plutil", ["-extract", "CFBundleIdentifier", "raw", join(app, "Info.plist")], { encoding: "utf8" }).trim();
try {
  execFileSync("xcrun", ["simctl", "boot", name], { stdio: "ignore" });
} catch {
  // Already booted.
}
execFileSync("xcrun", ["simctl", "install", name, app], { stdio: "inherit" });
execFileSync("xcrun", ["simctl", "launch", name, id], { stdio: "inherit" });
