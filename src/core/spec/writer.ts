import { existsSync, readFileSync, rmSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { hasErrors, type Diagnostic } from "../diagnostics.js";
import { briefConfirmed } from "../gates/confirmations.js";
import { checkWorkspace } from "../ir/checks.js";
import { writeLinks } from "../ir/link-write.js";
import { record } from "../ir/operations.js";
import { ENGINE_ROOT } from "../ir/validate.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import { conventionsHash, conventionsText } from "./conventions.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { Paths, writeText } from "../store.js";
import { rulesFor, Workspace } from "../workspace.js";
import { loadBrief, type Brief } from "./brief.js";
import { authorsText, loadLogs } from "./decisions.js";
import { repairDraft } from "./reviser.js";
import { refuseHandContext } from "../hand/record.js";
import { clockNow } from "../clock.js";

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
          name: { type: "string", description: "The file name, such as notes.feature.yaml; for a catalog of texts, strings/<name>.csv." },
          yaml: { type: "string", description: "The complete text of the file: YAML for an IR file, CSV for a catalog." },
        },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

const NAME = /^[a-z][a-z0-9-]*(\.[a-z0-9-]+)*\.(domain|feature|port|composition)\.yaml$/;
/** A catalog of texts is the one asset the writer may write: its keys are the IR's, and nobody else knows them yet. */
const CATALOG = /^strings\/[a-z][a-z0-9-]*\.csv$/;
const SCHEMAS = ["common", "domain", "feature", "port", "composition"];

/** The asset files the project already has, which an IR binds by path: catalogs of texts and design tokens. */
function assetFiles(root: string): string {
  const found: string[] = [];
  for (const folder of ["strings", "tokens"]) {
    const dir = join(root, ".sherpa", folder);
    if (!existsSync(dir)) continue;
    for (const name of readdirSync(dir).sort()) found.push(quoted(`.sherpa/${folder}/${name}`, readFileSync(join(dir, name), "utf8")));
  }
  return found.join("\n\n");
}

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

/** What the IR writer reads, for a whole app or a new feature of one (0172): its prompt, the schemas, the profiles and the rules; then the approved brief, its log, the conventions and the assets. */
export function writerContext(root: string, brief: Brief): { system: { text: string; cache: boolean }[]; sources: string } {
  const before = Workspace.load(root);
  const logs = loadLogs(root).filter((log) => log.brief === brief.id);
  const rules = before.rules.filter((r) => r.side === "spec");
  const schemas = SCHEMAS.map((name) => quoted(`schemas/ir/${name}.schema.json`, readFileSync(join(ENGINE_ROOT, "schemas", "ir", `${name}.schema.json`), "utf8"))).join("\n\n");
  const profiles = [...before.profiles.values()].map((p) => quoted(`profile ${p.id} ${p.version}`, readFileSync(join(p.dir, "profile.yaml"), "utf8"))).join("\n\n");
  const system = [
    { text: `${prompt("ir-writer")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}\n\nThe schemas:\n\n${schemas}\n\nThe profiles an IR may use:\n\n${profiles || "none"}`, cache: true },
    { text: `The team's rules for specifications:\n\n${quoted("rules", rules.map((r) => `${r.id}${r.mandatory ? " (mandatory)" : ""}: ${r.statement}`).join("\n") || "none")}`, cache: true },
  ];
  const sources =
    `The approved brief:\n\n${quoted(brief.loaded.source.file, brief.loaded.source.text)}\n\n` +
    `The decision log:\n\n${logs.map((log) => quoted(log.loaded.source.file, authorsText(log))).join("\n\n") || "none"}\n\n` +
    `The team's conventions:\n\n${conventionsText(root) !== undefined ? quoted(".sherpa/conventions.yaml", conventionsText(root)!) : "none"}\n\n` +
    `The asset files the project has:\n\n${assetFiles(root) || "none"}`;

  return { system, sources };
}

