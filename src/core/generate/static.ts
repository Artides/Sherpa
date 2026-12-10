import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { asArray, type Obj } from "../util.js";
import type { Pack } from "../workspace.js";
import { NOT_GENERATED, type Plan, type Unit } from "./plan.js";
import type { Problem } from "./adapter.js";
import { moduleOf } from "./view.js";

function yamlOf(pack: Pack, path: string): Obj {
  const full = join(pack.dir, path);
  return existsSync(full) ? ((parse(readFileSync(full, "utf8")) as Obj | null) ?? {}) : {};
}

export interface CodeRule {
  id: string;
  statement: string;
  pattern: string;
  units?: string[];
}

export function codeRules(pack: Pack): CodeRule[] {
  return asArray<CodeRule>(yamlOf(pack, join((pack.manifest["rules"] as string | undefined) ?? "rules", "code.yaml"))["rules"]);
}

export interface SkillItem {
  id: string;
  topic: string;
  statement: string;
  units?: string[];
}

export function skillItems(pack: Pack): SkillItem[] {
  return asArray<SkillItem>(yamlOf(pack, join((pack.manifest["skills"] as string | undefined) ?? "skills", "checklist.yaml"))["items"]);
}

/** The names a file declares public: what other files may rely on. */
export function publicNames(source: string): string[] {
  const names = new Set<string>();
  const declaration = /^[ \t]*(?:@[\w.]+(?:\([^)\n]*\))?\s+)*public\s+(?:private\(set\)\s+|static\s+|final\s+|nonisolated\s+|indirect\s+)*(func|var|let|struct|class|enum|protocol|typealias|init|actor|extension|case)\b\s*([A-Za-z_`][\w`]*)?/gm;
  for (const m of source.matchAll(declaration)) names.add(m[1] === "init" ? "init" : `${m[1] === "let" ? "var" : m[1]} ${(m[2] ?? "").replace(/`/g, "")}`);
  return [...names];
}

function lineOf(source: string, index: number): number {
  return source.slice(0, index).split("\n").length;
}

/**
 * What a program can say about a file a model wrote without building it: it is no longer the stub,
 * it follows the pack's code rules, imports only what its kind may, declares nothing public
 * that the stub does not, and marks the place of every IR element it implements.
 */
export function staticProblems(plan: Plan, unit: Unit, content: string): Problem[] {
  const problems: Problem[] = [];
  const add = (message: string, line?: number): void => void problems.push({ file: unit.path, ...(line ? { line } : {}), message });
  if (content.includes(NOT_GENERATED)) add("the file is still the stub: nothing was generated");
  if (!content.startsWith(`${unit.header}\n`) && !content.split("\n").slice(0, 2).includes(unit.header)) add(`the file does not start with its header "${unit.header}"`);

  for (const rule of codeRules(plan.pack)) {
    if (rule.units && !rule.units.includes(unit.kind)) continue;
    const m = new RegExp(rule.pattern, "m").exec(content.replace(NOT_GENERATED, ""));
    if (m) add(`${rule.id}: ${rule.statement} Found: ${m[0].trim().slice(0, 80)}`, lineOf(content, m.index));
  }

  const allowed = new Set<string>(asArray<string>((yamlOf(plan.pack, (plan.pack.manifest["architecture"] as string | undefined) ?? "architecture.yaml")["imports"] as Obj | undefined)?.[unit.kind]));
  const file = plan.files.find((f) => f.id === unit.ir);
  for (const r of asArray<Obj>(file?.data["requires"])) allowed.add(moduleOf(r["ir"]));
  for (const m of content.matchAll(/^[ \t]*(?:@\w+[ \t]+)?import[ \t]+(?:(?:struct|class|enum|protocol|typealias|func|let|var)[ \t]+)?([\w.]+)/gm)) {
    if (!allowed.has(m[1]!.split(".")[0]!)) add(`architecture: a ${unit.kind} unit may not import ${m[1]}; allowed: ${[...allowed].join(", ") || "nothing"}`, lineOf(content, m.index));
  }

  const declared = new Set(publicNames(unit.content));
  for (const name of publicNames(content)) if (!declared.has(name)) add(`origin: the public declaration "${name}" is not in the stub, so it has no origin in the IR; make it private or remove it`);
  for (const name of declared) if (!publicNames(content).includes(name)) add(`contract: the public declaration "${name}" of the stub is missing`);

  for (const id of unit.trace ?? []) {
    const count = [...content.matchAll(new RegExp(`//\\s*sherpa:${id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![\\w-])`, "g"))].length;
    if (count !== 1) add(`trace: the comment "// sherpa:${id}" must mark the code of the IR element ${id} exactly once; it appears ${count} time(s)`);
  }
  return problems;
}

/** The parts of a file between its `// sherpa:<id>` marks, by ID: what a change of one element may touch. */
export function regionsOf(content: string): Map<string, string> {
  const regions = new Map<string, string>();
  const marks = [...content.matchAll(/^[ \t]*\/\/\s*sherpa:([\w.-]+)[ \t]*$/gm)];
  marks.forEach((m, i) => regions.set(m[1]!, content.slice(m.index, marks[i + 1]?.index ?? content.length)));
  return regions;
}
