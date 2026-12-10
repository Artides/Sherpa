import { hasErrors } from "../diagnostics.js";
import { DATA_RULE, containsQuote, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { asArray, type Obj } from "../util.js";
import { loadBrief, openQuestions, overdueQuestions, statements, transcriptText, type Brief } from "../spec/brief.js";
import { findApproval } from "./approvals.js";
import { advisory, blocking, escalated, mergeFindings, settle, summary, type Flag } from "./findings.js";
import { gateOf, type GateContext, type GateResult, type LayerResult } from "./gate.js";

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
  const found = await runner.call<{ contradictions: Obj[] }>({
    role: "verifier",
    label: `g1.contradictions:${brief.id}`,
    gate: "G1",
    system: [{ text: `${prompt("verify-contradictions")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: `The statements:\n\n${quoted(`brief ${brief.id}`, listed)}` }],
    output: { schema: CONTRADICTIONS_SCHEMA },
  });
  for (const c of found.output.contradictions) {
    const [a, b] = [c["a"], c["b"]].sort() as [string, string];
    const sa = all.find((s) => s.id === c["a"]);
    const sb = all.find((s) => s.id === c["b"]);
    const deferred = open.find((q) => asArray<string>(q["about"]).includes(a) && asArray<string>(q["about"]).includes(b));
    flags.push({
      id: `g1.contradiction:${a}~${b}`,
      check: "g1.contradictions",
      layer: "verifier",
      element: a,
      message: `${a} and ${b} contradict each other: ${c["reason"]}${deferred ? ` Deferred by ${deferred["id"]}, owned by ${deferred["owner"]}, to close by ${deferred["closesAt"]}.` : ""}`,
      evidence: { kind: "quote", quote: `${c["quoteA"]} / ${c["quoteB"]}`, source: `${brief.loaded.source.file}#${c["a"]},${c["b"]}` },
      // A contradiction a question defers does not block: the question carries it, with its owner, stage and default.
      blocks: !deferred,
      verified: sa !== undefined && sb !== undefined && sa.id !== sb.id && containsQuote(sa.statement, c["quoteA"]) && containsQuote(sb.statement, c["quoteB"]),
    });
  }

  for (const s of all) {
    const source = transcriptText(brief.turns, s.turns);
    const traced = await runner.call<{ supported: boolean; quote: string; reason: string }>({
      role: "verifier",
      label: `g1.trace:${brief.id}:${s.id}`,
      gate: "G1",
      system: [{ text: `${prompt("verify-trace")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: `${s.section === "outOfScope" ? "The brief lists this statement as out of scope. It is supported when the source says that this is excluded, postponed or not wanted.\n\n" : ""}The statement:\n\n${quoted(`brief ${brief.id}#${s.id}`, s.statement)}\n\nThe source, turns ${s.turns.join(", ")} of the interview:\n\n${quoted(`interview ${brief.id}`, source)}` }],
      output: { schema: TRACE_SCHEMA },
    });
    if (traced.output.supported && containsQuote(source, traced.output.quote)) continue;
    flags.push({
      id: `g1.untraced:${s.id}`,
      check: "g1.trace",
      layer: "verifier",
      element: s.id,
      message: `${s.id} is not traced to the interview: ${traced.output.supported ? "the quote given is not in the turns named" : traced.output.reason}`,
      evidence: { kind: "check", detail: `no words of turns ${s.turns.join(", ")} were found that support the statement` },
      blocks: false,
      verified: true,
    });
  }
  return flags;
}

/**
 * G1, the gate of the brief. Deterministic checks, then the verifier, then the developer's approval,
 * which is bound to the hash of the brief and of what the developer was shown.
 */
export async function runG1(ctx: GateContext, briefId: string, findingRounds = 2): Promise<GateResult> {
  const brief = loadBrief(ctx.root, briefId);
  if (!brief) throw new Error(`there is no brief ${briefId}`);
  const layers: LayerResult[] = [];

  const diagnostics = [...brief.diagnostics];
  if (diagnostics.length === 0) diagnostics.push(...overdueQuestions(ctx.root, brief, "G1"));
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
    openQuestions: openQuestions(ctx.root, brief).map((q) => ({ id: q["id"], question: q["question"], owner: q["owner"], closesAt: q["closesAt"], default: q["default"] })),
    findings: advisory(findings).map(summary),
  };
  const approval = findApproval(ctx.root, "G1", briefId, brief.hash, packet);
  layers.push({ layer: 3, name: "human", status: approval ? "pass" : "needs-human", diagnostics: [], findings: [], ...(approval ? {} : { note: "the developer approves the brief with \"sherpa approve G1\"" }) });
  return gateOf("G1", briefId, brief.hash, layers, packet, approval?.id);
}