/**
 * Generates the IR files of a brief in a fresh context: the approved brief, its decision log, the
 * spec-side rules and the schemas, and nothing of the conversation behind them. Each attempt is checked
 * by the deterministic layer; what it refuses goes back to the writer, up to `attempts` times.
 */
export async function writeIr(runner: ModelRunner, root: string, briefId: string, attempts: number, options: { now?: Date } = {}): Promise<WriteResult> {
  const brief = loadBrief(root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  if (brief.diagnostics.length > 0 || !briefConfirmed(root, briefId, brief.hash)) throw new Error(`the brief ${briefId} has not passed G1; the IR is written only from a brief a person confirmed in a flow (0183)`);
  const { system, sources } = writerContext(root, brief);

  const written: string[] = [];
  let last = 0;
  // One kind of file at a time, in the order files freeze: each call sees the files written before it (0056).
  for (const kind of KINDS) {
    let feedback = "";
    let mine: string[] = [];
    let diagnostics: Diagnostic[] = [];
    for (let attempt = 1; attempt <= attempts; attempt++) {
      last = Math.max(last, attempt);
      // A clash of IDs between files is not a repair of one file: the writer names its files again.
      // Operations repair only a file that loads: one its schema refuses is written again, with what the schema said (0107).
      const repairable = attempt > 1 && mine.length > 0 && mine.every((p) => parses(p) && loads(root, p)) && diagnostics.every((d) => !d.ruleId.startsWith("writer/") && d.ruleId !== "ids/file" && d.ruleId !== "link/cycle");
      if (repairable) {
        // From the second attempt a file that exists is repaired with the reviser's operations, never written whole again.
        const ws = Workspace.load(root);
        for (const path of mine) {
          const rel = ws.rel(path);
          const own = diagnostics.filter((d) => d.file === rel);
          const id = ws.files.find((f) => f.path === rel)?.id;
          if (own.length === 0 || !id) continue;
          const repaired = await repairDraft(runner, root, id, own, `ir.write.repair:${briefId}:${id}:${attempt}`, options.now ?? clockNow());
          if (repaired.refused.length > 0) feedback += `\n\nThe reviser's operations on ${rel} were refused: ${repaired.refused.join("; ")}`;
        }
      } else {
        const done = await writeKind(runner, root, briefId, kind, attempt, system, sources + alreadyWritten(root, written) + feedback, mine);
        mine = done.files;
        diagnostics = done.refused;
        if (diagnostics.length > 0) {
          feedback = `\n\nThe checks refused your attempt ${attempt}:\n\n${quoted("checks", diagnostics.map((d) => `${d.file}: ${d.ruleId}: ${d.message}`).join("\n"))}`;
          continue;
        }
      }
      writeLinks(root);
      const ws = Workspace.load(root);
      const own = new Set(mine.map((p) => ws.rel(p)));
      // A feature has no scenarios before the scenario writer: what they would cover is reported at G2, not here.
      diagnostics = checkWorkspace(ws).filter((d) => own.has(d.file) && d.severity === "error" && d.ruleId !== "scenario/coverage");
      if (!hasErrors(diagnostics)) break;
      feedback = `\n\nThe checks refused your attempt ${attempt}:\n\n${quoted("checks", diagnostics.map((d) => `${d.file}:${d.range.start.line + 1} ${d.ruleId}: ${d.message}`).join("\n"))}`;
    }
    written.push(...mine);
    if (hasErrors(diagnostics)) return { ok: false, attempts: last, files: written.map((p) => p.slice(root.length + 1)), diagnostics };
  }
  if (written.length === 0) {
    const none: Diagnostic = { file: ".sherpa/ir", range: { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } }, severity: "error", ruleId: "writer/empty", message: "the writer returned no file" };
    return { ok: false, attempts: last, files: [], diagnostics: [none] };
  }
  return { ok: true, attempts: last, files: written.map((p) => p.slice(root.length + 1)), diagnostics: [] };
}

