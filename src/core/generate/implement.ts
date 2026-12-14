import { existsSync, readFileSync, rmSync } from "node:fs";
import { join, normalize } from "node:path";
import type { GateContext } from "../gates/gate.js";
import { DATA_RULE, quoted } from "../model/quote.js";
import type { ModelRunner, ToolHandler } from "../model/runner.js";
import { RunStop, type Part, type RoleName, type ToolSpec } from "../model/types.js";
import { prompt } from "../prompts.js";
import { Paths, writeText, writeYaml } from "../store.js";
import { asArray, sha256, type Obj } from "../util.js";
import { Workspace, rulesFor } from "../workspace.js";
import { Adapter, problemsOf, readingOf, testsOf, type Exec, type Problem, type Reading } from "./adapter.js";
import { planTarget, sliceText, type Plan, type Unit } from "./plan.js";
import { codeRules, regionsOf, staticProblems } from "./static.js";
import { moduleOf, namesOf } from "./view.js";
import { entryOf, fileOf, materialize, previousPath, provenanceOf, read, recordModelUnit, stateOf, writeLock, type Lock, type Provenance } from "./write.js";
import { loadHand, proposalPath, saveHand, type Choice, type HandFile } from "../hand/record.js";
import { deliveryChoiceProblems } from "../app.js";

export interface CheckResult {
  ok: boolean;
  /** The first stage that failed: format, rules, lint, build or test. */
  stage?: string;
  problems: Problem[];
  tests: { name: string; passed: boolean }[];
  /** What the tests printed, when they all passed. */
  output?: string;
}

export interface IrOutcome {
  ir: string;
  status: "done" | "gap" | "test-defect" | "needs-human" | "skipped";
  /** Units by how they came to be: reused as they were, taken from the cache, or written by a model. */
  /** person: code a person wrote, kept as it is; renewed: the same, checked again under a new key (0090); in-change: an edit declared, left alone; proposal: written in minimal-diff from a person's code that failed. */
  units: { unit: string; path: string; how: "current" | "revalidated" | "cache" | "model" | "repair" | "person" | "renewed" | "in-change" | "proposal" | "escalated"; model?: string }[];
  /** Code people write that failed its checks and waits for its owner's decision (0090). */
  escalations?: { unit: string; path: string; kind: "contract" | "outside"; default: Choice }[];
  attempts: { role: RoleName; checks: number }[];
  check?: CheckResult;
  gap?: { element: string; question: string };
  defect?: { test: string; reason: string };
  /** Regions of a regenerated file that changed although their IR element did not. */
  outside?: { unit: string; region: string }[];
  /** The check failed only in files no model of this IR may write: a person looks, and no attempt is spent (0054). */
  triage?: { stage: string; files: string[] };
  /** Wall-clock time spent on this IR. */
  durationMs?: number;
}

/**
 * Before any repair: when the format, the linter or the build fails and every problem names a file, none of them a unit the
 * models of this IR write, a repair cannot touch the cause. The files it names, or nothing when the repair may go on.
 */
export function triageOf(check: CheckResult, writable: ReadonlySet<string>): { stage: string; files: string[] } | undefined {
  if (check.ok || !["format", "lint", "build"].includes(check.stage ?? "")) return undefined;
  if (check.problems.length === 0 || check.problems.some((p) => !p.file)) return undefined;
  const files = [...new Set(check.problems.map((p) => normalize(p.file!)))];
  return files.some((f) => writable.has(f)) ? undefined : { stage: check.stage!, files };
}

export interface GenerateResult {
  target: string;
  root: string;
  written: string[];
  removed: string[];
  irs: IrOutcome[];
  ok: boolean;
  /** Frozen compositions that are not generated yet, and why. */
  waiting: { ir: string; why: string }[];
}

const WIRE = {
  type: "object",
  additionalProperties: false,
  required: ["content", "gapElement", "gap"],
  properties: { content: { type: "string" }, gapElement: { type: "string" }, gap: { type: "string" } },
};

function report(problems: readonly Problem[], limit = 60): string {
  const lines = problems.slice(0, limit).map((p) => `${p.file ?? "(build)"}${p.line ? `:${p.line}` : ""}: ${p.message}`);
  if (problems.length > limit) lines.push(`… and ${problems.length - limit} more`);
  return lines.join("\n");
}

/** The cache of what models wrote, by unit key: the same key gives the same bytes with no model call. */
export function cachePath(root: string, key: string): string {
  return join(new Paths(root).dir, "cache", "units", `${key.slice(7)}.json`);
}

