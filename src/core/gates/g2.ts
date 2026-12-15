import { handEdited } from "../ir/operations.js";
import { mutationReport } from "../interpreter/mutate.js";
import { existsSync, readFileSync, statSync } from "node:fs";
import { basename, join } from "node:path";
import { toMarkdown } from "../projections/markdown.js";
import { parse, stringify } from "yaml";
import { runEvents } from "../metrics.js";
import { usesWire } from "../generate/view.js";
import { hasErrors, type Diagnostic } from "../diagnostics.js";
import { runScenarios } from "../interpreter/run.js";
import { checkFile } from "../ir/checks.js";
import { irHash } from "../ir/link.js";
import { elementIds, originText, sourcedElements } from "../ir/provenance.js";
import { DATA_RULE, containsQuote, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { loadBrief, overdueQuestions, statements, type Brief } from "../spec/brief.js";
import { loadLog, logKept, type DecisionLog } from "../spec/decisions.js";
import { assumedDefaults } from "../questions.js";
import { lockedProblems } from "../spec/scenarios.js";
import { asArray, hashOf, type Obj } from "../util.js";
import { rulesFor, Workspace, type IrFile } from "../workspace.js";
import { GREEN_LIGHT, findGreenLight, loadApprovals } from "./approvals.js";
import { briefConfirmed } from "./confirmations.js";
import { judged } from "./samples.js";
import { TRACE_SCHEMA } from "./g1.js";
import { advisory, blocking, escalated, mergeFindings, settle, waitingOnPerson, type Finding, type Flag } from "./findings.js";
import { gateOf, type GateContext, type GateResult, type LayerResult } from "./gate.js";
import { riskReview } from "./risk.js";
import { behaviorPacket, renderPacket } from "../packets/behavior.js";
import { lintPacket } from "../packets/lint.js";
import { Words } from "../packets/words.js";

const RULE_SCHEMA = {
  type: "object",
  required: ["subjects"],
  properties: {
    subjects: {
      type: "array",
      items: {
        type: "object",
        required: ["element", "verdict", "quote", "reason"],
        properties: { element: { type: "string" }, verdict: { type: "string", enum: ["complies", "breaks"] }, quote: { type: "string" }, reason: { type: "string" } },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

const FACT_SCHEMA = {
  type: "object",
  required: ["verdict", "quote", "reason"],
  properties: { verdict: { type: "string", enum: ["supported", "partial", "not_supported"] }, quote: { type: "string" }, reason: { type: "string" } },
  additionalProperties: false,
};

const COVERAGE_SCHEMA = {
  type: "object",
  required: ["covered", "elements", "place", "reason"],
  properties: { covered: { type: "boolean" }, elements: { type: "array", items: { type: "string" } }, place: { type: "string" }, reason: { type: "string" } },
  additionalProperties: false,
};

/** The kinds coverage is asked of (S2-03, J-2): a feature, and the domain and port files for the brief statements they carry. */
const COVERED_KINDS = new Set(["feature", "domain", "port"]);

/** What the probe answers. The screens and states it may name are those of the file, so a prediction is an ID and nothing else. */
const probeSchema = (screens: string[], states: string[]): Obj => ({
  type: "object",
  required: ["guesses", "predictions"],
  properties: {
    guesses: {
      type: "array",
      items: {
        type: "object",
        required: ["element", "checked", "question", "observable", "blocking"],
        // `checked`: the rule or line looked at, and why it does not settle the point; `observable`: the two behaviors, or why there are none (0162).
        properties: { element: { type: "string" }, checked: { type: "string" }, question: { type: "string" }, observable: { type: "string" }, blocking: { type: "boolean" } },
        additionalProperties: false,
      },
    },
    predictions: {
      type: "array",
      items: {
        type: "object",
        required: ["scenario", "steps"],
        properties: {
          scenario: { type: "string" },
          steps: {
            type: "array",
            items: {
              type: "object",
              required: ["step", "screen", "state"],
              properties: { step: { type: "integer" }, screen: screens.length > 0 ? { type: "string", enum: screens } : { type: "string" }, state: states.length > 0 ? { type: "string", enum: states } : { type: "string" } },
              additionalProperties: false,
            },
          },
        },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
});

interface Subject {
  ws: Workspace;
  file: IrFile;
  hash: string;
  log?: DecisionLog;
  brief?: Brief;
  /** The file and what it requires, as the texts a reviewer reads. */
  texts: { source: string; text: string }[];
  ids: Set<string>;
}

function keyOf(file: IrFile, path: (string | number)[]): string {
  const parts: string[] = [];
  let at: unknown = file.data;
  for (const segment of path) {
    at = (at as Obj)[segment as string];
    parts.push(typeof segment === "number" ? String((at as Obj)?.["id"] ?? segment) : segment);
  }
  return parts.join(".") || file.id;
}

function claim(element: Obj): string {
  const scalars = Object.entries(element).filter(([key, value]) => key !== "id" && (typeof value === "string" || typeof value === "number" || typeof value === "boolean"));
  return stringify({ id: element["id"], ...Object.fromEntries(scalars) }, { lineWidth: 0 }).trim();
}

function subjectOf(ws: Workspace, file: IrFile): Subject {
  const log = file.data["log"] ? loadLog(ws.root, file.data["log"]) : undefined;
  const brief = log?.brief ? loadBrief(ws.root, log.brief) : undefined;
  const texts = [{ source: file.path, text: file.source.text }];
  const ids = elementIds(file);
  ids.add(file.id);
  // A frozen file and its frozen copy are the same version: read once.
  const seen = new Set([`${file.id}@${file.version}`]);
  const visit = (of: IrFile): void => {
    for (const requirement of asArray<Obj>(of.data["requires"])) {
      const provider = ws.providerOf(of, requirement);
      if (!provider || seen.has(`${provider.id}@${provider.version}`)) continue;
      seen.add(`${provider.id}@${provider.version}`);
      texts.push({ source: provider.path, text: provider.source.text });
      for (const id of elementIds(provider)) ids.add(id);
      visit(provider);
    }
  };
  const read: IrFile[] = [file];
  const collect = (of: IrFile): void => {
    for (const requirement of asArray<Obj>(of.data["requires"])) {
      const provider = ws.providerOf(of, requirement);
      if (provider && !read.includes(provider)) {
        read.push(provider);
        collect(provider);
      }
    }
  };
  collect(file);
  visit(file);
  // The assets the files bind are part of what they say: the words of their texts, their tokens. Text files only, and not large ones.
  for (const asset of read.flatMap((f) => asArray<Obj>(f.data["assets"]))) {
    if (texts.some((t) => t.source === String(asset["path"]))) continue;
    const path = join(ws.root, String(asset["path"]));
    if (!existsSync(path) || statSync(path).size > 64_000 || !/\.(csv|json|ya?ml|md|txt)$/.test(path)) continue;
    texts.push({ source: String(asset["path"]), text: readFileSync(path, "utf8") });
  }
  return { ws, file, hash: irHash(file.data), ...(log ? { log } : {}), ...(brief ? { brief } : {}), texts, ids };
}

/** What must hold before the reviewers of G2 look at a file, beyond the checks of the file itself. */
function preconditions(ctx: GateContext, s: Subject): Diagnostic[] {
  const { ws, file } = s;
  const out: Diagnostic[] = [];
  const add = (path: (string | number)[], rule: string, message: string) => out.push(file.source.finding(path, rule, message));
  if (!s.log) add(["log"], "gate/brief", "the file names no decision log, so it has no brief that passed G1");
  else if (!s.log.brief) add(["log"], "gate/brief", `the decision log ${s.log.log} names no brief`);
  else if (!s.brief) add(["log"], "gate/brief", `there is no brief ${s.log.brief}`);
  else {
    out.push(...s.brief.diagnostics);
    if (s.brief.diagnostics.length === 0) {
      if (!briefConfirmed(ws.root, s.brief.id, s.brief.hash)) add(["log"], "gate/g1", `the brief ${s.brief.id} has not passed G1 as it is now (its programs, and a person's confirmation in a flow); nothing downstream starts before that`);
      out.push(...overdueQuestions(ws.root, s.brief, "G2"));
    }
  }
  if (s.log) {
    for (const approval of loadApprovals(ws.root)) {
      const mark = approval.decisions;
      if (mark?.log === s.log.log && !logKept(s.log, mark)) add(["log"], "decisions/rewritten", `an entry of the decision log ${s.log.log} that the approval ${approval.id} saw was edited or removed; the log is append-only`);
    }
  }
  asArray<Obj>(file.data["requires"]).forEach((requirement, i) => {
    const provider = ws.providerOf(file, requirement);
    if (provider && provider.data["status"] !== "frozen") add(["requires", i, "ir"], "freeze/provider", `${provider.id} ${provider.version} is not frozen; an IR is frozen after what it requires`);
  });
  return out;
}

async function verify(ctx: GateContext, s: Subject, downgraded: Obj[]): Promise<Flag[]> {
  const runner = ctx.runner!;
  const { ws, file } = s;
  const flags: Flag[] = [];
  const scope = { gate: "G2", ir: file.id } as const;
  const whole = s.texts.map((t) => quoted(t.source, t.text)).join("\n\n");

  // Each documented fact against its excerpt.
  for (const sourced of sourcedElements(file).filter((e) => e.origin["type"] === "documentation")) {
    const citation = asArray<Obj>(file.data["citations"]).find((c) => c["id"] === sourced.origin["ref"]);
    if (!citation) continue;
    const key = keyOf(file, sourced.path);
    const raised = await judged<{ verdict: string; quote: string; reason: string }>(
      runner,
      {
        role: "verifier",
        label: `g2.fact:${file.id}:${key}`,
        ...scope,
        system: [{ text: `${prompt("verify-fact")}\n\n${DATA_RULE}`, cache: true }],
        messages: [{ role: "user", content: `The assertion:\n\n${quoted(`${file.path}#${key}`, claim(sourced.element))}\n\nThe excerpt, from ${citation["url"]} (${citation["version"]}):\n\n${quoted(`citation ${citation["id"]}`, citation["excerpt"])}` }],
        output: { schema: FACT_SCHEMA },
      },
      (result) =>
        result.output.verdict === "supported" && containsQuote(citation["excerpt"], result.output.quote)
          ? []
          : [
              {
                id: `g2.unsupported:${key}`,
                check: "g2.fact",
                layer: "verifier",
                element: sourced.id,
                message: `the excerpt of ${citation["id"]} does not support ${key} (${result.output.verdict}): ${result.output.reason} It is downgraded to an assumption.`,
                evidence: { kind: "check", detail: `no words of the excerpt of ${citation["id"]} were found that support the assertion` },
                blocks: false,
                verified: true,
              },
            ],
    );
    for (const { flag, result } of raised) {
      // Not supported by its source: no longer a documented fact, but an assumption a person approves or rejects.
      downgraded.push({ element: key, statement: sourced.element["description"] ?? sourced.element["title"], was: `documented fact, citation ${citation["id"]}`, verdict: result.output.verdict, reason: result.output.reason });
      flags.push(flag);
    }
  }

  // Each spec-side team rule in its own call. What the brief puts out of scope is checked the same way.
  const rules = rulesFor(ws.rules, "spec", file.id).map((r) => ({ id: r.id, statement: r.statement }));
  const excluded = s.brief ? statements(s.brief.data).filter((x) => x.section === "outOfScope").map((x) => ({ id: x.id, statement: `The specification must not provide this, which the brief puts out of scope: ${x.statement}` })) : [];
  for (const rule of [...rules, ...excluded]) {
    const known = elementIds(file);
    const raised = await judged<{ subjects: Obj[] }>(
      runner,
      {
        role: "verifier",
        label: `g2.rule:${file.id}:${rule.id}`,
        ...scope,
        system: [{ text: `${prompt("verify-rule")}\n\n${DATA_RULE}`, cache: true }, { text: `The file:\n\n${quoted(file.path, file.source.text)}`, cache: true }],
        messages: [{ role: "user", content: `The rule ${rule.id}:\n\n${quoted(`rule ${rule.id}`, rule.statement)}` }],
        output: { schema: RULE_SCHEMA },
      },
      (result) =>
        result.output.subjects
          .filter((x) => x["verdict"] === "breaks")
          .map((subject) => {
            // A reader may write the id with the screen before it, as in `NoteList.loadError`.
            const last = String(subject["element"]).split(/[.#/]/).at(-1)!;
            const v: Obj = { ...subject, element: known.has(subject["element"]) || !known.has(last) ? subject["element"] : last };
            return {
              id: `g2.rule:${rule.id}:${v["element"]}`,
              check: "g2.rule",
              layer: "verifier" as const,
              element: v["element"],
              message: `${v["element"]} breaks ${rule.id}: ${v["reason"]}`,
              evidence: { kind: "quote" as const, quote: v["quote"], source: file.path },
              blocks: true,
              verified: known.has(v["element"]) && containsQuote(file.source.text, v["quote"]),
              ...(known.has(v["element"]) ? {} : { why: "element-not-own" as const }),
            };
          }),
    );
    flags.push(...raised.map((r) => r.flag));
  }

  // Coverage from the brief to the IR: asked of a feature, a domain or a port file, with everything it requires (S2-03, J-2).
  // The judge names the element where a statement is specified, or should be (its place): a gap is a question at that element.
  if (COVERED_KINDS.has(file.kind) && s.brief) {
    const own = elementIds(file);
    for (const requirement of statements(s.brief.data).filter((x) => x.section !== "outOfScope")) {
      const brief = s.brief;
      const raised = await judged<{ covered: boolean; elements: string[]; place: string; reason: string }>(
        runner,
        {
          role: "verifier",
          label: `g2.coverage:${file.id}:${requirement.id}`,
          ...scope,
          system: [{ text: `${prompt("verify-coverage")}\n\n${DATA_RULE}`, cache: true }, { text: `The files:\n\n${whole}`, cache: true }],
          messages: [{ role: "user", content: `The requirement ${requirement.id}:\n\n${quoted(`brief ${brief.id}#${requirement.id}`, requirement.statement)}` }],
          output: { schema: COVERAGE_SCHEMA },
        },
        (result) => {
          const { covered, elements, reason } = result.output;
          if (covered && elements.length > 0 && elements.every((e) => s.ids.has(e))) return [];
          // The place, when it is an element of the files; else the file. A statement that asks nothing of a domain or port file
          // (no place) is not its gap: the feature's coverage asks it.
          const place = s.ids.has(result.output.place) ? result.output.place : undefined;
          if (!place && file.kind !== "feature") return [];
          const element = place ?? file.id;
          const elsewhere = place !== undefined && !own.has(place);
          return [
            {
              id: `g2.uncovered:${requirement.id}:${element}`,
              check: "g2.coverage",
              layer: "verifier",
              element,
              message: `${requirement.id} of the brief is not shown to be covered${place ? ` at ${place}` : ""}: ${covered ? `the elements named (${elements.join(", ") || "none"}) are not all in the files` : reason}`,
              evidence: { kind: "check", detail: `no existing elements were named that cover ${requirement.id}: “${requirement.statement}”` },
              blocks: false,
              verified: true,
              ...(elsewhere ? { why: "element-not-own" as const } : {}),
            },
          ];
        },
      );
      flags.push(...raised.map((r) => r.flag));
    }
  }

  // Coverage from the IR back to its sources: each element against the text its origin names.
  for (const sourced of sourcedElements(file)) {
    if (sourced.origin["type"] === "documentation" || sourced.origin["type"] === "assumption") continue;
    const source = originText(ws, file, s.log, sourced.origin);
    if (source === undefined) continue;
    const key = keyOf(file, sourced.path);
    const named = sourced.origin["ref"] ?? asArray(sourced.origin["premises"]).join(", ");
    const raised = await judged<{ supported: boolean; quote: string; reason: string }>(
      runner,
      {
        role: "verifier",
        label: `g2.trace:${file.id}:${key}`,
        ...scope,
        system: [{ text: `${prompt("verify-trace")}\n\n${DATA_RULE}`, cache: true }],
        messages: [{ role: "user", content: `The statement, an element of a specification:\n\n${quoted(`${file.path}#${key}`, claim(sourced.element))}\n\nThe source, ${sourced.origin["type"]} ${named}:\n\n${quoted(`${sourced.origin["type"]} ${named}`, source)}` }],
        output: { schema: TRACE_SCHEMA },
      },
      (result) =>
        result.output.supported && containsQuote(source, result.output.quote)
          ? []
          : [
              {
                id: `g2.untraced:${key}`,
                check: "g2.trace",
                layer: "verifier",
                element: sourced.id,
                message: `${key} is not shown to follow from ${sourced.origin["type"]} ${named}: ${result.output.supported ? "the quote given is not in the source" : result.output.reason}`,
                evidence: { kind: "check", detail: `no words of ${sourced.origin["type"]} ${named} were found that support the element` },
                blocks: false,
                verified: true,
              },
            ],
    );
    flags.push(...raised.map((r) => r.flag));
  }
  return flags;
}

function probeInputs(file: IrFile): Obj[] {
  return asArray<Obj>(file.data["scenarios"]).map((scenario) => ({
    scenario: scenario["id"],
    start: scenario["start"],
    ports: asArray<Obj>(scenario["ports"]).map(({ expect: _expect, ...answer }) => answer),
    // Step 0 is the start; each event after it is one step. A prediction is asked for after each.
    steps: [{ step: 0, start: scenario["start"] }, ...asArray<Obj>(scenario["steps"]).filter((step) => step["send"] !== undefined).map((step, i) => ({ step: i + 1, send: step["send"], ...(step["with"] ? { with: step["with"] } : {}) }))],
  }));
}

/**
 * The implementer-proxy probe: the implementer's model reads the file with each target's pack, lists what it
 * would have to guess and predicts every scenario. It runs twice. Two runs that predict differently show an
 * ambiguity; a prediction the core does not compute shows a reading the IR allows and should not.
 */
async function probe(ctx: GateContext, s: Subject): Promise<{ flags: Flag[]; diagnostics: Diagnostic[] }> {
  const runner = ctx.runner!;
  const { ws, file } = s;
  const flags: Flag[] = [];
  const diagnostics: Diagnostic[] = [];
  const targets = asArray<string>(ws.config?.["targets"]);
  const inputs = probeInputs(file);
  const computed = new Map(
    (file.kind === "feature" ? runScenarios(ws, file) : []).map((r) => [r.id, r.records.filter((rec) => rec.action.kind !== "expect").map((rec) => `${rec.screen}/${rec.state}`)]),
  );
  const guesses = new Map<string, { questions: Set<string>; checked: Set<string>; blocking: number; by: Set<string> }>();
  let calls = 0;
  const screens = asArray<Obj>(file.data["screens"]);
  const schema = probeSchema(
    screens.map((sc) => sc["id"] as string),
    [...new Set(screens.flatMap((sc) => asArray<Obj>(sc["viewState"]?.["states"]).map((st) => st["id"] as string)))],
  );

  for (const target of targets) {
    const pack = ws.packs.get(target);
    if (!pack) {
      diagnostics.push(file.source.finding([], "probe/pack", `the target ${target} has no pack, so the probe cannot read the file as its implementer will`));
      continue;
    }
    // The probe stands in for the implementer. A composition has no behavior of its own, and where the pack turns it
    // into code with programs alone no model will read it to write code: there is nobody to stand in for.
    const written = asArray<Obj>(pack.manifest["units"]).filter((u) => u["kind"] === file.kind && (u["when"] !== "usesWire" || usesWire(ws, file)));
    if (file.kind === "composition" && written.length > 0 && !written.some((u) => u["writer"] === "model")) {
      diagnostics.push({ ...file.source.finding([], "probe/programs", `the pack of ${target} writes the code of a composition with programs alone (${written.length} unit(s), none by a model), so no implementer reads this file and it is not probed for ${target}`), severity: "information" });
      continue;
    }
    const packText = quoted(`pack ${target}`, readFileSync(join(pack.dir, "pack.yaml"), "utf8"));
    // The implementer's own guide is part of how the pack is read: what it settles is not a guess (report-m9 §8.1.4, 0162).
    const skillPath = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", "implementer.md");
    const skillText = existsSync(skillPath) ? `\n\nThe implementer skill of the target ${target}, which the implementer follows with the pack:\n\n${quoted(`skill ${target}/implementer.md`, readFileSync(skillPath, "utf8"))}` : "";
    const runs: Map<string, string[]>[] = [];
    for (const run of [1, 2]) {
      // Two views of the same file: the YAML, then its Markdown projection. Where they read differently, the file is ambiguous (0057).
      const view = `.sherpa/views/${basename(file.path, ".yaml")}.md`;
      const texts = run === 1 ? s.texts : s.texts.map((t) => (t.source === file.path ? { source: view, text: toMarkdown(file) } : t));
      const under = run === 1 ? file.path : `${view}, the Markdown view of ${file.path}`;
      const result = await runner.call<{ guesses: Obj[]; predictions: Obj[] }>({
        role: "implementerProxy",
        label: `g2.probe:${file.id}:${target}:${run}`,
        gate: "G2",
        ir: file.id,
        system: [
          // The probe's own page of reading rules (0162) comes after the semantics page every role reads; it is not in the implementer's key.
          { text: `${prompt("probe")}\n\n${prompt("ir-semantics")}\n\n${prompt("probe-reading")}\n\n${DATA_RULE}`, cache: true },
          { text: `The pack of the target ${target}:\n\n${packText}${skillText}\n\nThe specification:\n\n${texts.map((t) => quoted(t.source, t.text)).join("\n\n")}`, cache: true },
        ],
        messages: [
          {
            role: "user",
            content:
              `Reading ${run} of 2. The file under review is ${under}; the files it requires are frozen and are given for reference. ` +
              (inputs.length > 0
                ? `The scenarios to work out; give one prediction for each numbered step of each, the start included:\n\n${quoted(`scenarios of ${file.id}`, stringify(inputs, { lineWidth: 0 }))}`
                : "This file has no scenarios of its own, so there is nothing to work out: give no predictions, and list the guesses only."),
          },
        ],
        output: { schema },
      });
      calls++;
      const raised = new Set<string>();
      for (const g of result.output.guesses) {
        const entry = guesses.get(g["element"]) ?? { questions: new Set<string>(), checked: new Set<string>(), blocking: 0, by: new Set<string>() };
        entry.questions.add(g["question"]);
        if (String(g["checked"] ?? "").trim() !== "") entry.checked.add(String(g["checked"]).trim());
        // Each call's own flag, counted once per call: recorded for the person and the harness, never used to decide (0160).
        if (g["blocking"] === true && !raised.has(`${g["element"]}!`)) {
          entry.blocking++;
          raised.add(`${g["element"]}!`);
        }
        entry.by.add(`${target} reading ${run}`);
        guesses.set(g["element"], entry);
      }
      runs.push(
        new Map(
          result.output.predictions.map((p) => {
            const steps = asArray<Obj>(p["steps"]);
            const count = computed.get(p["scenario"])?.length ?? steps.length;
            // By the number of the step, so that a reading that skips or repeats one is compared where it belongs.
            return [p["scenario"] as string, Array.from({ length: count }, (_, i) => steps.find((st) => st["step"] === i)).map((st) => (st ? `${st["screen"]}/${st["state"]}` : "no prediction"))];
          }),
        ),
      );
    }
    for (const [scenario, expected] of computed) {
      const [first, second] = [runs[0]!.get(scenario) ?? [], runs[1]!.get(scenario) ?? []];
      const show = (steps: string[]) => steps.join(" > ") || "nothing";
      if (hashOf(first) !== hashOf(second)) {
        flags.push({
          id: `g2.ambiguous:${target}:${scenario}`,
          check: "g2.probe",
          layer: "probe",
          element: scenario,
          message: `two readings of the file for ${target} predict the scenario ${scenario} differently, so the file is ambiguous there`,
          evidence: { kind: "check", detail: `reading 1: ${show(first)}; reading 2: ${show(second)}; the core computes: ${show(expected)}` },
          blocks: true,
          verified: true,
        });
      } else if (hashOf(first) !== hashOf(expected)) {
        flags.push({
          id: `g2.misread:${target}:${scenario}`,
          check: "g2.probe",
          layer: "probe",
          element: scenario,
          message: `the implementer's model reads the scenario ${scenario} for ${target} differently from the reference semantics`,
          evidence: { kind: "check", detail: `the probe predicts: ${show(first)}; the core computes: ${show(expected)}` },
          blocks: true,
          verified: true,
        });
      }
    }
  }
  // Every guess is a question for a person (0160, 0161): whatever the calls marked blocking, however few raised it, whichever
  // file it names. It holds the freeze until a person answers it (the IR is revised) or dismisses it with what answers it.
  const own = elementIds(file);
  own.add(file.id);
  for (const [element, guess] of guesses) {
    flags.push({
      id: `g2.guess:${element}`,
      check: "g2.probe",
      layer: "probe",
      element,
      message: `the implementer would have to guess at ${element}: ${[...guess.questions].join(" ")}${guess.checked.size > 0 ? ` (checked: ${[...guess.checked].join(" ")})` : ""}`,
      evidence: { kind: "check", detail: `asked by ${[...guess.by].join(", ")}; blocking in ${guess.blocking} of ${calls} call(s); ${own.has(element) ? "the element is in the file" : s.ids.has(element) ? "the element is in a file this one requires, which passed its own gate: answering it means a new version of that file" : "no element of that ID is in the files"}` },
      blocks: true,
      verified: own.has(element),
      question: { calls, raised: guess.by.size, blocking: guess.blocking },
    });
  }
  return { flags, diagnostics };
}

/** What changed since the last frozen version, by element: what the approver reads instead of the whole file. */
/**
 * What one model layer of G2 says about a file, without the gate around it: nothing is stored and no layer below
 * has to pass first. The eval suite of G0 scores these against labels.
 */
export async function inspectG2(ctx: GateContext, irId: string, layer: "verifier" | "probe" | "risk" | "skill" | "write" | "repair" | "diff"): Promise<{ id: string; severity: string; element: string; message: string; question?: Finding["question"] }[]> {
  // The kinds of G0 case that measure other roles than G2's verifier and probe (0077): the same way in, so that G0's engine needs no change.
  if (layer === "skill" || layer === "write" || layer === "repair" || layer === "diff") return (await import("../eval/kinds.js")).inspectKind(ctx, irId, layer);
  return settle(await layerFlags(ctx, irId, layer)).kept.map((f) => ({ id: f.id, severity: f.severity, element: f.element, message: f.message, ...(f.question ? { question: f.question } : {}) }));
}

/**
 * The flags one model layer of G2 raises on a file, before `settle`: what the judges' harness records flag by flag (S0-03).
 * Nothing is stored.
 */
export async function layerFlags(ctx: GateContext, irId: string, layer: "verifier" | "probe" | "risk"): Promise<Flag[]> {
  const ws = Workspace.load(ctx.root);
  const file = ws.file(irId);
  if (!file) throw new Error(`there is no IR ${irId}`);
  if (!ctx.runner) throw new Error("the verifier and the probe need a model");
  const s = subjectOf(ws, file);
  // The high-risk reviewer reads the file with what it requires, as G2 has it read a high-risk file, whatever the file's class.
  if (layer === "risk") return riskReview(ctx, { gate: "G2", ir: irId, artifact: irId, reasons: asArray<string>((file.data["risk"] as Obj | undefined)?.["reasons"]), review: "review-risk-spec", sources: s.texts, known: elementIds(file) });
  return layer === "verifier" ? verify(ctx, s, []) : (await probe(ctx, s)).flags;
}

export function diffOf(ws: Workspace, file: IrFile): Obj {
  const previous = ws.previousFrozen(file.id, file.version);
  if (!previous) return { since: null, note: "first version: everything is new" };
  const index = (of: IrFile) => new Map(sourcedElements(of).filter((e) => e.path.length > 0).map((e) => [keyOf(of, e.path), hashOf(e.element)]));
  const [before, after] = [index(previous), index(file)];
  return {
    since: previous.version,
    added: [...after.keys()].filter((k) => !before.has(k)),
    removed: [...before.keys()].filter((k) => !after.has(k)),
    changed: [...after.keys()].filter((k) => before.has(k) && before.get(k) !== after.get(k)),
  };
}

function statusOf(findings: readonly Finding[]): "pass" | "fail" | "needs-human" {
  return blocking(findings).length > 0 ? "fail" : waitingOnPerson(findings).length > 0 ? "needs-human" : "pass";
}

/**
 * Whether G2 stops at a layer: on a block, or on what a person must decide past the rounds. A layer that only asks a person
 * about findings that do not block goes on, so that one review asks every question at once (S2-02).
 */
function stops(findings: readonly Finding[]): boolean {
  return blocking(findings).length > 0 || escalated(findings).length > 0;
}

/** The file whose element a finding names: the reviewed file's own, or the first other file that has the element (S2-02). */
function ownerOf(ws: Workspace, file: IrFile, element: string): string {
  if (elementIds(file).has(element)) return file.id;
  return ws.files.find((f) => f.id !== file.id && elementIds(f).has(element))?.id ?? file.id;
}

/**
 * G2, the gate that freezes an IR file: deterministic checks, the verifier, the implementer-proxy probe,
 * the risk-based review of a high-risk file and the approval of a person.
 */
export async function runG2(ctx: GateContext, irId: string): Promise<GateResult> {
  const ws = Workspace.load(ctx.root);
  const file = ws.file(irId);
  if (!file) {
    if (hasErrors(ws.diagnostics)) return gateOf("G2", irId, "", [{ layer: 1, name: "deterministic", status: "fail", diagnostics: ws.diagnostics, findings: [] }]);
    throw new Error(`there is no IR ${irId}`);
  }
  const s = subjectOf(ws, file);
  const layers: LayerResult[] = [];
  const rounds = ((ws.config?.["limits"] as Obj | undefined)?.["findingRounds"] as number | undefined) ?? 2;

  // Another IR file that is broken does not stop this one, unless this one requires it. Anything else that is broken stops every gate.
  const foreign = (d: Diagnostic) => d.file.startsWith(".sherpa/ir/") && !s.texts.some((t) => t.source === d.file);
  const diagnostics = [...ws.diagnostics.filter((d) => d.severity === "error" && !foreign(d)), ...checkFile(ws, file), ...preconditions(ctx, s)];
  // Only engine operations write a draft: one that is not the end of its recorded chain was edited outside the engine.
  const edited = file.data["status"] === "frozen" ? undefined : handEdited(ctx.root, file.path, file.source.text);
  if (edited) diagnostics.push(file.source.finding([], "ir/hand-edited", `${edited}. Change a draft through the engine (sherpa ir write, the reviser), or replay its log (sherpa ir replay)`));
  // A scenario a person approved is locked: no patch changes or removes it (0055).
  if (file.kind === "feature" && file.data["status"] !== "frozen") for (const p of lockedProblems(ws, file)) diagnostics.push(file.source.finding(p.index >= 0 ? ["scenarios", p.index] : ["scenarios"], "scenario/locked", p.message));
  // Do the scenarios notice a small change to the IR? Asked only of an IR that is otherwise sound.
  const mutation = hasErrors(diagnostics) || asArray(file.data["scenarios"]).length === 0 ? undefined : mutationReport(ws, file);
  if (mutation) {
    const least = ((ws.config?.["limits"] as Obj | undefined)?.["mutationScore"] as number | undefined) ?? 0.8;
    for (const m of mutation.survivors) diagnostics.push(file.source.finding(m.path, "scenario/mutation-survivor", `no scenario notices when ${m.change}`, "warning"));
    if (mutation.score < least) {
      diagnostics.push(file.source.finding(["scenarios"], "scenario/mutation", `the scenarios notice ${mutation.caught} of ${mutation.total - mutation.invalid} small changes to the IR (${(mutation.score * 100).toFixed(0)}%); limits.mutationScore asks for ${(least * 100).toFixed(0)}%. Add scenarios for the changes listed as warnings`));
    }
  }
  layers.push({ layer: 1, name: "deterministic", status: hasErrors(diagnostics) ? "fail" : "pass", diagnostics, findings: [] });
  if (hasErrors(diagnostics)) return gateOf("G2", irId, s.hash, layers);
  if (!ctx.runner) throw new Error("G2 needs a model for its verifier and probe layers");

  const downgraded: Obj[] = [];
  const spent = reviewsSpent(ws, ctx.root, irId);
  // A finding on an element of a required file is asked about that file (S2-02).
  const owned = (flags: Flag[]): Flag[] => flags.map((f) => (f.why === "element-not-own" ? { ...f, about: ownerOf(ws, file, f.element) } : f));
  let findings = mergeFindings(ctx.root, "G2", irId, s.hash, settle(owned(await verify(ctx, s, downgraded))), ["verifier"], rounds, ctx.now(), elementHashOf(file.data), spent);
  const verifier = findings.filter((f) => f.layer === "verifier");
  layers.push({ layer: 2, name: "verifier", status: statusOf(verifier), diagnostics: [], findings: verifier });
  if (stops(verifier)) return gateOf("G2", irId, s.hash, layers);

  const probed = await probe(ctx, s);
  findings = mergeFindings(ctx.root, "G2", irId, s.hash, settle(probed.flags), ["probe"], rounds, ctx.now(), elementHashOf(file.data), spent);
  const guesses = findings.filter((f) => f.layer === "probe");
  const probeStatus = hasErrors(probed.diagnostics) ? "fail" : statusOf(guesses);
  layers.push({ layer: 3, name: "implementer-proxy probe", status: probeStatus, diagnostics: probed.diagnostics, findings: guesses });
  if (probeStatus === "fail" || stops(guesses)) return gateOf("G2", irId, s.hash, layers);

  // The risk-based review: the high-risk reviewer reads a file classified high risk, with what it requires.
  // A developer may raise a level. A lowered level is shown to the person who approves, and a file that was high
  // risk in its last frozen version is still reviewed as high risk: lowering does not skip the review it would remove.
  const risk = file.data["risk"] as Obj;
  const ranks = ["low", "medium", "high"];
  const before = (ws.previousFrozen(file.id, file.version)?.data["risk"] as Obj | undefined)?.["level"] as string | undefined;
  const lowered = before !== undefined && ranks.indexOf(before) > ranks.indexOf(risk["level"]);
  const high = risk["level"] === "high" || (lowered && before === "high");
  let reviewed: Finding[] = [];
  if (high) {
    const flags = await riskReview(ctx, { gate: "G2", ir: irId, artifact: irId, reasons: lowered ? [`high risk in version ${ws.previousFrozen(file.id, file.version)!.version}, lowered to ${risk["level"]} in this one`] : asArray<string>(risk["reasons"]), review: "review-risk-spec", sources: s.texts, known: elementIds(file) });
    findings = mergeFindings(ctx.root, "G2", irId, s.hash, settle(owned(flags)), ["risk"], rounds, ctx.now(), elementHashOf(file.data), spent);
    reviewed = findings.filter((f) => f.layer === "risk");
  }
  layers.push({ layer: 4, name: "risk-based review", status: statusOf(reviewed), diagnostics: [], findings: reviewed, ...(high ? {} : { note: "not required: this file is not high risk" }) });
  if (stops(reviewed)) return gateOf("G2", irId, s.hash, layers);
  // What a person is asked about and has not answered holds the file: no packet is shown before the questions close (S2-02).
  const open = waitingOnPerson(findings);
  if (open.length > 0) {
    layers.push({ layer: 5, name: "green light", status: "needs-human", diagnostics: [], findings: [], note: `a person answers what the judges asked first: ${open.map((f) => f.id).join(", ")} (S2-02)` });
    return gateOf("G2", irId, s.hash, layers);
  }

  // What a person approves: the behavior packet, in words (R1), never the IR text. Its language is checked before it is shown.
  const behavior = behaviorPacket(ws, file, {
    assumptions: [...asArray<Obj>(file.data["assumptions"]).map((a) => ({ statement: String(a["statement"]) })), ...downgraded.map((d) => ({ statement: String(d["statement"] ?? ""), reason: String(d["reason"] ?? "") })), ...assumedDefaults(ctx.root, irId, ctx.now())],
    // The approver also reads the guesses people dismissed, with what answered them (0161).
    findings: [...advisory(findings), ...findings.filter((f) => f.question && f.status === "dismissed")].map((f) => ({ id: f.id, message: f.status === "dismissed" ? `${f.message} A person dismissed it: ${f.rounds.at(-1)?.evidence ?? ""}` : f.message })),
    ...(high ? { review: `the high-risk reviewer read it: ${reviewed.length} finding(s), none blocking` } : {}),
    ...(mutation ? { mutation } : {}),
    highRisk: high,
    ...(lowered ? { lowered: { from: before!, to: risk["level"] } } : {}),
  });
  const packet = behavior as unknown as Obj;
  const language = packetLanguage(ws, file, renderPacket(behavior));
  if (language.length > 0) {
    layers.push({ layer: 5, name: "green light", status: "fail", diagnostics: language, findings: [] });
    return gateOf("G2", irId, s.hash, layers);
  }
  // The person's one approval is the flow's green light (0183): it names this content by its hash. The packet above is what the
  // green light's packet shows of this file.
  const approval = findGreenLight(ctx.root, irId, s.hash);
  layers.push({ layer: 5, name: "green light", status: approval ? "pass" : "needs-human", diagnostics: [], findings: [], ...(approval ? {} : { note: "a flow's green light freezes this file (\"sherpa flow green-light\")" }) });
  const signals = {
    downgraded: downgraded.map((d) => String(d["statement"] ?? "")),
    assumed: assumedDefaults(ctx.root, irId, ctx.now()).map((a) => a.statement),
    ...(mutation ? { mutation: { score: mutation.score, survivors: mutation.survivors.map((m) => [...m.path]) } } : {}),
  };
  return { ...gateOf("G2", irId, s.hash, layers, packet, approval?.id), signals };
}

/**
 * The hash of an element of an IR file, by the name a finding gives it, so that a change to it reopens a person's decision
 * on it. The name is a path of IDs (S0-11, J-21): its first ID is the object of the file with that ID nearest the top (all
 * of them when several are equally near), and each next ID the nearest object with that ID inside the one before. A step
 * whose local ID is also a scenario's is not the scenario. Undefined when the path names nothing.
 */
export function elementHashOf(data: Obj): (element: string) => string | undefined {
  /** The objects with `id` nearest the top of `roots`' subtrees, the roots themselves excluded. */
  const nearest = (roots: unknown[], id: string): unknown[] => {
    let level: unknown[] = roots.flatMap(children);
    while (level.length > 0) {
      const hits = level.filter((node) => !Array.isArray(node) && (node as Obj)["id"] === id);
      if (hits.length > 0) return hits;
      level = level.flatMap(children);
    }
    return [];
  };
  return (element) => {
    let found: unknown[] = [data];
    for (const id of element.split(".")) {
      found = nearest(found, id);
      if (found.length === 0) return undefined;
    }
    return hashOf(found);
  };
}

/** The values directly under a node: an array's items, an object's fields. */
function children(node: unknown): unknown[] {
  if (Array.isArray(node)) return node;
  if (node && typeof node === "object") return Object.values(node as Obj);
  return [];
}

/** The lines of a rendered packet's body that are not in words (R1), as diagnostics that quote the line. */
export function packetLanguage(ws: Workspace, file: IrFile, text: string): Diagnostic[] {
  const lines = text.split("\n");
  return lintPacket(text, new Words(ws, file).ids).map((p) =>
    file.source.finding(
      [],
      "packet/language",
      `line ${p.line} of the packet says ${p.what === "identifier" ? `the identifier ${p.text}` : p.what === "yaml" ? `YAML (${p.text})` : p.what === "cel" ? `an expression (${p.text})` : `a dotted path (${p.text})`}: a packet is in words, identifiers go to its references. The line: "${(lines[p.line - 1] ?? "").trim()}"`,
    ),
  );
}

/**
 * The lines of the packet that the IR's own texts put out of words: the packet built without reviewers' notes, so that what
 * remains is for the reviser to rewrite (0059 §10).
 */
export function irTextLanguage(ws: Workspace, file: IrFile): Diagnostic[] {
  const behavior = behaviorPacket(ws, file, { assumptions: asArray<Obj>(file.data["assumptions"]).map((a) => ({ statement: String(a["statement"]) })), findings: [], highRisk: false });
  return packetLanguage(ws, file, renderPacket(behavior));
}

/**
 * Whether the plan's exit is reached for the version of an IR under review: G2 has reviewed it with its models `limits.g2Reviews`
 * times (default 3), or the reviser has asked `limits.reviserQuestions` questions about it (default 8), since the last green
 * light that named the IR (0183). Then every blocking finding still open goes to a person, with this text as the reason (0059 §14).
 */
export function reviewsSpent(ws: Workspace, root: string, irId: string): string | undefined {
  const limits = (ws.config?.["limits"] as Obj | undefined) ?? {};
  const maxReviews = (limits["g2Reviews"] as number | undefined) ?? 3;
  const maxQuestions = (limits["reviserQuestions"] as number | undefined) ?? 8;
  const since = loadApprovals(root).filter((a) => a.gate === GREEN_LIGHT && (a.irs ?? []).some((x) => x.ir === irId)).map((a) => a.at).sort().at(-1) ?? "";
  const reviews = runEvents(root).filter((e) => e["event"] === "gate" && e["gate"] === "G2" && e["artifact"] === irId && String(e["at"] ?? "") > since && asArray(e["layers"]).length >= 2).length;
  const path = join(root, ".sherpa", "questions", `${irId}.yaml`);
  const questions = existsSync(path) ? asArray<Obj>(parse(readFileSync(path, "utf8"))).filter((q) => String(q["at"] ?? "") > since).length : 0;
  if (reviews < maxReviews && questions < maxQuestions) return undefined;
  return `the plan's exit: G2 reviewed this version ${reviews} time(s) and the reviser asked ${questions} question(s) about it (limits ${maxReviews} and ${maxQuestions}); a person decides what still blocks`;
}
