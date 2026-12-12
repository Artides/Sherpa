import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import type { Reading } from "../generate/adapter.js";
import { linesWith } from "../generate/adapter.js";
import { namesOf, pascal } from "../generate/view.js";
import { asArray, hashOf, sha256, type Obj } from "../util.js";
import type { IrFile, Pack } from "../workspace.js";

/** A problem with the bodies of a feature's neutral hooks, found by reading them (M14, 0101). */
export interface HookProblem {
  file: string;
  rule: string;
  message: string;
  line?: number;
}

/** The folder of the bodies of an IR's neutral hooks on a target, from the project root; none when the pack has no hooks. */
export function hooksDir(pack: Pack, file: IrFile): string | undefined {
  const spec = pack.manifest["hooks"] as Obj | undefined;
  if (!spec || file.kind !== "feature") return undefined;
  const names = namesOf(file.id) as Record<string, string>;
  return (spec["dir"] as string).replace(/\{(\w+)\}/g, (whole, key: string) => (key === "target" ? pack.target : (names[key] ?? whole)));
}

/** The files people put in the hooks folder of an IR, without what tools leave there. */
export function hookBodies(root: string, pack: Pack, file: IrFile): { path: string; text: string }[] {
  const dir = hooksDir(pack, file);
  if (!dir || !existsSync(join(root, dir))) return [];
  const out: { path: string; text: string }[] = [];
  const walk = (at: string): void => {
    for (const name of readdirSync(at).sort()) {
      if (name.startsWith(".") || name === "build") continue;
      const full = join(at, name);
      if (statSync(full).isDirectory()) walk(full);
      else out.push({ path: relative(root, full), text: readFileSync(full, "utf8") });
    }
  };
  walk(join(root, dir));
  return out;
}

/** What the code hash of G3 is bound to besides the generated files: the bodies of the hooks, when there are some. */
export function hooksHash(root: string, pack: Pack | undefined, file: IrFile): string | undefined {
  const bodies = pack ? hookBodies(root, pack, file) : [];
  return bodies.length > 0 ? hashOf(bodies.map((b) => [b.path, sha256(b.text)])) : undefined;
}

/**
 * The bodies, read: each is a source file named after a hook the IR declares (`hook/undeclared` otherwise); it imports
 * only what the pack allows (`hook/import`); it does not reach the state holder (`hook/state`).
 */
export function hookProblems(root: string, pack: Pack, file: IrFile, reading: Reading): HookProblem[] {
  const spec = pack.manifest["hooks"] as Obj | undefined;
  if (!spec) return [];
  const names = namesOf(file.id) as Record<string, string>;
  const fill = (text: string): string => text.replace(/\{(\w+)\}/g, (whole, key: string) => (names[key] ?? whole).replace(/\./g, "\\."));
  const allowed = new RegExp(`^(?:${asArray<string>(spec["imports"]).map(fill).join("|")})$`);
  const holders = asArray<string>(spec["stateHolder"]).map((p) => new RegExp(fill(p)));
  const declared = new Map(asArray<Obj>(file.data["hooks"]).map((h) => [pascal(h["id"]), h["id"] as string]));
  const importLine = reading.import ? new RegExp(reading.import.source, "gm") : undefined;
  const problems: HookProblem[] = [];
  for (const body of hookBodies(root, pack, file)) {
    const base = body.path.split("/").at(-1)!.replace(/\.[^.]+$/, "");
    if (!reading.sources.test(body.path) || !declared.has(base)) {
      problems.push({ file: body.path, rule: "hook/undeclared", message: `${body.path} is the body of no hook ${file.id} declares; a hook is declared in the IR first (${[...declared.values()].join(", ") || "it declares none"})` });
      continue;
    }
    const lines = body.text.split("\n");
    for (const m of importLine ? body.text.matchAll(importLine) : []) {
      const module = m.groups?.["module"] ?? "";
      if (!allowed.test(module)) problems.push({ file: body.path, rule: "hook/import", message: `the hook ${declared.get(base)} imports ${module}, which is not on the allowlist of the pack ${pack.target} for hooks`, line: body.text.slice(0, m.index).split("\n").length });
    }
    lines.forEach((line, i) => {
      if (/^\s*(\/\/|\*|\/\*)/.test(line)) return;
      const hit = holders.map((p) => p.exec(line)).find(Boolean);
      if (hit) problems.push({ file: body.path, rule: "hook/state", message: `the hook ${declared.get(base)} reaches the state of the screen (${hit[0]}); a neutral hook gets only its context`, line: i + 1 });
    });
  }
  return problems;
}

/** The observation lines of a test run, by suite, scenario and step: what the state holder showed and what the view showed. */
export function observationsOf(output: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const [marker, kind] of [["SHERPA-OBSERVED ", "state"], ["SHERPA-VIEW ", "view"]] as const) {
    for (const line of linesWith(output, marker)) {
      try {
        const o = JSON.parse(line) as Obj;
        out.set(`${kind} ${o["suite"]} ${o["scenario"]} step ${o["step"]}`, JSON.stringify(kind === "state" ? o["observed"] : o["tree"]));
      } catch {
        // Not JSON: nothing to compare.
      }
    }
  }
  return out;
}

/** Where the run with the bodies observed something else than the run with the defaults. */
export function observationDifferences(withDefaults: Map<string, string>, withBodies: Map<string, string>): string[] {
  const keys = [...new Set([...withDefaults.keys(), ...withBodies.keys()])].sort();
  return keys.flatMap((key) => {
    const a = withDefaults.get(key);
    const b = withBodies.get(key);
    if (a === b) return [];
    if (a === undefined || b === undefined) return [`${key}: observed ${a === undefined ? "only with the bodies" : "only with the defaults"}`];
    return [`${key}: ${describe(key, a, b)}`];
  });
}

function describe(key: string, a: string, b: string): string {
  if (!key.startsWith("view ")) return `with the defaults ${a}, with the bodies ${b}`;
  const ids = (text: string) => (JSON.parse(text) as Obj[]).map((e) => `${e["id"]}${e["item"] !== undefined ? `[${e["item"]}]` : ""}`);
  const x = ids(a);
  const y = ids(b);
  const gone = x.filter((id) => !y.includes(id));
  const added = y.filter((id) => !x.includes(id));
  if (gone.length + added.length > 0) return `with the bodies ${[...gone.map((g) => `${g} is gone`), ...added.map((n) => `${n} appears`)].join(", ")}`;
  return `with the bodies the tree reads ${b} and with the defaults ${a}`;
}