export class Implementer {
  readonly ws: Workspace;
  readonly plan: Plan;
  readonly adapter: Adapter;
  readonly reading: Reading;
  lock: Lock;
  private readonly system: Part[];
  /** The paths of the files a person holds in the IR being generated: kept as they are, out of any model's reach. */
  private held = new Set<string>();
  /** Per unit, the call that wrote its bytes in this generation (D3): the lock's provenance. */
  private readonly provenance = new Map<string, Provenance>();

  constructor(
    private readonly ctx: GateContext,
    target: string,
    exec?: Exec,
    /** cold: every model unit is written again from nothing, with no cache of units and no previous file. */
    private readonly options: { cold?: boolean; coldUnits?: ReadonlySet<string> } = {},
  ) {
    this.ws = Workspace.load(ctx.root);
    this.plan = planTarget(this.ws, target);
    this.adapter = new Adapter(this.ws, this.plan.pack, exec);
    this.reading = readingOf(this.plan.pack);
    this.lock = { target, pack: "", files: {} };
    const guide = join(this.plan.pack.dir, (this.plan.pack.manifest["skills"] as string | undefined) ?? "skills", "implementer.md");
    const rules = [...codeRules(this.plan.pack).map((r) => `- ${r.id}: ${r.statement}`), ...rulesFor(this.ws.rules, "code", "", target).map((r) => `- ${r.id}${r.mandatory ? " (mandatory)" : ""}: ${r.statement}`)];
    this.system = [
      { text: `${prompt("implementer")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true },
      { text: `${existsSync(guide) ? readFileSync(guide, "utf8") : ""}\n\n## Rules\n\n${rules.join("\n")}`, cache: true },
    ];
  }

  private get runner(): ModelRunner {
    if (!this.ctx.runner) throw new Error("generating code needs a model");
    return this.ctx.runner;
  }

  private modelOf(role: RoleName): string {
    return ((this.ws.config!["roles"] as Obj)[role] as Obj)["model"] as string;
  }

  unitsOf(ir: string): Unit[] {
    return this.plan.units.filter((u) => u.ir === ir);
  }

  /** Whether a unit is written from nothing: every unit of a cold generation, or the units the cold proof chose (0073). */
  private coldFor(unit: Unit): boolean {
    return this.options.coldUnits ? this.options.coldUnits.has(unit.id) : this.options.cold === true;
  }

  /** What an implementer of a unit is shown of the rest of the app: what programs wrote, and the stubs of the other model units. */
  private contextOf(unit: Unit): string[] {
    const file = this.plan.files.find((f) => f.id === unit.ir)!;
    const irs = new Set([file.id, ...asArray<Obj>(file.data["requires"]).map((r) => r["ir"] as string)]);
    const hidden = new Set(["flow", "fake", "contract", "stringTable", "package"]);
    return this.plan.units
      .filter((u) => u !== unit && u.ir && irs.has(u.ir) && !u.test && u.writer !== "data" && !hidden.has(u.kind) && !u.kind.startsWith("lowering"))
      .filter((u) => unit.kind !== "screenView" || u.kind !== "useCase")
      .map((u) => quoted(`${this.plan.root}/${u.path}${u.writer === "model" ? " (stub: its declarations)" : ""}`, u.content));
  }

  /** The first writing of a unit: one call, from the slice of the IR, the stub and what surrounds it. */
  private effortOf(role: RoleName): string | undefined {
    return ((this.ws.config!["roles"] as Obj)[role] as Obj | undefined)?.["effort"] as string | undefined;
  }

  private provenanceOf(role: RoleName, call: { promptHash?: string | undefined; provider?: string | undefined } | undefined): Provenance {
    const effort = this.effortOf(role);
    return { ...(effort ? { effort } : {}), ...(call?.provider ? { provider: call.provider } : {}), ...(call?.promptHash ? { promptHash: call.promptHash } : {}) };
  }

  private async write(unit: Unit, previous: string | undefined): Promise<{ content?: string; gap?: { element: string; question: string } }> {
    const parts = [
      `Write the file ${this.plan.root}/${unit.path}.`,
      quoted(`ir ${unit.ir}@${unit.version}#${unit.element}`, sliceText(unit)),
      quoted("stub", unit.content),
      ...(unit.wire ? [quoted("how this pack writes timestamps, durations and bytes", unit.wire)] : []),
      ...(unit.hooks ? [quoted("how this pack calls neutral hooks", unit.hooks)] : []),
      ...(unit.guide ? [quoted(`how this pack writes a ${unit.kind}`, unit.guide)] : []),
      ...this.contextOf(unit),
      `Trace: ${(unit.trace ?? []).join(", ") || "nothing"}`,
    ];
    if (previous) {
      parts.push(
        "The IR changed since this file was last written. Change only what the change of the IR requires: keep every other line as it is, so that the difference is small.",
        quoted("previous file", previous),
      );
    }
    const result = await this.runner.call<{ content: string; gapElement: string; gap: string }>({
      role: "implementer",
      label: `implement:${unit.id}:${this.plan.target}:${unit.key.slice(7, 19)}`,
      system: this.system,
      messages: [{ role: "user", content: parts.join("\n\n") }],
      output: { schema: WIRE },
      ir: unit.ir!,
    });
    if (result.output.gap.trim() !== "") return { gap: { element: result.output.gapElement, question: result.output.gap } };
    this.provenance.set(unit.id, this.provenanceOf("implementer", result));
    return { content: result.output.content };
  }

  /** Puts a file a model wrote on disk, under its header. The path is the unit's own and nothing else. */
  private put(unit: Unit, content: string): void {
    const body = content.replace(/^﻿/, "").replace(/^```[a-z]*\n([\s\S]*?)\n```\s*$/, "$1");
    const lines = body.split("\n");
    while (lines.length > 0 && (/^\/\/ Generated by sherpa/.test(lines[0]!) || lines[0]!.trim() === "")) lines.shift();
    writeText(fileOf(this.ws, this.plan, unit), `${unit.header}\n${lines.join("\n").trimEnd()}\n`);
  }

  /** Writes the unit's header over the one the file has. Says whether the file changed. */
  private restamp(unit: Unit): boolean {
    const content = read(this.ws, this.plan, unit) ?? "";
    const lines = content.split("\n");
    if (lines[0] === unit.header || !/^\/\/ Generated by sherpa/.test(lines[0] ?? "")) return false;
    lines[0] = unit.header;
    writeText(fileOf(this.ws, this.plan, unit), lines.join("\n"));
    return true;
  }

  /** Formatter, rules, linter, build and tests of one IR, in that order; stops at the first stage that fails. */
  async check(ir: string): Promise<CheckResult> {
    const units = this.unitsOf(ir);
    const sources = units.filter((u) => u.writer === "model");
    const paths = sources.map((u) => this.adapter.path(u.path));
    if (paths.length > 0) {
      const formatted = await this.adapter.run("format", {}, paths);
      if (formatted.code !== 0) return { ok: false, stage: "format", problems: problemsOf(formatted.output, this.adapter.root, this.reading).concat(formatted.output.includes("error") ? [] : [{ message: formatted.output.slice(0, 500) }]), tests: [] };
    }
    const rules = sources.flatMap((u) => staticProblems(this.plan, u, read(this.ws, this.plan, u) ?? ""));
    if (rules.length > 0) return { ok: false, stage: "rules", problems: rules, tests: [] };
    const linted = await this.adapter.run("lint", {}, units.filter((u) => this.reading.sources.test(u.path)).map((u) => this.adapter.path(u.path)));
    if (linted.code !== 0) return { ok: false, stage: "lint", problems: problemsOf(linted.output, this.adapter.root, this.reading), tests: [] };
    const scheme = { ...namesOf(ir), module: moduleOf(ir) };
    const built = await this.adapter.run("build", scheme);
    if (built.code !== 0) {
      const problems = problemsOf(built.output, this.adapter.root, this.reading);
      return { ok: false, stage: "build", problems: problems.length > 0 ? problems : [{ message: built.output.slice(-1500) }], tests: [] };
    }
    if (!units.some((u) => u.test)) return { ok: true, problems: [], tests: [] };
    const tested = await this.adapter.run("test", scheme);
    const tests = testsOf(tested.output, this.reading);
    if (tested.code !== 0 || tests.length === 0 || tests.some((t) => !t.passed)) {
      const problems = problemsOf(tested.output, this.adapter.root, this.reading);
      return { ok: false, stage: "test", problems: problems.length > 0 ? problems : [{ message: tests.length === 0 ? `no test ran: ${tested.output.slice(-1200)}` : tested.output.slice(-1500) }], tests };
    }
    return { ok: true, problems: [], tests, output: tested.output };
  }

  /**
   * The build and the tests of one IR, and nothing before them: what a backport's checks run on code a person edited (M8, 4.3),
   * whose headers, marks and declarations are the person's and are not the engine's to judge there.
   */
  async behaviorCheck(ir: string): Promise<CheckResult> {
    const scheme = { ...namesOf(ir), module: moduleOf(ir) };
    const built = await this.adapter.run("build", scheme);
    if (built.code !== 0) {
      const problems = problemsOf(built.output, this.adapter.root, this.reading);
      return { ok: false, stage: "build", problems: problems.length > 0 ? problems : [{ message: built.output.slice(-1500) }], tests: [] };
    }
    const tested = await this.adapter.run("test", scheme);
    const tests = testsOf(tested.output, this.reading);
    const ok = tested.code === 0 && tests.length > 0 && tests.every((t) => t.passed);
    return { ok, ...(ok ? {} : { stage: "test" }), problems: ok ? [] : problemsOf(tested.output, this.adapter.root, this.reading), tests, output: tested.output };
  }

  /** The agent loop of the engine for one IR: the model reads, rewrites its units and asks for checks, through tools that enforce the limits. */
  private async repair(ir: string, role: RoleName, attempts: number, first: CheckResult, outcome: IrOutcome): Promise<CheckResult> {
    // A file a person holds is never written, read or shown here: a model sees a person's code only as the previous file of minimal-diff (0090).
    const writable = new Map(this.unitsOf(ir).filter((u) => u.writer === "model" && !this.held.has(u.path)).map((u) => [normalize(u.path), u]));
    const rootPrefix = `${this.plan.root}/`;
    const inside = (path: unknown): string => {
      const text = String(path ?? "");
      const local = normalize(text.startsWith(rootPrefix) ? text.slice(rootPrefix.length) : text);
      if (local.startsWith("..") || local.startsWith("/")) throw new Error(`${text} is outside ${this.plan.root}`);
      return local;
    };
    let last = first;
    let checks = 0;
    const record = { role, checks: 0 };
    outcome.attempts.push(record);
    const tools: ToolSpec[] = [
      { name: "read_file", description: `Reads a file under ${this.plan.root}.`, inputSchema: { type: "object", required: ["path"], properties: { path: { type: "string" } }, additionalProperties: false } },
      { name: "write_unit", description: `Replaces one of the files you may write: ${[...writable.keys()].join(", ")}. Give the whole file, without the header line.`, inputSchema: { type: "object", required: ["path", "content"], properties: { path: { type: "string" }, content: { type: "string" } }, additionalProperties: false } },
      { name: "check", description: "Formats your files and runs the rules, the linter, the build and the tests. Says what is wrong.", inputSchema: { type: "object", properties: {}, additionalProperties: false } },
      { name: "report_spec_gap", description: "The IR does not say what the code must do. Stops the work on this IR.", inputSchema: { type: "object", required: ["element", "question"], properties: { element: { type: "string" }, question: { type: "string" } }, additionalProperties: false } },
      { name: "report_test_defect", description: "A test expects what the IR does not say. Stops the work; a person decides.", inputSchema: { type: "object", required: ["test", "reason"], properties: { test: { type: "string" }, reason: { type: "string" } }, additionalProperties: false } },
    ];
    const handlers: Record<string, ToolHandler> = {
      read_file: (input) => {
        const local = inside((input as Obj)["path"]);
        if (this.held.has(local)) throw new Error("refused: that file is code a person wrote; its stub is what you may know of it");
        const path = join(this.ws.root, this.plan.root, local);
        if (!existsSync(path)) throw new Error("there is no such file");
        return readFileSync(path, "utf8");
      },
      write_unit: (input) => {
        const unit = writable.get(inside((input as Obj)["path"]));
        if (!unit) throw new Error(`refused: you may write only ${[...writable.keys()].join(", ")}`);
        if (typeof (input as Obj)["content"] !== "string" || (input as Obj)["content"].trim() === "") throw new Error("refused: the content is empty");
        this.put(unit, (input as Obj)["content"]);
        this.provenance.set(unit.id, this.provenanceOf(role, this.runner.lastCall));
        // Which unit a repair wrote: what the cold proof's rule counts (0073).
        this.runner.record({ event: "repair-write", target: this.plan.target, ir, unit: unit.id, role });
        const how = outcome.units.find((u) => u.unit === unit.id);
        if (how) Object.assign(how, { how: "repair", model: this.modelOf(role) });
        else outcome.units.push({ unit: unit.id, path: unit.path, how: "repair", model: this.modelOf(role) });
        return `written: ${unit.path}`;
      },
      check: async () => {
        last = await this.check(ir);
        if (last.ok) return { content: "Everything passes.", end: true };
        record.checks = ++checks;
        const left = attempts - checks;
        const text = `The ${last.stage} stage fails:\n${report(last.problems)}`;
        return left > 0 ? `${text}\n\n${left} attempt(s) left.` : { content: `${text}\n\nNo attempt is left.`, end: true };
      },
      report_spec_gap: (input) => {
        outcome.gap = { element: String((input as Obj)["element"]), question: String((input as Obj)["question"]) };
        return { content: "Recorded. The work on this IR stops.", end: true };
      },
      report_test_defect: (input) => {
        outcome.defect = { test: String((input as Obj)["test"]), reason: String((input as Obj)["reason"]) };
        return { content: "Recorded. The work stops until a person decides.", end: true };
      },
    };
    const file = this.plan.files.find((f) => f.id === ir)!;
    const message = [
      `The IR ${ir}@${file.version} for the target ${this.plan.target}. The ${first.stage} stage fails:`,
      report(first.problems),
      `You have ${attempts} failed check(s) before the work passes to someone else.`,
      quoted(file.path, file.source.text),
      ...this.unitsOf(ir)
        .filter((u) => u.writer === "model")
        .map((u) => (this.held.has(u.path) ? quoted(`${this.plan.root}/${u.path} (stub: a person holds this file)`, u.content) : quoted(`${this.plan.root}/${u.path}`, read(this.ws, this.plan, u) ?? ""))),
    ].join("\n\n");
    while (checks < attempts && !last.ok && !outcome.gap && !outcome.defect) {
      const before = checks;
      try {
        await this.runner.loop(
          { role, label: `repair:${ir}:${this.plan.target}:${role}:${checks + 1}`, system: [{ text: `${prompt("implementer-repair")}\n\n${DATA_RULE}`, cache: true }, ...this.system], messages: [{ role: "user", content: message }], tools, ir },
          handlers,
          ((this.ws.config!["limits"] as Obj)["implementerTurns"] as number | undefined) ?? 30,
        );
      } catch (error) {
        if (!(error instanceof RunStop) || error.code !== "iterations") throw error;
      }
      // A loop that ended without asking for a check is checked by the engine, and that counts.
      if (checks === before && !outcome.gap && !outcome.defect) {
        last = await this.check(ir);
        if (!last.ok) record.checks = ++checks;
      }
    }
    return last;
  }

  /**
   * Checks an IR as it is and, when the check fails, lets one role repair it within its attempts, with no first writing:
   * what G0's case of the escalation implementer measures (0077). The lock is not written.
   */
  async checkAndRepair(ir: string, role: RoleName, attempts: number): Promise<{ first: CheckResult; last: CheckResult; outcome: IrOutcome }> {
    const outcome: IrOutcome = { ir, status: "done", units: [], attempts: [] };
    const first = await this.check(ir);
    const last = first.ok ? first : await this.repair(ir, role, attempts, first, outcome);
    outcome.status = outcome.gap ? "gap" : outcome.defect ? "test-defect" : last.ok ? "done" : "needs-human";
    return { first, last, outcome };
  }

  /** Generates one IR: reuses what is current, writes the rest, and checks; repairs within the attempts allowed. */
  async implement(ir: string): Promise<IrOutcome> {
    const outcome: IrOutcome = { ir, status: "done", units: [], attempts: [] };
    const models = this.unitsOf(ir).filter((u) => u.writer === "model");
    const previous = new Map<string, string>();
    let fresh = 0;
    // Units whose bytes stay and are checked again: only how they are written changed, not what they are about.
    const revalidating = new Set<string>();
    // Code people write (0090): held as it is; checked again when its key changed; a seed written again; a unit escalated.
    const hand = this.options.cold ? undefined : loadHand(this.ws.root, this.plan.target);
    const renewing = new Set<string>();
    const seeds = new Set<string>();
    const escalating = new Set<string>();
    this.held = new Set();
    const open = models.filter((u) => hand?.files[u.path]?.status === "escalated");
    if (open.length > 0) {
      // A person decides first: nothing is written or checked for this IR while one of its files waits for its owner.
      for (const unit of open) {
        const record = hand!.files[unit.path]!;
        outcome.units.push({ unit: unit.id, path: unit.path, how: "escalated" });
        (outcome.escalations ??= []).push({ unit: unit.id, path: unit.path, kind: record.escalation!.kind, default: record.escalation!.default });
      }
      outcome.status = "needs-human";
      return outcome;
    }
    for (const unit of models) {
      const state = stateOf(this.ws, this.plan, this.lock, unit);
      if (hand && (state === "person" || state === "needs-revalidation" || state === "in-change")) {
        if (state !== "in-change") this.restamp(unit);
        if (state === "needs-revalidation") renewing.add(unit.id);
        this.held.add(unit.path);
        outcome.units.push({ unit: unit.id, path: unit.path, how: state === "in-change" ? "in-change" : "person" });
        continue;
      }
      // A seed that gave way to the IR is written again from its bytes, and what the model changes outside the change blocks.
      if (hand?.files[unit.path]?.status === "stale") seeds.add(unit.id);
      if (state === "revalidate" && !this.coldFor(unit)) {
        this.restamp(unit);
        revalidating.add(unit.id);
        outcome.units.push({ unit: unit.id, path: unit.path, how: "revalidated", ...(this.lock.files[unit.path]?.model ? { model: this.lock.files[unit.path]!.model! } : {}) });
        continue;
      }
      if (state === "current" && !this.coldFor(unit)) {
        // The inputs of the unit are the same; a new version of the IR changes only the header.
        if (this.restamp(unit)) recordModelUnit(this.ws, this.plan, this.lock, unit, this.lock.files[unit.path]?.model ?? this.modelOf("implementer"), this.lock.files[unit.path]?.input, provenanceOf(this.lock.files[unit.path]));
        outcome.units.push({ unit: unit.id, path: unit.path, how: "current", ...(this.lock.files[unit.path]?.model ? { model: this.lock.files[unit.path]!.model! } : {}) });
        continue;
      }
      const cached = cachePath(this.ctx.root, unit.key);
      if (existsSync(cached) && !this.coldFor(unit)) {
        const entry = JSON.parse(readFileSync(cached, "utf8")) as { content: string; model: string } & Provenance;
        this.provenance.set(unit.id, provenanceOf(entry));
        writeText(fileOf(this.ws, this.plan, unit), entry.content);
        this.restamp(unit);
        outcome.units.push({ unit: unit.id, path: unit.path, how: "cache", model: entry.model });
        continue;
      }
      // What a model wrote for the inputs before these: on disk while it is stale, set aside once its stub took its place.
      const aside = previousPath(this.ctx.root, this.plan.target, unit.path);
      // A cold generation starts from nothing: the proof is that the IR suffices.
      const old = this.coldFor(unit) ? undefined : state === "stale" ? read(this.ws, this.plan, unit) : existsSync(aside) ? readFileSync(aside, "utf8") : undefined;
      if (old) previous.set(unit.id, old);
      const written = await this.write(unit, old);
      if (written.gap) {
        outcome.gap = written.gap;
        outcome.status = "gap";
        return outcome;
      }
      this.put(unit, written.content!);
      fresh++;
      outcome.units.push({ unit: unit.id, path: unit.path, how: "model", model: this.modelOf("implementer") });
    }

    const limits = this.ws.config!["limits"] as Obj;
    let check = await this.check(ir);
    // Checked again on the bytes they have and failed: they are stale, and are written again as stale units are. No repair of the old bytes.
    if (!check.ok && revalidating.size > 0) {
      for (const unit of models.filter((u) => revalidating.has(u.id))) {
        const old = read(this.ws, this.plan, unit);
        if (old) previous.set(unit.id, old);
        const written = await this.write(unit, old);
        if (written.gap) {
          outcome.gap = written.gap;
          outcome.status = "gap";
          return outcome;
        }
        this.put(unit, written.content!);
        fresh++;
        const at = outcome.units.findIndex((u) => u.unit === unit.id);
        outcome.units[at] = { unit: unit.id, path: unit.path, how: "model", model: this.modelOf("implementer") };
      }
      revalidating.clear();
      check = await this.check(ir);
    }
    // A person's code checked again under a new key and failed: the IR wins over a seed, and a unit escalates.
    if (!check.ok && renewing.size > 0) {
      const at = this.ctx.now().toISOString();
      for (const unit of models.filter((u) => renewing.has(u.id))) {
        const record = hand!.files[unit.path]!;
        const old = read(this.ws, this.plan, unit) ?? "";
        previous.set(unit.id, old);
        this.held.delete(unit.path);
        const problems = check.problems.slice(0, 20).map((p) => `${p.file ?? "(build)"}${p.line ? `:${p.line}` : ""}: ${p.message}`);
        if (record.rung === "seed") {
          record.status = "stale";
          record.events.push({ at, event: "stale", key: unit.key, stage: check.stage, problems });
          seeds.add(unit.id);
        } else {
          record.status = "escalated";
          record.escalation = { kind: "contract", at, ...(check.stage ? { stage: check.stage } : {}), problems, options: ["keep", "accept", "adapt"], default: "adapt" };
          record.events.push({ at, event: "escalated", key: unit.key, stage: check.stage, problems });
          escalating.add(unit.id);
        }
        saveHand(this.ws.root, this.plan.target, hand!);
        const written = await this.write(unit, old);
        if (written.gap) {
          outcome.gap = written.gap;
          outcome.status = "gap";
          this.settleEscalations(models, escalating, outcome, false, hand);
          return outcome;
        }
        this.put(unit, written.content!);
        fresh++;
        const index = outcome.units.findIndex((u) => u.unit === unit.id);
        outcome.units[index] = { unit: unit.id, path: unit.path, how: record.rung === "seed" ? "model" : "proposal", model: this.modelOf("implementer") };
      }
      renewing.clear();
      check = await this.check(ir);
    }
    const triage = triageOf(check, new Set(models.map((u) => normalize(u.path))));
    if (triage) {
      outcome.check = check;
      outcome.triage = triage;
      outcome.status = "needs-human";
      this.settleEscalations(models, escalating, outcome, false, hand);
      return outcome;
    }
    if (!check.ok) check = await this.repair(ir, "implementer", (limits["implementerAttempts"] as number | undefined) ?? 3, check, outcome);
    if (!check.ok && !outcome.gap && !outcome.defect) check = await this.repair(ir, "escalationImplementer", (limits["escalationAttempts"] as number | undefined) ?? 2, check, outcome);
    outcome.check = check;
    outcome.status = outcome.gap ? "gap" : outcome.defect ? "test-defect" : check.ok ? "done" : "needs-human";
    this.settleEscalations(models, escalating, outcome, check.ok, hand);
    if (!check.ok) return outcome;

    // What passed is what the key gives from now on.
    const at = this.ctx.now().toISOString();
    for (const unit of models) {
      // An escalated unit stands as its stub until its owner decides.
      if (escalating.has(unit.id)) continue;
      const how = outcome.units.find((u) => u.unit === unit.id);
      if (how?.how === "in-change") continue;
      if (how?.how === "person") {
        // A person's bytes: never cached as a model's output. Checked again under a new key and passed: renewed by a program, no escalation.
        if (renewing.has(unit.id)) {
          const record = hand!.files[unit.path]!;
          this.lock.files[unit.path] = { ...this.lock.files[unit.path]!, validatedUnder: unit.key, ...(unit.inputs ? { inputs: unit.inputs, process: unit.process! } : {}) };
          record.key = unit.key;
          record.events.push({ at, event: "renewed", key: unit.key, evidence: { stage: "test", tests: check.tests.length, passed: check.tests.filter((t) => t.passed).length } });
          how.how = "renewed";
        }
        this.remember(unit);
        continue;
      }
      const model = how?.model ?? this.modelOf("implementer");
      // A unit checked again, or current, keeps the key it was generated under (D1, 0071): it is validated under this one.
      // Bytes that stayed (current, revalidated) keep the provenance they had.
      const provenance = this.provenance.get(unit.id) ?? provenanceOf(this.lock.files[unit.path]);
      recordModelUnit(this.ws, this.plan, this.lock, unit, model, revalidating.has(unit.id) || how?.how === "current" ? this.lock.files[unit.path]?.input : undefined, provenance);
      writeText(cachePath(this.ctx.root, unit.key), JSON.stringify({ content: read(this.ws, this.plan, unit), model, ...provenance }));
      rmSync(previousPath(this.ctx.root, this.plan.target, unit.path), { force: true });
      const old = previous.get(unit.id);
      const outside: string[] = [];
      if (old) {
        const [before, after] = [regionsOf(old), regionsOf(read(this.ws, this.plan, unit) ?? "")];
        const oldSlice = this.sliceMemory(unit);
        for (const [region, text] of before) {
          if (after.get(region) !== undefined && after.get(region) !== text && oldSlice && !oldSlice.changed.includes(region)) {
            (outcome.outside ??= []).push({ unit: unit.id, region });
            outside.push(region);
          }
        }
      }
      if (seeds.has(unit.id) && hand?.files[unit.path]) {
        const record = hand.files[unit.path]!;
        if (outside.length > 0) {
          // On a seed, a region the model changed outside its changed element blocks: the expert's code is not rewritten in silence.
          record.status = "escalated";
          record.escalation = { kind: "outside", at, problems: outside.map((r) => `the region ${r} changed although its element did not`), regions: outside, options: ["accept", "adapt"], default: "adapt" };
          record.events.push({ at, event: "escalated", kind: "outside", regions: outside });
          (outcome.escalations ??= []).push({ unit: unit.id, path: unit.path, kind: "outside", default: "adapt" });
          outcome.status = "needs-human";
        } else {
          // The IR won and the model's file keeps nothing it was not asked to change: it is the engine's from now on.
          delete hand.files[unit.path];
          hand.retired.push({ ...record, events: [...record.events, { at, event: "superseded", by: "implementer" }] });
        }
      }
      this.remember(unit);
    }
    if (hand && (seeds.size > 0 || renewing.size > 0)) saveHand(this.ws.root, this.plan.target, hand);
    void fresh;
    writeLock(this.ws, this.plan, this.lock);
    return outcome;
  }

  /**
   * An escalated unit: what the implementer wrote from the person's bytes is put aside as the proposal, its stub goes into
   * the tree, and the owner decides (keep, accept, adapt) with a default: accept when the proposal passed, else adapt.
   */
  private settleEscalations(models: readonly Unit[], escalating: ReadonlySet<string>, outcome: IrOutcome, passed: boolean, hand: HandFile | undefined): void {
    if (escalating.size === 0 || !hand) return;
    for (const unit of models.filter((u) => escalating.has(u.id))) {
      const record = hand.files[unit.path]!;
      const proposal = read(this.ws, this.plan, unit) ?? "";
      writeText(proposalPath(this.ws.root, this.plan.target, unit.path), proposal);
      writeText(fileOf(this.ws, this.plan, unit), unit.content);
      this.lock.files[unit.path] = { ...entryOf(this.plan, unit, unit.content), input: "stub", validatedUnder: "stub" };
      record.escalation = { ...record.escalation!, proposal: this.ws.rel(proposalPath(this.ws.root, this.plan.target, unit.path)), proposalPasses: passed, default: passed ? "accept" : "adapt" };
      (outcome.escalations ??= []).push({ unit: unit.id, path: unit.path, kind: "contract", default: record.escalation.default });
    }
    saveHand(this.ws.root, this.plan.target, hand);
    writeLock(this.ws, this.plan, this.lock);
    outcome.status = outcome.status === "done" ? "needs-human" : outcome.status;
  }

  /** The slice a file was last written from, kept beside the cache: what tells which elements changed since. */
  private slicePath(unit: Unit): string {
    return join(new Paths(this.ctx.root).dir, "cache", "slices", `${sha256(`${this.plan.target}/${unit.path}`).slice(7, 27)}.json`);
  }

  private remember(unit: Unit): void {
    writeText(this.slicePath(unit), JSON.stringify(unit.slice ?? {}));
  }

  /** The IDs whose part of the slice differs from the one remembered. */
  private sliceMemory(unit: Unit): { changed: string[] } | undefined {
    const path = this.slicePath(unit);
    if (!existsSync(path)) return undefined;
    const old = JSON.parse(readFileSync(path, "utf8")) as Obj;
    const index = (slice: unknown, into: Map<string, string>): void => {
      if (Array.isArray(slice)) slice.forEach((item) => index(item, into));
      else if (slice !== null && typeof slice === "object") {
        const o = slice as Obj;
        if (typeof o["id"] === "string") into.set(o["id"], JSON.stringify(o));
        Object.values(o).forEach((item) => index(item, into));
      }
    };
    const [before, after] = [new Map<string, string>(), new Map<string, string>()];
    index(old, before);
    index(unit.slice, after);
    return { changed: [...after].filter(([id, text]) => before.get(id) !== text).map(([id]) => id) };
  }
}

/** Generates the code of a target from the frozen IR files: programs first, then the implementer, IR by IR. */
export async function generate(ctx: GateContext, target: string, only?: string, exec?: Exec, options: { cold?: boolean; coldUnits?: ReadonlySet<string> } = {}): Promise<GenerateResult> {
  const implementer = new Implementer(ctx, target, exec, options);
  const { plan, ws } = implementer;
  if (only && !plan.files.some((f) => f.id === only)) throw new Error(`${only} is not a frozen IR the pack ${target} generates`);
  // The delivery chosen (M17): a config that says another form than the approved brief writes nothing.
  const choice = deliveryChoiceProblems(ws).filter((d) => d.ruleId === "delivery/mismatch" ? d.message.startsWith(`delivery.${target} `) : d.message.includes(` on ${target} `));
  if (choice.length > 0) throw new Error(choice.map((d) => `${d.ruleId}: ${d.message}`).join("; "));
  const done = materialize(ws, plan);
  implementer.lock = done.lock;
  const irs: IrOutcome[] = [];
  const stopped = new Set<string>();
  for (const file of plan.files) {
    if (only && file.id !== only) continue;
    // An IR whose provider stopped on a gap waits for it; the others go on.
    const waits = asArray<Obj>(file.data["requires"]).find((r) => stopped.has(r["ir"]));
    if (waits) {
      irs.push({ ir: file.id, status: "skipped", units: [], attempts: [] });
      stopped.add(file.id);
      continue;
    }
    const started = performance.now();
    const outcome = await implementer.implement(file.id);
    outcome.durationMs = Math.round(performance.now() - started);
    if (outcome.status !== "done") stopped.add(file.id);
    irs.push(outcome);
  }
  const result: GenerateResult = { target, root: plan.root, written: done.changed, removed: done.removed, irs, waiting: plan.waiting, ok: irs.every((o) => o.status === "done") };
  writeYaml(join(new Paths(ctx.root).dir, "reports", `generate-${target}.yaml`), JSON.parse(JSON.stringify({ at: ctx.now().toISOString(), ...result })), "What sherpa generate last did. Written by the engine.");
  return result;
}
