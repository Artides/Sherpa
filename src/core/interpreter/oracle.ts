import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { Paths, writeText } from "../store.js";
import type { Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { buildVectors } from "./vectors.js";
import { ORACLE_VERSION, buildWalks } from "./walks.js";

/**
 * The stored oracles of a frozen IR: `vectors.json`, and for a feature `walks.json`. Written at freeze and by the
 * two rewrite commands, read afterwards and never recomputed on their own: a change of the interpreter does not
 * change approved files. At the entry of G3 and G4 they are checked against the engine.
 */
export type OracleKind = "vectors" | "walks";

export interface OracleProblem {
  file: string;
  rule: "oracle/edited" | "oracle/version";
  message: string;
}

const text = (value: unknown): string => `${JSON.stringify(value, null, 2)}\n`;

/** The oracles the engine computes now for a file, as the bytes it would store. */
export function computeOracles(ws: Workspace, file: IrFile): Partial<Record<OracleKind, string>> {
  return { vectors: text(buildVectors(ws, file)), ...(file.kind === "feature" ? { walks: text(buildWalks(ws, file)) } : {}) };
}

export function oraclePath(root: string, file: IrFile, kind: OracleKind): string {
  return join(new Paths(root).tests(file.id, file.version), `${kind}.json`);
}

function kindsOf(file: IrFile): OracleKind[] {
  return file.kind === "feature" ? ["vectors", "walks"] : ["vectors"];
}

/**
 * The problems of the stored oracles of a frozen file. Same oracle version as the engine: the files are computed
 * again and must be byte for byte the stored ones (`oracle/edited`). Another version, or none: nothing is computed
 * and nothing changes; the rewrite command is named (`oracle/version`).
 */
export function oracleProblems(ws: Workspace, file: IrFile): OracleProblem[] {
  const problems: OracleProblem[] = [];
  let computed: Partial<Record<OracleKind, string>> | undefined;
  for (const kind of kindsOf(file)) {
    const path = oraclePath(ws.root, file, kind);
    const rel = ws.rel(path);
    const command = `sherpa ${kind} write ${file.id}`;
    if (!existsSync(path)) {
      problems.push({ file: rel, rule: "oracle/version", message: `${file.id} ${file.version} has no ${kind}.json: it was frozen before the engine wrote one. Run "${command}", which writes it and reopens G3` });
      continue;
    }
    const stored = readFileSync(path, "utf8");
    let version: unknown;
    try {
      version = (JSON.parse(stored) as Obj)["oracle"];
    } catch {
      problems.push({ file: rel, rule: "oracle/edited", message: `${kind}.json of ${file.id} ${file.version} is not valid JSON: it is not what the engine wrote` });
      continue;
    }
    if (version !== ORACLE_VERSION) {
      problems.push({ file: rel, rule: "oracle/version", message: `${kind}.json of ${file.id} ${file.version} was computed by oracle ${version ?? "with no version"}, and the engine's is ${ORACLE_VERSION}. The file is left as it is; run "${command}", which rewrites it, shows what changes and reopens G3` });
      continue;
    }
    computed ??= computeOracles(ws, file);
    if (computed[kind] !== stored) problems.push({ file: rel, rule: "oracle/edited", message: `${kind}.json of ${file.id} ${file.version} is not what oracle ${ORACLE_VERSION} computes from the frozen IR: a stored oracle is never edited by hand. Run "${command}" to write it again` });
  }
  return problems;
}

export interface OracleRewrite {
  ir: string;
  version: string;
  kind: OracleKind;
  file: string;
  /** Whether the bytes changed. */
  changed: boolean;
  /** The scenarios, walks or machine pairs whose records changed, added or removed. */
  records: string[];
}

function recordsOf(stored: string | undefined): Map<string, string> {
  const out = new Map<string, string>();
  if (!stored) return out;
  let data: Obj;
  try {
    data = JSON.parse(stored) as Obj;
  } catch {
    return out;
  }
  for (const s of (data["scenarios"] ?? []) as Obj[]) out.set(`scenario ${s["id"]}`, JSON.stringify(s["records"]));
  for (const w of (data["walks"] ?? []) as Obj[]) out.set(`walk ${w["id"]}`, JSON.stringify(w));
  for (const m of (data["machines"] ?? []) as Obj[]) out.set(`${m["machine"]} ${m["state"]} ${m["event"]}`, JSON.stringify(m["outcomes"]));
  for (const key of ["invariants", "cases", "samples"]) if (data[key] !== undefined) out.set(key, JSON.stringify(data[key]));
  return out;
}

/**
 * Rewrites one stored oracle of a frozen IR with the engine's oracle version: an explicit event. The test files
 * of the generated trees change with it at the next `generate`, and so does the code hash: G3 opens again.
 */
export function rewriteOracle(ws: Workspace, irId: string, kind: OracleKind): OracleRewrite {
  const file = ws.file(irId);
  if (!file) throw new Error(`there is no IR ${irId}`);
  if (file.data["status"] !== "frozen") throw new Error(`${irId} ${file.version} is a draft; its oracles are written when it is frozen`);
  if (!kindsOf(file).includes(kind)) throw new Error(`${irId} is a ${file.kind}: only a feature has walks`);
  const path = oraclePath(ws.root, file, kind);
  const before = existsSync(path) ? readFileSync(path, "utf8") : undefined;
  const after = computeOracles(ws, file)[kind]!;
  const old = recordsOf(before);
  const now = recordsOf(after);
  const records = [...new Set([...old.keys(), ...now.keys()])].filter((k) => old.get(k) !== now.get(k)).sort();
  if (before !== after) writeText(path, after);
  return { ir: irId, version: file.version, kind, file: ws.rel(path), changed: before !== after, records };
}
