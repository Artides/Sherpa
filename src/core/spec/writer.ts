import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { hasErrors, type Diagnostic } from "../diagnostics.js";
import { findApproval } from "../gates/approvals.js";
import { checkWorkspace } from "../ir/checks.js";
import { writeLinks } from "../ir/link-write.js";
import { ENGINE_ROOT } from "../ir/validate.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { Paths, writeText } from "../store.js";
import { rulesFor, Workspace } from "../workspace.js";
import { loadBrief } from "./brief.js";
import { loadLogs } from "./decisions.js";

const FILES_SCHEMA = {
  type: "object",
  required: ["files"],
  properties: {
    files: {
      type: "array",
      items: {
        type: "object",
        required: ["name", "yaml"],
        properties: {
          name: { type: "string", description: "The file name, such as notes.feature.yaml. No folders." },
          yaml: { type: "string", description: "The complete YAML text of the file." },
        },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

const NAME = /^[a-z][a-z0-9-]*(\.[a-z0-9-]+)*\.(domain|feature|port|composition)\.yaml$/;
const SCHEMAS = ["common", "domain", "feature", "port", "composition"];

export interface WriteResult {
  ok: boolean;
  attempts: number;
  files: string[];
  diagnostics: Diagnostic[];
}

function isFrozen(path: string): boolean {
  if (!existsSync(path)) return false;
  try {
    return (parse(readFileSync(path, "utf8")) as { status?: string } | null)?.status === "frozen";
  } catch {
    return false;
  }
}

/**
 * Generates the IR files of a brief in a fresh context: the approved brief, its decision log, the
 * spec-side rules and the schemas, and nothing of the conversation behind them. Each attempt is checked
 * by the deterministic layer; what it refuses goes back to the writer, up to `attempts` times.
 */
export async function writeIr(runner: ModelRunner, root: string, briefId: string, attempts: number): Promise<WriteResult> {
  const brief = loadBrief(root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  if (brief.diagnostics.length > 0 || !findApproval(root, "G1", briefId, brief.hash)) throw new Error(`the brief ${briefId} has not passed G1; the IR is written only from an approved brief`);
  const paths = new Paths(root);
  const before = Workspace.load(root);
  const logs = loadLogs(root).filter((log) => log.brief === briefId);
  const rules = before.rules.filter((r) => r.side === "spec");
  const schemas = SCHEMAS.map((name) => quoted(`schemas/ir/${name}.schema.json`, readFileSync(join(ENGINE_ROOT, "schemas", "ir", `${name}.schema.json`), "utf8"))).join("\n\n");
  const profiles = [...before.profiles.values()].map((p) => quoted(`profile ${p.id} ${p.version}`, readFileSync(join(p.dir, "profile.yaml"), "utf8"))).join("\n\n");
  const system = [
    { text: `${prompt("ir-writer")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}\n\nThe schemas:\n\n${schemas}\n\nThe profiles an IR may use:\n\n${profiles || "none"}`, cache: true },
    { text: `The team's rules for specifications:\n\n${quoted("rules", rules.map((r) => `${r.id}${r.mandatory ? " (mandatory)" : ""}: ${r.statement}`).join("\n") || "none")}`, cache: true },
  ];
  const sources =
    `The approved brief:\n\n${quoted(brief.loaded.source.file, brief.loaded.source.text)}\n\n` +
    `The decision log:\n\n${logs.map((log) => quoted(log.loaded.source.file, log.loaded.source.text)).join("\n\n") || "none"}`;

  let feedback = "";
  let written: string[] = [];
  let diagnostics: Diagnostic[] = [];
  for (let attempt = 1; attempt <= attempts; attempt++) {
    const result = await runner.call<{ files: { name: string; yaml: string }[] }>({
      role: "irWriter",
      label: `ir.write:${briefId}:${attempt}`,
      system,
      messages: [{ role: "user", content: sources + feedback }],
      output: { schema: FILES_SCHEMA },
    });
    diagnostics = [];
    const refuse = (name: string, ruleId: string, message: string) => diagnostics.push({ file: name, range: { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } }, severity: "error", ruleId, message });
    const now: string[] = [];
    for (const file of result.output.files) {
      const target = join(paths.dir, "ir", file.name);
      // The path allowlist of the writer: IR files directly under .sherpa/ir, and never a frozen one.
      if (!NAME.test(file.name)) refuse(file.name, "writer/path", `${file.name} is not the name of an IR file; the writer writes only <id>.<kind>.yaml under .sherpa/ir`);
      else if (isFrozen(target)) refuse(file.name, "writer/frozen", `${file.name} is frozen; a change needs a new version`);
      else {
        writeText(target, file.yaml.endsWith("\n") ? file.yaml : `${file.yaml}\n`);
        now.push(target);
      }
    }
    for (const stale of written.filter((p) => !now.includes(p))) rmSync(stale, { force: true });
    written = now;
    if (result.output.files.length === 0) refuse(".sherpa/ir", "writer/empty", "the writer returned no file");
    if (diagnostics.length === 0) {
      writeLinks(root);
      const ws = Workspace.load(root);
      const own = new Set(written.map((p) => ws.rel(p)));
      diagnostics = checkWorkspace(ws).filter((d) => own.has(d.file) && d.severity === "error");
    }
    if (!hasErrors(diagnostics)) return { ok: true, attempts: attempt, files: written.map((p) => p.slice(root.length + 1)), diagnostics };
    feedback = `\n\nThe checks refused your attempt ${attempt}:\n\n${quoted("checks", diagnostics.map((d) => `${d.file}:${d.range.start.line + 1} ${d.ruleId}: ${d.message}`).join("\n"))}`;
  }
  return { ok: false, attempts, files: written.map((p) => p.slice(root.length + 1)), diagnostics };
}

export { rulesFor };
