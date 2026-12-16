import { writeText } from "../store.js";
import { engineMessage } from "../messages.js";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { isMap, isSeq, parse, parseDocument, stringify } from "yaml";
import { hasErrors, type Diagnostic } from "../diagnostics.js";
import { answerFinding, loadFindings, upheldWaiting, type Finding } from "../gates/findings.js";
import { checkWorkspace } from "../ir/checks.js";
import { apply, record, type Operation, type Path } from "../ir/operations.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import { validateIrText } from "../ir/validate.js";
import { conventionsHash } from "./conventions.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { Workspace } from "../workspace.js";
import { authorsText, loadLogs } from "./decisions.js";
import { refuseHandContext } from "../hand/record.js";
import { refuseReaderContext } from "../backport/change.js";

/** One operation of the reviser, as it returns it: addressed by element, never by line. */
export interface Patch {
  file: string;
  op: "replace" | "add" | "remove";
  at: string;
  yaml: string;
}

export interface Answer {
  finding: string;
  exit: "patch" | "reject" | "needs-intent";
  evidence: string;
  question: string;
  options: string[];
  default: string;
}

const OUTPUT = {
  type: "object",
  required: ["answers", "operations"],
  additionalProperties: false,
  properties: {
    answers: {
      type: "array",
      items: {
        type: "object",
        required: ["finding", "exit", "evidence", "question", "options", "default"],
        additionalProperties: false,
        properties: {
          finding: { type: "string" },
          exit: { type: "string", enum: ["patch", "reject", "needs-intent"] },
          evidence: { type: "string", description: "For reject: a quote copied from the draft, the decision log or the conventions. Empty otherwise." },
          question: { type: "string", description: "For needs-intent: the question to a person. Empty otherwise." },
          options: { type: "array", items: { type: "string" }, description: "For needs-intent: two to four options. Empty otherwise." },
          default: { type: "string", description: "For needs-intent: the option taken by default. Empty otherwise." },
        },
      },
    },
    operations: {
      type: "array",
      items: {
        type: "object",
        required: ["file", "op", "at", "yaml"],
        additionalProperties: false,
        properties: { file: { type: "string" }, op: { type: "string", enum: ["replace", "add", "remove"] }, at: { type: "string" }, yaml: { type: "string" } },
      },
    },
  },
};

/**
 * Turns an element address (`screens/NoteList/view/nodes/loadError`) into the path of keys and indexes of the YAML document:
 * a segment is a key in a map, and the `id` of an item in a list. Throws when the address names nothing.
 */
export function resolve(text: string, at: string, mode: Patch["op"] = "replace"): Path {
  const forAdd = mode === "add";
  const doc = parseDocument(text);
  const path: Path = [];
  let node: unknown = doc.contents;
  const segments = at.split("/").filter(Boolean);
  if (segments.length === 0) throw new Error("an operation names no element");
  for (const [i, segment] of segments.entries()) {
    const last = i === segments.length - 1;
    if (isMap(node)) {
      // Only a replace may name a key that is not there yet: it adds the key.
      if (!node.has(segment) && !(last && mode === "replace")) throw new Error(`${at}: there is no ${segment}`);
      path.push(segment);
      node = node.get(segment, true);
    } else if (isSeq(node)) {
      const index = node.items.findIndex((item) => isMap(item) && item.get("id") === segment);
      if (index < 0) throw new Error(`${at}: there is no item with the id ${segment}`);
      path.push(index);
      node = node.items[index];
    } else throw new Error(`${at}: ${path.join("/") || "the file"} has no elements under it`);
  }
  if (forAdd && !isSeq(node)) throw new Error(`${at} is not a list, and add adds to a list`);
  return path;
}

