import { createInterface } from "node:readline";
import { stringify } from "yaml";
import * as api from "../core/api.js";
import { unifiedDiff } from "../core/backport/diff.js";
import { Cel, type Scope } from "../core/cel/cel.js";
import { render } from "../core/generate/template.js";
import { planTarget, walksOf } from "../core/generate/plan.js";
import { runScenarios } from "../core/interpreter/run.js";
import { mutantsOf } from "../core/interpreter/mutate.js";
import { SourceDocument } from "../core/ir/document.js";
import { linkFile } from "../core/ir/link.js";
import { apply } from "../core/ir/operations.js";
import { validateAgainst } from "../core/ir/validate.js";
import { engineMessage } from "../core/messages.js";
import { findLeaks } from "../core/model/redact.js";
import { tokensOf } from "../core/model/runner.js";
import { lintPacket } from "../core/packets/lint.js";
import { resolveSetting, settingOf } from "../core/settings.js";
import { canonicalJson, hashOf, sha256, type Obj } from "../core/util.js";
import { Workspace } from "../core/workspace.js";

/**
 * The probe (S7-R0-06): a hidden command that reads one JSON request per line on stdin and answers one JSON line each, so
 * the differential harness can call the engine's pure functions in both engines without a process per call. Deleted at the
 * cutover in both engines. A request is `{"id": …, "verb": "<verb>", …}`; an answer `{"id": …, "ok": true, "result": …}` or
 * `{"id": …, "ok": false, "error": "<engine text>"}`.
 */
const workspaces = new Map<string, Workspace>();
const ws = (root: string): Workspace => {
  if (!workspaces.has(root)) workspaces.set(root, Workspace.load(root));
  return workspaces.get(root)!;
};
const irOf = (root: string, id: string) => ws(root).file(id) ?? fail(`there is no IR ${id} in ${root}`);
/** CEL in the scope of an IR of a project (its types resolve), or with no project (scalars only). */
const celOf = (r: Obj): Cel => (r["root"] && r["ir"] ? new Cel(ws(r["root"]).resolver(irOf(r["root"], r["ir"]))) : new Cel(() => undefined));
function fail(message: string): never {
  throw new Error(message);
}

export const VERBS: Record<string, (r: Obj) => unknown> = {
  "yaml.parse": (r) => {
    const doc = new SourceDocument(r["file"] ?? "probe.yaml", r["text"]);
    return { data: doc.data, diagnostics: doc.syntax.map((d) => ({ ruleId: d.ruleId, message: d.message, range: d.range })) };
  },
  "yaml.stringify": (r) => stringify(r["value"], { lineWidth: 0, flowCollectionPadding: false }),
  "yaml.document.set": (r) => apply(r["text"], { kind: "set", by: "probe", set: [{ path: r["path"], value: r["value"] }] } as never),
  "yaml.document.delete": (r) => apply(r["text"], { kind: "set", by: "probe", set: [], remove: [r["path"]] } as never),
  "json.canonical": (r) => canonicalJson(r["value"]),
  hash: (r) => (r["text"] !== undefined ? sha256(r["text"]) : hashOf(r["value"])),
  "cel.check": (r) => celOf(r).check(r["expr"], r["scope"] as Scope),
  "cel.eval": (r) => celOf(r).evaluate(r["expr"], r["scope"] as Scope, r["values"] ?? {}),
  "schema.validate": (r) => validateAgainst(new SourceDocument(r["file"] ?? "probe.yaml", r["text"]), r["schema"]).map((d) => ({ ruleId: d.ruleId, message: d.message, range: d.range })),
  "ir.check": (r) => api.irCheck(r["root"]),
  link: (r) => linkFile(ws(r["root"]), irOf(r["root"], r["ir"])).map((d) => ({ ruleId: d.ruleId, message: d.message, file: d.file })),
  "interpreter.run": (r) => runScenarios(ws(r["root"]), irOf(r["root"], r["ir"])),
  walks: (r) => walksOf(ws(r["root"]), irOf(r["root"], r["ir"])),
  mutants: (r) => mutantsOf(irOf(r["root"], r["ir"])).map((m) => ({ id: m.id, path: m.path, change: m.change })),
  "template.render": (r) => render(r["source"], r["data"], r["name"]),
  "plan.units": (r) => planTarget(ws(r["root"]), r["target"]).units.map((u) => ({ id: u.id, kind: u.kind, path: u.path, writer: u.writer, test: u.test, key: u.key })),
  "diff.unified": (r) => unifiedDiff(r["path"], r["before"], r["after"], r["context"] ?? 3),
  "redact.leaks": (r) => findLeaks(r["texts"]),
  "packet.lint": (r) => lintPacket(r["text"], r["ids"] ?? []),
  "tokens.estimate": (r) => tokensOf(r["texts"]),
  "settings.resolve": (r) => {
    const w = ws(r["root"]);
    const pack = w.packs.get(r["target"]) ?? fail(`there is no pack for ${r["target"]}`);
    const def = settingOf(pack, r["field"]) ?? fail(`the pack ${r["target"]} declares no setting ${r["field"]}`);
    const found = resolveSetting(w, pack, def, {});
    return { value: found.value ?? null, source: found.source ?? null, ...(found.problem ? { problem: found.problem } : {}) };
  },
};

/** Answers one request line. */
export function answer(line: string): string {
  let id: unknown = null;
  try {
    const request = JSON.parse(line) as Obj;
    id = request["id"] ?? null;
    const verb = VERBS[request["verb"]];
    if (!verb) return JSON.stringify({ id, ok: false, error: `the probe has no verb ${String(request["verb"])}` });
    return JSON.stringify({ id, ok: true, result: verb(request) ?? null }, (_, v) => (typeof v === "bigint" ? Number(v) : v));
  } catch (error) {
    return JSON.stringify({ id, ok: false, error: engineMessage(error) });
  }
}

/** Reads requests until stdin closes. */
export async function probe(): Promise<number> {
  const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
  for await (const line of lines) if (line.trim() !== "") process.stdout.write(`${answer(line)}\n`);
  return 0;
}
