import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { hasErrors, type Diagnostic } from "../diagnostics.js";
import { briefConfirmed } from "../gates/confirmations.js";
import { bumpIr } from "../gates/freeze.js";
import { checkWorkspace } from "../ir/checks.js";
import { writeLinks } from "../ir/link-write.js";
import { apply, record } from "../ir/operations.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { Paths, writeText, writeYaml } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { Workspace } from "../workspace.js";
import { refuseHandContext } from "../hand/record.js";
import { loadBrief, transcriptText, type Brief } from "./brief.js";
import { conventionsHash } from "./conventions.js";
import { BRIEF_WIRE_SCHEMA, addTurn, answersSinceReadBack, choiceOf, loadTranscript, questionText, readBack, type Transcript, type Turn } from "./interview.js";
import { operationOf, type Patch } from "./reviser.js";
import { writerContext } from "./writer.js";
import { clockNow } from "../clock.js";

/**
 * The incremental interview (0172): a new feature of an existing app, added to its one brief. Each interview of the app is a
 * transcript of its own (`<brief>.<n>.interview.yaml`) whose turns go on numbering from the last turn of the one before, so a
 * statement's turns name one turn of the chain and the brief's checks and G1 read them as before. The interviewer gets the
 * brief as data and asks only what it does not settle about the new request; the brief writer returns the statements it adds
 * or changes, and a program merges them: every other statement stays as it was, byte for byte. After G1 the IR writer proposes
 * the new files beside the frozen ones, and the edits of the frozen ones it needs, which open their next version.
 */

/** The transcripts of a brief, in order: the first, then each incremental interview's. */
export function chainOf(data: Obj): { path: string; hash: string }[] {
  return [data["interview"], ...asArray<Obj>(data["interviews"])].filter((x): x is Obj => x !== undefined && typeof x["path"] === "string").map((x) => ({ path: x["path"], hash: x["hash"] }));
}

