import { DATA_RULE, containsQuote, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { asArray, type Obj } from "../util.js";
import type { Flag } from "./findings.js";
import type { GateContext } from "./gate.js";
import { judged } from "./samples.js";

const RISK_SCHEMA = {
  type: "object",
  additionalProperties: false,
  required: ["findings"],
  properties: {
    findings: {
      type: "array",
      items: {
        type: "object",
        additionalProperties: false,
        required: ["element", "area", "source", "quote", "blocking", "reason"],
        properties: {
          element: { type: "string" },
          area: { type: "string", enum: ["concurrency", "lifecycle", "security", "data", "contract", "other"] },
          source: { type: "string" },
          quote: { type: "string" },
          blocking: { type: "boolean" },
          reason: { type: "string" },
        },
      },
    },
  },
};

export interface RiskSubject {
  gate: "G2" | "G3";
  ir: string;
  /** What the findings are about, as in the label of the call: the IR, or the IR and its target. */
  artifact: string;
  /** Why the IR is high risk: the classification rules that apply. */
  reasons: string[];
  /** The prompt of the review: `review-risk-spec` or `review-risk-code`. */
  review: string;
  /** What the reviewer reads. Findings quote from these. */
  sources: { source: string; text: string }[];
  /** The ids a finding may name. Without it a finding names a source file. */
  known?: Set<string>;
}

/**
 * The risk-based review of a high-risk IR or of its code: one call of the high-risk reviewer in a fresh
 * context. Its findings follow the rule of every model review: a finding blocks only when a program finds
 * its quote where it says it is; every other finding is advice for the person who approves.
 */
export async function riskReview(ctx: GateContext, s: RiskSubject): Promise<Flag[]> {
  const prefix = s.gate === "G2" ? "g2.risk" : "g3.risk";
  const raised = await judged<{ findings: Obj[] }>(
    ctx.runner!,
    {
      role: "highRiskReviewer",
      label: `${prefix}:${s.artifact}`,
      gate: s.gate,
      ir: s.ir,
      system: [{ text: `${prompt(s.review)}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
      messages: [{ role: "user", content: `Why this is high risk: ${s.reasons.join(", ") || "classified high by its author"}.\n\n${s.sources.map((x) => quoted(x.source, x.text)).join("\n\n")}` }],
      output: { schema: RISK_SCHEMA },
    },
    (result) => asArray<Obj>(result.output.findings).map((f, i) => riskFlag(s, prefix, f, i)),
  );
  return raised.map((r) => r.flag);
}

/** One finding of the reviewer as a flag: it blocks only when the reviewer says so and a program finds its quote on an own element. */
function riskFlag(s: RiskSubject, prefix: string, f: Obj, i: number): Flag {
  const source = s.sources.find((x) => x.source === f["source"]) ?? s.sources.find((x) => containsQuote(x.text, f["quote"]));
  const named = !s.known || s.known.has(f["element"]);
  return {
    id: `${prefix}:${f["area"]}:${f["element"] || i}`,
    check: prefix,
    layer: "risk" as const,
    element: f["element"],
    message: `${f["area"]}: ${f["reason"]}`,
    evidence: { kind: "quote" as const, quote: f["quote"], source: source?.source ?? String(f["source"]) },
    blocks: f["blocking"] === true,
    verified: named && source !== undefined && containsQuote(source.text, f["quote"]),
    // Why it could not block, the reviewer's own word first (S0-04).
    ...(f["blocking"] !== true ? { why: "author-flag" as const } : !named ? { why: "element-not-own" as const } : {}),
  };
}