/** The operation of the log that a patch is: what it sets and removes, by path, with the patch as the reviser returned it. */
export function operationOf(text: string, patch: Patch): Extract<Operation, { kind: "set" }> {
  const value = patch.op === "remove" ? undefined : parse(patch.yaml);
  if (patch.op !== "remove" && (value === undefined || value === null)) throw new Error(`${patch.at}: the operation gives no YAML`);
  if (patch.op === "remove") return { kind: "set", by: "revise", set: [], remove: [resolve(text, patch.at, "remove")], patch };
  if (patch.op === "replace") return { kind: "set", by: "revise", set: [{ path: resolve(text, patch.at), value }], patch };
  const list = resolve(text, patch.at, "add");
  const length = (parseDocument(text).getIn(list, true) as { items: unknown[] }).items.length;
  return { kind: "set", by: "revise", set: [{ path: [...list, length], value }], patch };
}

export interface ReviseResult {
  ok: boolean;
  ir: string;
  /** Operations applied, in order. */
  applied: number;
  /** Why operations or answers were refused. When an operation is refused, none is applied. */
  refused: string[];
  answers: { finding: string; exit: Answer["exit"]; status: string }[];
  questions: { finding: string; question: string; options: string[]; default: string }[];
  diagnostics: Diagnostic[];
}

const QUESTIONS = (root: string) => join(root, ".sherpa", "questions");

/**
 * The reviser: answers the open findings of G2 on a draft with operations on its elements, a rejection with evidence, or a
 * question to a person. A program applies the operations, records them in the operation log, and refuses any on another file
 * or a frozen one. Locked scenarios and the bounds of a Change come with M7 and M8.
 */