/** The id of a transcript of the chain, from its path: `notes` for the first, `notes.2` for the second. */
export const transcriptId = (path: string): string => path.replace(/^.*\//, "").replace(/\.interview\.yaml$/, "");

/** Every turn of the brief's chain, in order: what its statements cite. */
export function chainTurns(root: string, data: Obj): Obj[] {
  return chainOf(data).flatMap((t) => loadTranscript(root, transcriptId(t.path))?.turns ?? []);
}

/** Starts the transcript of an incremental interview: the next of the chain, numbered on from its last turn. */
export function startDelta(root: string, briefId: string, request: string): string {
  const brief = loadBrief(root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  const chain = chainOf(brief.data);
  const id = `${briefId}.${chain.length + 1}`;
  if (existsSync(new Paths(root).interview(id))) return id;
  const last = chainTurns(root, brief.data).reduce((n, t) => Math.max(n, t["n"] as number), 0);
  writeYaml(new Paths(root).interview(id), { sherpa: "0.1", kind: "interview", id, from: last + 1, turns: [] }, "Interview transcript of an incremental interview (0172). Append-only.");
  addTurn(root, id, "developer", request);
  return id;
}

const TURN_SCHEMA = {
  type: "object",
  required: ["done", "question"],
  properties: {
    done: { type: "boolean", description: "True when the brief and this transcript settle everything the new request needs." },
    question: { type: "string", description: "The next question for the developer. Empty when done." },
    options: { type: "array", maxItems: 4, items: { type: "string" }, description: "Up to four short answers the developer may pick by number." },
    default: { type: "string", description: "The option you propose when the developer has no preference: one of the options, word for word, or empty." },
  },
  additionalProperties: false,
};

/** The interviewer, on a new request: the brief as data, the new transcript, and only what the brief does not settle. */
async function nextDeltaQuestion(runner: ModelRunner, brief: Brief, transcript: Transcript): Promise<Turn> {
  const result = await runner.call<Turn>({
    role: "interviewer",
    label: `interview.delta.turn:${transcript.id}:${transcript.turns.at(-1)!["n"] as number + 1}`,
    system: [{ text: `${prompt("interviewer")}\n\n${prompt("interviewer-delta")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: `The app's brief, as approved so far:\n\n${quoted(brief.loaded.source.file, brief.loaded.source.text)}\n\nThe transcript of the new request so far:\n\n${quoted(`interview ${transcript.id}`, transcriptText(transcript.turns))}` }],
    output: { schema: TURN_SCHEMA },
  });
  if (result.output.done || result.output.question.trim() === "") return { done: true, question: "" };
  const options = asArray<string>(result.output.options).map((o) => o.trim()).filter((o) => o !== "");
  const proposed = (result.output.default ?? "").trim();
  return { done: false, question: result.output.question.trim(), ...(options.length > 0 ? { options } : {}), ...(options.includes(proposed) ? { default: proposed } : {}) };
}

/** Runs the incremental interview as far as the answers at hand allow, then writes the brief's additions and merges them. */
export async function deltaInterview(runner: ModelRunner, root: string, briefId: string, id: string, input: { answers?: string[]; ask?: (question: string, turn: Obj) => Promise<string> }, limits: { questions: number; attempts: number; readBack?: number }): Promise<{ transcript: Transcript; brief?: Brief; question?: string; refused?: string[] }> {
  const brief = loadBrief(root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  let transcript = loadTranscript(root, id);
  if (!transcript || transcript.turns.length === 0) throw new Error(`there is no incremental interview ${id}`);
  const every = limits.readBack ?? 0;
  const answers = [...(input.answers ?? [])];
  for (;;) {
    const last = transcript.turns.at(-1)!;
    if (last["by"] === "interviewer") {
      const answer = answers.shift() ?? (input.ask ? await input.ask(last["text"], last) : undefined);
      if (answer === undefined) return { transcript, question: last["text"] };
      const chose = last["kind"] === "readback" ? undefined : choiceOf(answer, last);
      transcript = addTurn(root, id, "developer", answer, chose ? { chose } : {});
      continue;
    }
    if (every >= 2 && answersSinceReadBack(transcript.turns).length >= every) {
      const back = await readBack(runner, transcript);
      if (back) {
        transcript = addTurn(root, id, "interviewer", back.text, { kind: "readback", points: back.points });
        continue;
      }
    }
    const asked = transcript.turns.filter((t) => t["by"] === "interviewer" && t["kind"] !== "readback").length;
    const next = asked >= limits.questions ? { done: true, question: "" } : await nextDeltaQuestion(runner, brief, transcript);
    if (next.done) break;
    transcript = addTurn(root, id, "interviewer", questionText(next), { ...(next.options ? { options: next.options } : {}), ...(next.default ? { default: next.default } : {}) });
  }
  return { transcript, ...(await writeBriefDelta(runner, root, briefId, id, limits.attempts)) };
}

const SECTIONS = ["expectedResult", "guardrails", "outOfScope", "nonFunctional", "openQuestions"] as const;

/** What the brief writer returns for an incremental interview: only what it adds or changes, the rest left out. */
const DELTA_WIRE_SCHEMA = (() => {
  const full = BRIEF_WIRE_SCHEMA as Obj;
  const props = full["properties"] as Obj;
  return {
    type: "object",
    required: ["terms", ...SECTIONS],
    properties: { terms: (props["domain"] as Obj)["properties"]["terms"], ...Object.fromEntries(SECTIONS.map((s) => [s, props[s]])) },
    additionalProperties: false,
  };
})();

const PREFIX: Record<string, string> = { expectedResult: "R", guardrails: "G", outOfScope: "X", nonFunctional: "N", openQuestions: "Q" };
const numberOf = (id: string): number => Number(/-(\d+)$/.exec(id)?.[1] ?? NaN);

/**
 * Merges what an incremental interview adds into the brief, by program. A returned statement whose ID the brief has replaces
 * it in place; one with a new ID must continue the section's numbering and goes at its end; everything else stays as it was.
 * Each added or changed entry names the transcript it comes from. Gives the merged brief, or why it is refused.
 */
export function mergeBrief(old: Obj, delta: Obj, transcript: { path: string; hash: string }, turns: ReadonlySet<number>): { data: Obj; problems: string[]; added: string[]; changed: string[] } {
  const data = JSON.parse(JSON.stringify(old)) as Obj;
  const problems: string[] = [];
  const added: string[] = [];
  const changed: string[] = [];
  const from = transcriptId(transcript.path);
  const cites = (what: string, list: unknown) => {
    const bad = asArray<number>(list).filter((n) => !turns.has(n));
    if (asArray(list).length === 0 || bad.length > 0) problems.push(`${what} cites ${bad.length > 0 ? `turns ${bad.join(", ")}, which are not` : "no turn"} of the new transcript ${from}`);
  };
  for (const section of SECTIONS) {
    const list = asArray<Obj>(data[section]);
    let next = list.reduce((n, s) => Math.max(n, numberOf(String(s["id"]))), 0) + 1;
    for (const item of asArray<Obj>(delta[section])) {
      const id = String(item["id"] ?? "");
      if (!new RegExp(`^${PREFIX[section]}-\\d+$`).test(id)) {
        problems.push(`${section}: ${id || "an entry"} is not an ID of the section (${PREFIX[section]}-n)`);
        continue;
      }
      cites(id, item["turns"]);
      const { highRisk, about, ...rest } = item;
      const entry = section === "openQuestions" ? { ...rest, ...(highRisk ? { highRisk: true } : {}), ...(asArray(about).length > 0 ? { about } : {}), interview: from } : { ...rest, interview: from };
      const at = list.findIndex((s) => s["id"] === id);
      if (at >= 0) {
        list[at] = entry;
        changed.push(id);
      } else if (numberOf(id) !== next) problems.push(`${id} does not continue the IDs of ${section}: the next is ${PREFIX[section]}-${next}`);
      else {
        list.push(entry);
        added.push(id);
        next += 1;
      }
    }
    data[section] = list;
  }
  const terms = asArray<Obj>((data["domain"] as Obj)["terms"]);
  for (const t of asArray<Obj>(delta["terms"])) {
    cites(`the term ${t["term"]}`, t["turns"]);
    const at = terms.findIndex((x) => String(x["term"]).toLowerCase() === String(t["term"]).toLowerCase());
    if (at >= 0) terms[at] = { ...t, interview: from };
    else terms.push({ ...t, interview: from });
  }
  (data["domain"] as Obj)["terms"] = terms;
  data["interviews"] = [...asArray<Obj>(old["interviews"]), { path: transcript.path, hash: transcript.hash }];
  if (added.length + changed.length === 0) problems.push("the brief writer added nothing for the new request");
  return { data, problems, added, changed };
}

/**
 * Writes what the incremental interview adds to the brief, merged by program, and checks it. A merge or a brief the checks refuse
 * goes back to the writer with the reasons, up to `attempts` times; the brief on disk changes only on a merge that holds.
 */
export async function writeBriefDelta(runner: ModelRunner, root: string, briefId: string, id: string, attempts: number): Promise<{ brief?: Brief; refused?: string[] }> {
  const paths = new Paths(root);
  const before = loadBrief(root, briefId)!;
  const transcript = loadTranscript(root, id)!;
  const path = paths.interview(id).slice(root.length + 1);
  const hash = sha256(readFileSync(paths.interview(id)));
  const original = readFileSync(paths.brief(briefId), "utf8");
  const turns = new Set(transcript.turns.map((t) => t["n"] as number));
  let feedback = "";
  let problems: string[] = [];
  for (let attempt = 1; attempt <= attempts; attempt++) {
    const result = await runner.call<Obj>({
      role: "interviewer",
      label: `interview.delta.brief:${id}:${attempt}`,
      system: [{ text: `${prompt("brief-writer")}\n\n${prompt("brief-delta-writer")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: `The app's brief:\n\n${quoted(before.loaded.source.file, before.loaded.source.text)}\n\nThe transcript of the new request:\n\n${quoted(`interview ${id}`, transcriptText(transcript.turns))}${feedback}` }],
      output: { schema: DELTA_WIRE_SCHEMA },
    });
    const merged = mergeBrief(before.data, result.output, { path, hash }, turns);
    problems = merged.problems;
    if (problems.length === 0) {
      writeYaml(paths.brief(briefId), merged.data, "Brief. Written by the engine from the interviews; approved at G1.");
      const brief = loadBrief(root, briefId)!;
      if (brief.diagnostics.length === 0) return { brief };
      problems = brief.diagnostics.map((d) => `${d.ruleId}: ${d.message}`);
      writeText(paths.brief(briefId), original);
    }
    feedback = `\n\nThe engine refused your earlier answer:\n\n${quoted("checks", problems.join("\n"))}`;
  }
  return { refused: problems };
}

const FILES_SCHEMA = {
  type: "object",
  required: ["files", "edits"],
  properties: {
    files: {
      type: "array",
      description: "The new IR files the new request needs, each complete. Never a file the app has.",
      items: { type: "object", required: ["name", "yaml"], properties: { name: { type: "string" }, yaml: { type: "string" } }, additionalProperties: false },
    },
    edits: {
      type: "array",
      description: "The edits of files the app has that the new request needs: operations on their elements. A frozen file gets its next version.",
      items: {
        type: "object",
        required: ["ir", "operations"],
        properties: {
          ir: { type: "string" },
          operations: { type: "array", items: { type: "object", required: ["op", "at", "yaml"], properties: { op: { type: "string", enum: ["replace", "add", "remove"] }, at: { type: "string" }, yaml: { type: "string" } }, additionalProperties: false } },
        },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

const NAME = /^[a-z][a-z0-9-]*(\.[a-z0-9-]+)*\.(domain|feature|port|composition)\.yaml$/;

export interface DeltaWrite {
  ok: boolean;
  attempts: number;
  /** The new files, and the files edited (their next version when they were frozen), by path. */
  files: string[];
  edited: string[];
  diagnostics: Diagnostic[];
}

/**
 * The IR writer on a new feature of an existing app (0172): from the approved brief, the statements the incremental interview
 * added or changed, and the app's files as they are, it proposes the new files beside the frozen ones and the edits of the files
 * that change. A program writes the new files (never over one the app has), opens the next version of each frozen file it edits
 * and applies the operations to it, recorded as the writer's; then the links and the checks. Refused attempts go back once more.
 */
export async function writeIrDelta(runner: ModelRunner, root: string, briefId: string, transcript: string, attempts: number, options: { now?: Date; evaluating?: boolean } = {}): Promise<DeltaWrite> {
  const brief = loadBrief(root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  // G0's case runs in a copy thrown away: nobody signs G1 there, and no key is read (0172).
  if (brief.diagnostics.length > 0 || (!options.evaluating && !briefConfirmed(root, briefId, brief.hash))) throw new Error(`the brief ${briefId} has not passed G1; the IR is written only from a brief a person confirmed in a flow (0183)`);
  const now = options.now ?? clockNow();
  const from = transcript;
  const asked = [...asArray<Obj>((brief.data["domain"] as Obj)["terms"]).filter((t) => t["interview"] === from).map((t) => `term ${t["term"]}`), ...SECTIONS.flatMap((s) => asArray<Obj>(brief.data[s]).filter((x) => x["interview"] === from).map((x) => String(x["id"])))];
  const { system, sources } = writerContext(root, brief);
  // The app's files as they are at each attempt: an earlier attempt's edits are part of them.
  const existingNow = (): string => Workspace.load(root).files.map((f) => quoted(`${f.path} (${f.data["status"] === "frozen" ? `frozen ${f.version}` : `draft ${f.version}`})`, f.source.text)).join("\n\n");
  const paths = new Paths(root);
  let feedback = "";
  let diagnostics: Diagnostic[] = [];
  let written: string[] = [];
  let edited: string[] = [];
  for (let attempt = 1; attempt <= attempts; attempt++) {
    const existing = existingNow();
    // Code people write is never an input of the IR writer (0090).
    refuseHandContext(root, existing, "the IR writer");
    const result = await runner.call<{ files: { name: string; yaml: string }[]; edits: { ir: string; operations: Omit<Patch, "file">[] }[] }>({
      role: "irWriter",
      label: `ir.write.delta:${briefId}:${transcript}:${attempt}`,
      system: [...system, { text: prompt("ir-delta"), cache: true }],
      messages: [{ role: "user", content: `${sources}\n\nThe app's IR files as they are:\n\n${existing || "none"}\n\nThe new request added or changed, in the brief: ${asked.join(", ") || "nothing"}. Propose now the new files and the edits it needs, and nothing else.${feedback}` }],
      output: { schema: FILES_SCHEMA },
    });
    const refused: string[] = [];
    const ws = Workspace.load(root);
    for (const file of result.output.files) {
      const target = join(paths.dir, "ir", file.name);
      if (!NAME.test(file.name)) refused.push(`${file.name} is not the name of an IR file (<id>.<kind>.yaml under .sherpa/ir)`);
      else if (existsSync(target) && !written.includes(target)) refused.push(`${file.name} is a file the app has: change it with an edit, not a new file`);
    }
    for (const edit of result.output.edits) if (!ws.file(edit.ir)) refused.push(`${edit.ir} is not a file of the app: a new file goes in files`);
    if (refused.length > 0) {
      feedback = `\n\nThe engine refused your attempt ${attempt}:\n\n${quoted("refused", refused.join("\n"))}`;
      continue;
    }
    // The new files, written and recorded as the writer's; an earlier attempt's are taken away first.
    for (const stale of written) {
      record(root, stale.slice(root.length + 1), readFileSync(stale, "utf8"), null, { kind: "remove" }, { role: "irWriter", run: runner.runId });
      rmSync(stale, { force: true });
    }
    written = [];
    for (const file of result.output.files) {
      const target = join(paths.dir, "ir", file.name);
      const text = file.yaml.endsWith("\n") ? file.yaml : `${file.yaml}\n`;
      writeText(target, text);
      record(root, target.slice(root.length + 1), null, text, { kind: "write", text }, { role: "irWriter", run: runner.runId, conventions: conventionsHash(root), at: now });
      written.push(target);
    }
    // The edits: the next version of a frozen file, then the operations, all or none per file.
    edited = [];
    for (const edit of result.output.edits) {
      let file = Workspace.load(root).file(edit.ir)!;
      if (file.data["status"] === "frozen") {
        bumpIr(root, edit.ir, "minor");
        file = Workspace.load(root).file(edit.ir)!;
      }
      let text = file.source.text;
      const steps: { before: string; after: string; op: ReturnType<typeof operationOf> }[] = [];
      for (const patch of edit.operations) {
        try {
          const op = operationOf(text, { ...patch, file: file.path } as Patch);
          const after = apply(text, op)!;
          parse(after);
          steps.push({ before: text, after, op });
          text = after;
        } catch (e) {
          refused.push(`${edit.ir}: ${patch.op} ${patch.at}: ${(e as Error).message}`);
        }
      }
      for (const step of steps) record(root, file.path, step.before, step.after, step.op, { role: "irWriter", run: runner.runId, at: now, conventions: conventionsHash(root) });
      if (steps.length > 0) writeText(join(root, file.path), text);
      edited.push(join(root, file.path));
    }
    writeLinks(root);
    const after = Workspace.load(root);
    const mine = new Set([...written, ...edited].map((p) => after.rel(p)));
    diagnostics = checkWorkspace(after).filter((d) => mine.has(d.file) && d.severity === "error" && d.ruleId !== "scenario/coverage");
    if (refused.length === 0 && !hasErrors(diagnostics)) return { ok: true, attempts: attempt, files: written.map((p) => p.slice(root.length + 1)), edited: edited.map((p) => p.slice(root.length + 1)), diagnostics: [] };
    feedback = `\n\nThe checks refused your attempt ${attempt}:\n\n${quoted("checks", [...refused, ...diagnostics.map((d) => `${d.file}:${d.range.start.line + 1} ${d.ruleId}: ${d.message}`)].join("\n"))}`;
  }
  return { ok: false, attempts, files: written.map((p) => p.slice(root.length + 1)), edited: edited.map((p) => p.slice(root.length + 1)), diagnostics };
}
