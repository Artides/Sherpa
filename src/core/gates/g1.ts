import { hasErrors } from "../diagnostics.js";
import { DATA_RULE, containsQuote, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { asArray, type Obj } from "../util.js";
import { loadBrief, openQuestions, overdueQuestions, statements, transcriptText, type Brief } from "../spec/brief.js";
import { briefConfirmed } from "./confirmations.js";
import { advisory, blocking, escalated, mergeFindings, settle, summary, type Flag } from "./findings.js";
import { judged } from "./samples.js";
import { gateOf, type GateContext, type GateResult, type LayerResult } from "./gate.js";
import { Workspace } from "../workspace.js";
import type { Diagnostic } from "../diagnostics.js";

/** A target as a person names it. */
function targetName(target: string): string {
  return ({ ios: "iOS", android: "Android", web: "the web" } as Record<string, string>)[target] ?? target;
}

/** The brief's delivery entries as statements the trace verifier checks, one per target (M17). */
export function deliveryStatements(brief: Obj): { id: string; target: string; form: string; statement: string; turns: number[]; index: number }[] {
  return asArray<Obj>(brief["delivery"]).map((d, index) => ({
    id: `delivery.${d["target"]}`,
    target: d["target"] as string,
    form: d["form"] as string,
    statement: d["form"] === "library" ? `On ${targetName(d["target"])}, the code is delivered as a library for an app the developer already has.` : `On ${targetName(d["target"])}, the code is delivered as an app to publish.`,
    turns: asArray<number>(d["turns"]),
    index,
  }));
}

/** What the packet says of the delivery, in words: "on iOS, a library for an app you already have; on Android, an app to publish". */
export function deliverySentence(brief: Obj): string | undefined {
  const all = deliveryStatements(brief);
  if (all.length === 0) return undefined;
  const text = all.map((d) => `on ${targetName(d.target)}, ${d.form === "library" ? "a library for an app you already have" : "an app to publish"}`).join("; ");
  return `${text[0]!.toUpperCase()}${text.slice(1)}.`;
}

/**
 * The deterministic checks of the brief's delivery (M17, study §3.1): with a delivery section, every target of the config has
 * one entry, each citing a turn of the developer (brief/delivery), and each target's pack offers the form (delivery/unsupported).
 * A brief with no section means an app everywhere, as the notes brief does.
 */
export function deliveryBriefProblems(root: string, brief: Brief): Diagnostic[] {
  const entries = asArray<Obj>(brief.data["delivery"]);
  if (entries.length === 0) return [];
  const out: Diagnostic[] = [];
  const at = (path: (string | number)[], ruleId: string, message: string) => out.push(brief.loaded.source.finding(path, ruleId, message));
  const ws = Workspace.load(root);
  const targets = asArray<string>(ws.config?.["targets"]);
  const seen = new Set<string>();
  entries.forEach((e, i) => {
    const target = e["target"] as string;
    if (seen.has(target)) at(["delivery", i, "target"], "brief/delivery", `${target} has two delivery entries`);
    seen.add(target);
    if (!targets.includes(target)) at(["delivery", i, "target"], "brief/delivery", `${target} is not a target of the project (${targets.join(", ")})`);
    const developer = asArray<number>(e["turns"]).some((n) => brief.turns.some((t) => t["n"] === n && t["by"] === "developer"));
    if (!developer) at(["delivery", i, "turns"], "brief/delivery", `the delivery of ${target} cites no turn of the developer: a delivery is the developer's choice, never the interviewer's`);
    const pack = ws.packs.get(target);
    const deliver = pack?.manifest["deliver"] as Obj | undefined;
    if (pack && !deliver?.[e["form"] as string]) at(["delivery", i, "form"], "delivery/unsupported", `the pack ${target} does not offer delivery as ${e["form"] === "library" ? "a library" : "an app"} (deliver.${e["form"]})`);
  });
  for (const target of targets) if (!seen.has(target)) at(["delivery"], "brief/delivery", `the brief says how the code is delivered on ${entries.map((e) => e["target"]).join(", ")} and not on ${target}: every target has an entry, or none has`);
  return out;
}

export const CONTRADICTIONS_SCHEMA = {
  type: "object",
  required: ["contradictions"],
  properties: {
    contradictions: {
      type: "array",
      items: {
        type: "object",
        required: ["a", "b", "quoteA", "quoteB", "reason"],
        properties: { a: { type: "string" }, b: { type: "string" }, quoteA: { type: "string" }, quoteB: { type: "string" }, reason: { type: "string" } },
        additionalProperties: false,
      },
    },
  },
  additionalProperties: false,
};

export const TRACE_SCHEMA = {
  type: "object",
  required: ["supported", "quote", "reason"],
  properties: { supported: { type: "boolean" }, quote: { type: "string" }, reason: { type: "string" } },
  additionalProperties: false,
};

async function verify(ctx: GateContext, brief: Brief): Promise<Flag[]> {
  const runner = ctx.runner!;
  const all = statements(brief.data);
  const flags: Flag[] = [];
  const open = openQuestions(ctx.root, brief);

  const listed = all.map((s) => `${s.id}: ${s.section === "outOfScope" ? "Out of scope, not to be built: " : ""}${s.statement}${s.criterion ? ` (${s.criterion["metric"]} ${s.criterion["operator"]} ${s.criterion["value"]} ${s.criterion["unit"]})` : ""}`).join("\n");
  const contradictions = await judged<{ contradictions: Obj[] }>(
    runner,
    {
      role: "verifier",
      label: `g1.contradictions:${brief.id}`,
      gate: "G1",
      system: [{ text: `${prompt("verify-contradictions")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: `The statements:\n\n${quoted(`brief ${brief.id}`, listed)}` }],
      output: { schema: CONTRADICTIONS_SCHEMA },
    },
    (found) =>
      found.output.contradictions.map((c) => {
        const [a, b] = [c["a"], c["b"]].sort() as [string, string];
        const sa = all.find((s) => s.id === c["a"]);
        const sb = all.find((s) => s.id === c["b"]);
        const deferred = open.find((q) => asArray<string>(q["about"]).includes(a) && asArray<string>(q["about"]).includes(b));
        return {
          id: `g1.contradiction:${a}~${b}`,
          check: "g1.contradictions",
          layer: "verifier" as const,
          element: a,
          message: `${a} and ${b} contradict each other: ${c["reason"]}${deferred ? ` Deferred by ${deferred["id"]}, owned by ${deferred["owner"]}, to close by ${deferred["closesAt"]}.` : ""}`,
          evidence: { kind: "quote" as const, quote: `${c["quoteA"]} / ${c["quoteB"]}`, source: `${brief.loaded.source.file}#${c["a"]},${c["b"]}` },
          // A contradiction a question defers does not block: the question carries it, with its owner, stage and default.
          blocks: !deferred,
          verified: sa !== undefined && sb !== undefined && sa.id !== sb.id && containsQuote(sa.statement, c["quoteA"]) && containsQuote(sb.statement, c["quoteB"]),
        };
      }),
  );
  flags.push(...contradictions.map((r) => r.flag));

  for (const s of all) {
    const source = transcriptText(brief.turns, s.turns);
    const raised = await judged<{ supported: boolean; quote: string; reason: string }>(
      runner,
      {
        role: "verifier",
        label: `g1.trace:${brief.id}:${s.id}`,
        gate: "G1",
        system: [{ text: `${prompt("verify-trace")}\n\n${DATA_RULE}`, cache: true }],
        messages: [{ role: "user", content: `${s.section === "outOfScope" ? "The brief lists this statement as out of scope. It is supported when the source says that this is excluded, postponed or not wanted.\n\n" : ""}The statement:\n\n${quoted(`brief ${brief.id}#${s.id}`, s.statement)}\n\nThe source, turns ${s.turns.join(", ")} of the interview:\n\n${quoted(`interview ${brief.id}`, source)}` }],
        output: { schema: TRACE_SCHEMA },
      },
      (traced) =>
        traced.output.supported && containsQuote(source, traced.output.quote)
          ? []
          : [
              {
                id: `g1.untraced:${s.id}`,
                check: "g1.trace",
                layer: "verifier",
                element: s.id,
                message: `${s.id} is not traced to the interview: ${traced.output.supported ? "the quote given is not in the turns named" : traced.output.reason}`,
                evidence: { kind: "check", detail: `no words of turns ${s.turns.join(", ")} were found that support the statement` },
                blocks: false,
                verified: true,
              },
            ],
    );
    flags.push(...raised.map((r) => r.flag));
  }
  // Each delivery entry is a statement too (M17): an invented choice of delivery becomes a finding.
  for (const d of deliveryStatements(brief.data)) {
    const source = transcriptText(brief.turns, d.turns);
    const raised = await judged<{ supported: boolean; quote: string; reason: string }>(
      runner,
      {
        role: "verifier",
        label: `g1.trace:${brief.id}:${d.id}`,
        gate: "G1",
        system: [{ text: `${prompt("verify-trace")}\n\n${DATA_RULE}`, cache: true }],
        messages: [{ role: "user", content: `The statement:\n\n${quoted(`brief ${brief.id}#${d.id}`, d.statement)}\n\nThe source, turns ${d.turns.join(", ")} of the interview:\n\n${quoted(`interview ${brief.id}`, source)}` }],
        output: { schema: TRACE_SCHEMA },
      },
      (traced) =>
        traced.output.supported && containsQuote(source, traced.output.quote)
          ? []
          : [
              {
                id: `g1.untraced:${d.id}`,
                check: "g1.trace",
                layer: "verifier",
                element: d.id,
                message: `the delivery of ${d.target} (${d.form}) is not traced to the interview: ${traced.output.supported ? "the quote given is not in the turns named" : traced.output.reason}`,
                evidence: { kind: "check", detail: `no words of turns ${d.turns.join(", ")} were found that support the choice` },
                // An invented delivery decides what is built and published: it blocks until the developer says it.
                blocks: true,
                verified: true,
              },
            ],
    );
    flags.push(...raised.map((r) => r.flag));
  }
  return flags;
}

/**
 * G1, the gate of the brief: programs (deterministic checks, then the verifier), then the person's confirmation of the brief as
 * it is now (0183). The confirmation is a recorded answer a flow keeps, not an approval: a flow asks for one green light.
 */
export async function runG1(ctx: GateContext, briefId: string, findingRounds = 2): Promise<GateResult> {
  const brief = loadBrief(ctx.root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  const layers: LayerResult[] = [];

  const diagnostics = [...brief.diagnostics];
  if (diagnostics.length === 0) diagnostics.push(...deliveryBriefProblems(ctx.root, brief), ...overdueQuestions(ctx.root, brief, "G1"));
  layers.push({ layer: 1, name: "deterministic", status: hasErrors(diagnostics) ? "fail" : "pass", diagnostics, findings: [] });
  if (hasErrors(diagnostics)) return gateOf("G1", briefId, brief.hash, layers);

  if (!ctx.runner) throw new Error("G1 needs a model for its verifier layer");
  const findings = mergeFindings(ctx.root, "G1", briefId, brief.hash, settle(await verify(ctx, brief)), ["verifier"], findingRounds, ctx.now());
  const stopped = blocking(findings).length > 0 ? "fail" : escalated(findings).length > 0 ? "needs-human" : "pass";
  layers.push({ layer: 2, name: "verifier", status: stopped, diagnostics: [], findings });
  if (stopped !== "pass") return gateOf("G1", briefId, brief.hash, layers);

  const packet: Obj = {
    brief: briefId,
    title: brief.data["title"],
    hash: brief.hash,
    statements: statements(brief.data).length,
    // Only a brief that says how its code is delivered has the sentence: a brief without keeps the packet its approval names.
    ...(deliverySentence(brief.data) ? { delivery: deliverySentence(brief.data) } : {}),
    openQuestions: openQuestions(ctx.root, brief).map((q) => ({ id: q["id"], question: q["question"], owner: q["owner"], closesAt: q["closesAt"], default: q["default"] })),
    findings: advisory(findings).map(summary),
  };
  const confirmed = briefConfirmed(ctx.root, briefId, brief.hash);
  layers.push({ layer: 3, name: "confirmation", status: confirmed ? "pass" : "needs-human", diagnostics: [], findings: [], ...(confirmed ? {} : { note: "the person confirms the brief in its flow (\"sherpa flow confirm\")" }) });
  return gateOf("G1", briefId, brief.hash, layers, packet);
}