export async function reviseIr(runner: ModelRunner, root: string, irId: string, now: Date): Promise<ReviseResult> {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file) throw new Error(`there is no IR ${irId}`);
  if (file.data["status"] === "frozen") throw new Error(`${irId} ${file.version} is frozen; a change needs a new version`);
  // The open findings, and those a person upheld that wait for a patch (0059 §16).
  const open = loadFindings(root, "G2", irId).filter((f) => f.status === "open" || upheldWaiting(f));
  const result: ReviseResult = { ok: true, ir: irId, applied: 0, refused: [], answers: [], questions: [], diagnostics: [] };
  if (open.length === 0) return result;

  const logs = loadLogs(root).filter((log) => log.log === file.data["log"]);
  const conventions = join(root, ".sherpa", "conventions.yaml");
  const sources = [
    quoted(file.path, file.source.text),
    `The decision log in force:\n\n${logs.map((log) => quoted(log.loaded.source.file, authorsText(log))).join("\n\n") || "none"}`,
    `The team's conventions:\n\n${existsSync(conventions) ? quoted(".sherpa/conventions.yaml", readFileSync(conventions, "utf8")) : "none"}`,
    `The open findings:\n\n${quoted("findings", stringify(open.map((f) => ({ id: f.id, check: f.check, element: f.element, message: f.message, evidence: f.evidence.quote ?? f.evidence.detail ?? "", ...(upheldWaiting(f) ? { upheld: `A person upheld this finding: patch it as they say; it cannot be rejected or asked about. ${f.rounds.at(-1)?.evidence ?? ""}`.trim() } : {}) })), { lineWidth: 0 }))}`,
  ].join("\n\n");
  // Code people write is never an input of the reviser (0090).
  refuseHandContext(root, sources, "the reviser");
  // Nor is the diff reader's output (2.4 step 1, 0060).
  refuseReaderContext(root, sources, "the reviser");
  // The operations, all or none: each is checked and applied in order to the bytes the one before gave. Two attempts:
  // operations a program refuses go back to the reviser once, with the reasons (0059).
  const draft = file;
  let reply!: { output: { answers: Answer[]; operations: Patch[] } };
  let text = draft.source.text;
  let steps: { before: string; after: string; op: Operation }[] = [];
  let previous: string[] = [];
  for (let attempt = 1; attempt <= 2; attempt++) {
    const feedback = attempt === 1 ? "" : `\n\nA program refused your operations of the first attempt, so none was applied. Answer again, with operations that avoid these:\n\n${quoted("refused", previous.join("\n"))}`;
    reply = await runner.call<{ answers: Answer[]; operations: Patch[] }>({
      role: "irReviser",
      label: attempt === 1 ? `ir.revise:${irId}` : `ir.revise:${irId}:${attempt}`,
      ir: irId,
      system: [{ text: `${prompt("ir-reviser")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: sources + feedback }],
      output: { schema: OUTPUT },
    });
    result.refused = [];
    text = draft.source.text;
    steps = [];
    for (const patch of reply.output.operations) {
      if (patch.file !== draft.path) {
        result.refused.push(`${patch.file}: the reviser writes only ${draft.path}${ws.files.some((f) => f.path === patch.file && f.data["status"] === "frozen") ? ", and that file is frozen" : ""}`);
        continue;
      }
      try {
        const op = operationOf(text, patch);
        const after = apply(text, op)!;
        parseDocument(after);
        steps.push({ before: text, after, op });
        text = after;
      } catch (e) {
        result.refused.push(`${patch.op} ${patch.at}: ${engineMessage(e)}`);
      }
    }
    result.refused.push(...schemaAdded(draft.source.text, text, draft.path));
    if (result.refused.length === 0) break;
    previous = [...result.refused];
  }
  if (result.refused.length > 0) {
    result.ok = false;
    return result;
  }
  for (const step of steps) record(root, file.path, step.before, step.after, step.op, { role: "irReviser", run: runner.runId, at: now, conventions: conventionsHash(root) });
  if (steps.length > 0) writeText(join(root, file.path), text);
  result.applied = steps.length;

  // The answers. A rejection counts only when a program finds its quote where it says it is.
  const readable = [text, ...logs.map((l) => l.loaded.source.text), existsSync(conventions) ? readFileSync(conventions, "utf8") : ""];
  const byId = new Map<string, Finding>(open.map((f) => [f.id, f]));
  for (const answer of reply.output.answers) {
    const finding = byId.get(answer.finding);
    if (!finding) {
      result.refused.push(`${answer.finding}: no open finding has this ID`);
      continue;
    }
    if (upheldWaiting(finding) && answer.exit !== "patch") {
      result.refused.push(`${finding.id}: a person upheld this finding; only a patch answers it`);
      continue;
    }
    if (answer.exit === "patch") {
      const done = answerFinding(root, "G2", irId, finding.id, "accept", `patched by the reviser in ${steps.length} operation(s)`, now);
      result.answers.push({ finding: finding.id, exit: "patch", status: done.status });
    } else if (answer.exit === "reject") {
      const quote = answer.evidence.trim();
      if (quote === "" || !readable.some((t) => t.includes(quote))) {
        result.refused.push(`${finding.id}: the rejection quotes what is not in the draft, the log or the conventions`);
        result.answers.push({ finding: finding.id, exit: "reject", status: "open" });
        continue;
      }
      const done = answerFinding(root, "G2", irId, finding.id, "reject", quote, now);
      result.answers.push({ finding: finding.id, exit: "reject", status: done.status });
    } else {
      if (answer.question.trim() === "" || answer.options.length < 2 || !answer.options.includes(answer.default)) {
        result.refused.push(`${finding.id}: a question for a person needs a text, two options or more, and a default among them`);
        continue;
      }
      result.questions.push({ finding: finding.id, question: answer.question, options: answer.options, default: answer.default });
      result.answers.push({ finding: finding.id, exit: "needs-intent", status: "open" });
    }
  }
  if (result.questions.length > 0) {
    mkdirSync(QUESTIONS(root), { recursive: true });
    const path = join(QUESTIONS(root), `${irId}.yaml`);
    const before = existsSync(path) ? ((parse(readFileSync(path, "utf8")) as unknown[]) ?? []) : [];
    writeText(path, `# Questions the reviser of ${irId} asks a person: the brief and the log do not decide them. Written by the engine.\n${stringify([...before, ...result.questions.map((q) => ({ ...q, at: now.toISOString() }))], { lineWidth: 0 })}`);
  }
  const after = Workspace.load(root);
  result.diagnostics = checkWorkspace(after).filter((d) => d.file === file.path && d.severity === "error");
  result.ok = result.refused.length === 0 && !hasErrors(result.diagnostics);
  return result;
}


/**
 * Repairs a draft the deterministic checks refuse, with operations (0056): from the writer's second attempt the file is never
 * written whole again. The diagnostics are given as findings; the reviser can only patch them, since a program's check is
 * neither rejected nor sent to a person. All the operations or none, recorded as the reviser's.
 */
export async function repairDraft(runner: ModelRunner, root: string, irId: string, diagnostics: Diagnostic[], label: string, now: Date): Promise<{ applied: number; refused: string[] }> {
  const ws = Workspace.load(root);
  const file = ws.file(irId);
  if (!file) throw new Error(`there is no IR ${irId}`);
  if (file.data["status"] === "frozen") throw new Error(`${irId} ${file.version} is frozen; a change needs a new version`);
  const lines = file.source.text.split("\n");
  const findings = diagnostics.map((d, i) => ({ id: `check-${i + 1}`, check: d.ruleId, element: `line ${d.range.start.line + 1}`, message: d.message, evidence: (lines[d.range.start.line] ?? "").trim() }));
  const logs = loadLogs(root).filter((log) => log.log === file.data["log"]);
  const sources = [
    quoted(file.path, file.source.text),
    `The decision log in force:\n\n${logs.map((log) => quoted(log.loaded.source.file, authorsText(log))).join("\n\n") || "none"}`,
    `The open findings, from the deterministic checks: each must be patched.\n\n${quoted("findings", stringify(findings, { lineWidth: 0 }))}`,
  ].join("\n\n");
  refuseHandContext(root, sources, "the reviser");
  // Nor is the diff reader's output (2.4 step 1, 0060).
  refuseReaderContext(root, sources, "the reviser");
  const reply = await runner.call<{ answers: Answer[]; operations: Patch[] }>({
    role: "irReviser",
    label,
    ir: irId,
    system: [{ text: `${prompt("ir-reviser")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: sources }],
    output: { schema: OUTPUT },
  });
  const refused: string[] = [];
  let text = file.source.text;
  const steps: { before: string; after: string; op: Operation }[] = [];
  for (const patch of reply.output.operations) {
    if (patch.file !== file.path) {
      refused.push(`${patch.file}: the reviser writes only ${file.path}`);
      continue;
    }
    try {
      const op = operationOf(text, patch);
      const after = apply(text, op)!;
      parseDocument(after);
      steps.push({ before: text, after, op });
      text = after;
    } catch (e) {
      refused.push(`${patch.op} ${patch.at}: ${engineMessage(e)}`);
    }
  }
  refused.push(...schemaAdded(file.source.text, text, file.path));
  if (refused.length > 0 || steps.length === 0) return { applied: 0, refused: refused.length > 0 ? refused : ["the reviser returned no operation"] };
  for (const step of steps) record(root, file.path, step.before, step.after, step.op, { role: "irReviser", run: runner.runId, at: now, conventions: conventionsHash(root) });
  writeText(join(root, file.path), text);
  return { applied: steps.length, refused: [] };
}

/** What the operations broke in the schema: errors the draft did not have before them. Operations that break it are refused, all of them, and nothing is written. */
export function schemaAdded(before: string, after: string, path: string): string[] {
  const had = new Set(validateIrText(before, path).map((d) => d.message));
  return validateIrText(after, path)
    .filter((d) => d.severity === "error" && d.ruleId.startsWith("schema/") && !had.has(d.message))
    .map((d) => `the operations would break the schema: ${d.message} (a text with ": " in it is quoted in YAML)`);
}
