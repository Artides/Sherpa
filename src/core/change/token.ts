import { writeText } from "../store.js";
import { tempFolder } from "../random.js";
import { cpSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Refused } from "../refused.js";
import { planTarget } from "../generate/plan.js";
import { bodyOf, headerMark } from "../generate/write.js";
import { asArray, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { filesOfDiff } from "../backport/change.js";

/**
 * The token rung of the ladder (5.1, M13, 0112): an edit of generated code that is the value of an L2 token. Found by program
 * alone: every edited file is a unit the pack writes from the motion tokens, each block of the template's
 * `{{#each motion.transitions}}` is read back from the edited lines, and the edit is a token edit only when the template,
 * rendered with the token file so changed, gives the edited bytes exactly. No model reads anything.
 */

export interface TokenEdit {
  file: string;
  edits: { token: string; before: Obj; after: Obj }[];
  before: string;
  after: string;
}

export type TokenAnswer = { ok: true; edit: TokenEdit } | { ok: false; why: string };

const escape = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** A line of the template as a pattern: its placeholders become groups, in order. */
function patternOf(line: string): { re: RegExp; names: string[] } {
  const names: string[] = [];
  const parts = line.split(/\{\{(\w+)\}\}/);
  const source = parts.map((part, i) => (i % 2 === 1 ? (names.push(part), "(.*?)") : escape(part))).join("");
  return { re: new RegExp(`^${source}$`), names };
}

/** The values each block of the template takes in a file, by placeholder. */
function blocksIn(template: string, text: string): Obj[] {
  const block = /\{\{#each motion\.transitions\}\}\n([\s\S]*?)\{\{\/each\}\}/.exec(template)?.[1];
  if (!block) return [];
  const patterns = block.split("\n").filter((l) => l.trim() !== "").map(patternOf);
  const lines = text.split("\n");
  const found: Obj[] = [];
  for (let i = 0; i + patterns.length <= lines.length; i++) {
    const values: Obj = {};
    const fits = patterns.every((p, k) => {
      const m = p.re.exec(lines[i + k]!);
      if (!m) return false;
      return p.names.every((name, g) => {
        if (name in values && values[name] !== m[g + 1]) return false;
        values[name] = m[g + 1];
        return true;
      });
    });
    if (fits) found.push(values);
  }
  return found;
}

const num = (v: unknown): number | undefined => (v === undefined || v === "" || Number.isNaN(Number(v)) ? undefined : Number(v));

/** A duration in the unit the token file already uses. */
function duration(ms: number, old: Obj | undefined): Obj {
  return old?.["unit"] === "s" ? { value: ms / 1000, unit: "s" } : { value: ms, unit: "ms" };
}

function nodeAt(tree: Obj, path: string): Obj | undefined {
  return path.split(".").reduce<Obj | undefined>((at, key) => (at && typeof at === "object" ? (at[key] as Obj | undefined) : undefined), tree);
}

/** Whether a diff of a target's generated code is a token edit, and if so the token file it means. */
export function tokenEdit(root: string, target: string, diff: string): TokenAnswer {
  const ws = Workspace.load(root);
  const pack = ws.packs.get(target);
  if (!pack) return { ok: false, why: `there is no pack for ${target}` };
  const lowering = ((pack.manifest["lowering"] ?? {}) as Record<string, Obj>)["motion.tokens"];
  const input = asArray<Obj>(ws.profiles.get("motion")?.manifest["inputs"]).find((i) => i["id"] === "tokens");
  if (!lowering?.["template"] || !input) return { ok: false, why: "the project writes no token into code" };
  const plan = planTarget(ws, target);
  const files = filesOfDiff(diff, plan.root);
  const units = files.map((path) => plan.units.find((u) => u.path === path));
  if (files.length === 0 || units.some((u) => !u || !u.id.endsWith("/lowering-motion-tokens"))) return { ok: false, why: "the edit is not only in files the tokens are written to" };
  const template = readFileSync(join(pack.dir, lowering["template"]), "utf8");
  const path = join(root, input["path"]);
  const before = readFileSync(path, "utf8");
  const tree = JSON.parse(before) as Obj;
  const edits: TokenEdit["edits"] = [];
  for (const unit of units) {
    const text = readFileSync(join(root, plan.root, unit!.path), "utf8");
    for (const values of blocksIn(template, text)) {
      const token = String(values["token"] ?? "");
      const node = nodeAt(tree, token);
      if (!node || !("$value" in node)) return { ok: false, why: `the edited file names a token, ${token}, that the token file does not hold` };
      const old = node["$value"] as Obj;
      const ms = num(values["durationMs"]) ?? (num(values["durationSeconds"]) !== undefined ? Math.round(num(values["durationSeconds"])! * 1000 * 1000) / 1000 : undefined);
      const delay = num(values["delayMs"]) ?? (num(values["delaySeconds"]) !== undefined ? Math.round(num(values["delaySeconds"])! * 1000 * 1000) / 1000 : undefined);
      const bezier = ["x1", "y1", "x2", "y2"].map((k) => num(values[k]));
      const next: Obj = { ...old };
      if (ms !== undefined) next["duration"] = duration(ms, old["duration"] as Obj | undefined);
      if (delay !== undefined) next["delay"] = duration(delay, old["delay"] as Obj | undefined);
      if (bezier.every((b) => b !== undefined)) next["timingFunction"] = bezier;
      const changed = Object.keys(next).filter((k) => JSON.stringify(next[k]) !== JSON.stringify(old[k]));
      if (changed.length === 0) continue;
      edits.push({ token, before: Object.fromEntries(changed.map((k) => [k, old[k]])), after: Object.fromEntries(changed.map((k) => [k, next[k]])) });
      node["$value"] = next;
    }
  }
  if (edits.length === 0) return { ok: false, why: "no value of a token changed in the edited lines" };
  const after = `${JSON.stringify(tree, null, 2)}\n`;
  // The proof: the template rendered with the new token file gives the person's bytes, on every edited file. It is made in a
  // copy of the project's specification: the project's token file is never written to prove it (S1-13, C-12).
  const proof = tempFolder(join(tmpdir(), "sherpa-token-"));
  try {
    cpSync(root, proof, { recursive: true, filter: (from) => !PROOF_SKIP.test(from.slice(root.length)) });
    writeText(join(proof, input["path"] as string), after);
    const again = planTarget(Workspace.load(proof), target);
    const mark = headerMark(again);
    for (const unit of units) {
      const rendered = again.units.find((u) => u.path === unit!.path)!.content;
      const onDisk = readFileSync(join(root, again.root, unit!.path), "utf8");
      if (bodyOf(rendered, mark) !== bodyOf(onDisk, mark)) return { ok: false, why: `rendered with the new token values, ${unit!.path} is not what the person wrote: the edit is more than a token's value` };
    }
  } finally {
    rmSync(proof, { recursive: true, force: true });
  }
  return { ok: true, edit: { file: input["path"] as string, edits, before, after } };
}

/** What the proof does not need: code, builds, history. */
const PROOF_SKIP = /^\/(\.git|generated|native|build|DerivedData)(\/|$)|^\/\.sherpa\/(runs|cache|changes)(\/|$)/;

/**
 * The token file a Result writes (S1-13, C-12): each token's values the person changed, applied to the file as it is now, so
 * another token changed meanwhile stays. A value that is no longer what the flow started from is refused (`token/changed`).
 */
export function applyTokenEdits(root: string, edit: TokenEdit): void {
  const path = join(root, edit.file);
  const tree = JSON.parse(readFileSync(path, "utf8")) as Obj;
  for (const e of edit.edits) {
    const node = nodeAt(tree, e.token);
    const value = node?.["$value"] as Obj | undefined;
    if (!value) throw new Refused("token/changed", `the token ${e.token} is no longer in ${edit.file}: start the flow again`);
    for (const [key, was] of Object.entries(e.before)) {
      if (JSON.stringify(value[key]) !== JSON.stringify(was)) throw new Refused("token/changed", `the token ${e.token} changed in ${edit.file} since the flow started (its ${key} is not what it was): start the flow again`);
    }
    Object.assign(value, e.after);
  }
  writeText(path, `${JSON.stringify(tree, null, 2)}\n`);
}
