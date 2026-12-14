import { DATA_RULE, containsQuote, quoted } from "../model/quote.js";
import { prompt } from "../prompts.js";
import { asArray, type Obj } from "../util.js";
import type { Flag } from "./findings.js";
import type { GateContext } from "./gate.js";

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
  const result = await ctx.runner!.call<{ findings: Obj[] }>({
    role: "highRiskReviewer",
    label: `${prefix}:${s.artifact}`,
    gate: s.gate,
    ir: s.ir,
    system: [{ text: `${prompt(s.review)}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: `Why this is high risk: ${s.reasons.join(", ") || "classified high by its author"}.\n\n${s.sources.map((x) => quoted(x.source, x.text)).join("\n\n")}` }],
    output: { schema: RISK_SCHEMA },
  });
  return asArray<Obj>(result.output.findings).map((f, i) => {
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
    };
  });
}
