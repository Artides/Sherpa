// Installs and starts the debug app on a running emulator or device, for a person to look at. Never part of a gate.
// Usage: node launch.mjs <sdk> <debug apk>
import { execFileSync } from "node:child_process";
import { join } from "node:path";

const [sdk, apk] = process.argv.slice(2);
const adb = join(sdk, "platform-tools", "adb");
execFileSync(adb, ["install", "-r", apk], { stdio: "inherit" });
const badging = execFileSync(join(sdk, "build-tools", execFileSync("ls", [join(sdk, "build-tools")], { encoding: "utf8" }).trim().split("\n").at(-1), "aapt"), ["dump", "badging", apk], { encoding: "utf8" });
const id = /package: name='([^']+)'/.exec(badging)?.[1];
execFileSync(adb, ["shell", "monkey", "-p", id, "-c", "android.intent.category.LAUNCHER", "1"], { stdio: "inherit" });