const KINDS = ["domain", "port", "feature", "composition"] as const;

/** Whether a file the writer wrote loads as an IR file, past its schema: only then can operations reach it. */
function loads(root: string, path: string): boolean {
  const ws = Workspace.load(root);
  return ws.files.some((f) => f.path === ws.rel(path));
}

function parses(path: string): boolean {
  try {
    return typeof parse(readFileSync(path, "utf8")) === "object";
  } catch {
    return false;
  }
}

/** The files this run wrote already, for the next kind: they are what it builds on. */
function alreadyWritten(root: string, written: string[]): string {
  return written.length === 0 ? "" : `\n\nThe files written so far, which the next ones require:\n\n${written.map((p) => quoted(p.slice(root.length + 1), readFileSync(p, "utf8"))).join("\n\n")}`;
}

/** One call of the writer for one kind of file: what it may write, written and recorded; what it may not, refused. */
async function writeKind(runner: ModelRunner, root: string, briefId: string, kind: (typeof KINDS)[number], attempt: number, system: { text: string; cache: boolean }[], content: string, before: string[]): Promise<{ files: string[]; refused: Diagnostic[] }> {
  const paths = new Paths(root);
  // Code people write is never an input of the IR writer (0090).
  refuseHandContext(root, content, "the IR writer");
  const result = await runner.call<{ files: { name: string; yaml: string }[] }>({
    role: "irWriter",
    label: `ir.write:${briefId}:${kind}:${attempt}`,
    system,
    messages: [{ role: "user", content: `${content}\n\nWrite now the ${kind} file(s) of this brief, and only those${kind === "feature" ? ", with the catalog of texts they bind" : ""}. If the brief needs no ${kind} file, return none.` }],
    output: { schema: FILES_SCHEMA },
  });
  const refused: Diagnostic[] = [];
  const refuse = (name: string, ruleId: string, message: string) => refused.push({ file: name, range: { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } }, severity: "error", ruleId, message });
  const now: string[] = [];
  for (const file of result.output.files) {
    if (CATALOG.test(file.name)) {
      // Not an IR file: it is kept between attempts, and the checks of the IR that binds it read it.
      writeText(join(paths.dir, file.name), file.yaml.endsWith("\n") ? file.yaml : `${file.yaml}\n`);
      continue;
    }
    const target = join(paths.dir, "ir", file.name);
    // The path allowlist of the writer: IR files directly under .sherpa/ir, of the kind asked, and never a frozen one.
    if (!NAME.test(file.name)) refuse(file.name, "writer/path", `${file.name} is not the name of an IR file; the writer writes only <id>.<kind>.yaml under .sherpa/ir, and a catalog of texts as strings/<name>.csv`);
    else if (!file.name.endsWith(`.${kind}.yaml`)) refuse(file.name, "writer/kind", `${file.name} is not a ${kind} file; this call writes only those, in the order files freeze`);
    else if (isFrozen(target)) refuse(file.name, "writer/frozen", `${file.name} is frozen; a change needs a new version`);
    else {
      const text = file.yaml.endsWith("\n") ? file.yaml : `${file.yaml}\n`;
      const previous = existsSync(target) ? readFileSync(target, "utf8") : null;
      writeText(target, text);
      if (previous !== text) record(root, join(".sherpa", "ir", file.name), previous, text, { kind: "write", text }, { role: "irWriter", run: runner.runId, conventions: conventionsHash(root) });
      now.push(target);
    }
  }
  for (const stale of before.filter((p) => !now.includes(p))) {
    record(root, stale.slice(root.length + 1), readFileSync(stale, "utf8"), null, { kind: "remove" }, { role: "irWriter", run: runner.runId });
    rmSync(stale, { force: true });
  }
  return { files: now, refused };
}

export { rulesFor };
