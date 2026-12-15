import { join } from "node:path";
import type { ModelRunner } from "../model/runner.js";
import { prompt } from "../prompts.js";
import { DATA_RULE } from "../model/quote.js";
import { writeYaml } from "../store.js";
import { Workspace } from "../workspace.js";
import { asArray } from "../util.js";
import { bumpIr } from "../gates/freeze.js";
import { upholdChange } from "../change/failure.js";
import { loadChange, saveChange, type ChangeQuestion, type ChangeRecord } from "./change.js";
import { readerContext } from "./reader.js";

/**
 * S2-07 (P-G, OD-15): before a code flow keeps an edit on one platform only, sherpa iterates with the person. The edit passed the
 * frozen specification (a neutral flow), so no scenario checks what it adds; a model says, in platform-neutral words, whether
 * it adds something a user notices, and proposes how the specification would say it so that every platform does it, mapped by
 * each platform's pack. A person accepts (the flow goes on as a backport of the proposal), or refuses (the edit is kept on this
 * platform only, as before). When the vocabulary of the IR or the packs cannot say it, the extension it proposes is recorded
 * as a follow-up for people to review, never applied.
 */
export interface CrossPlatform {
  at: string;
  adds: boolean;
  behaviour: string;
  proposal?: { words: string; mapping: { target: string; how: string }[] };
  gap?: { what: string; extension: string };
}

const OUTPUT = {
  type: "object",
  required: ["adds", "behaviour", "proposal", "gap"],
  additionalProperties: false,
  properties: {
    adds: { type: "boolean", description: "Whether the edit adds, removes or alters something a user could notice." },
    behaviour: { type: "string", description: "The behaviour in platform-neutral words; empty when it adds nothing." },
    proposal: {
      type: "object",
      required: ["words", "mapping"],
      additionalProperties: false,
      properties: {
        words: { type: "string", description: "How the specification would say it, in words; empty when its vocabulary cannot." },
        mapping: { type: "array", items: { type: "object", required: ["target", "how"], additionalProperties: false, properties: { target: { type: "string" }, how: { type: "string" } } }, description: "Per platform the app is built for, how its code does it." },
      },
    },
    gap: {
      type: "object",
      required: ["what", "extension"],
      additionalProperties: false,
      properties: { what: { type: "string", description: "What the IR or the packs cannot say; empty when nothing." }, extension: { type: "string", description: "The extension of a pack or the schema that would let it be said." } },
    },
  },
} as const;

export const CROSS_OPTIONS = [
  "accept: the specification says it, and every platform does it (the reviser writes it, then Verify and the checks on the code)",
  "refuse: it stays on this platform only",
];
export const GAP_OPTIONS = ["keep: it stays on this platform only, and the extension is a follow-up for people to review", "set aside: the edit is not kept"];

/** Asks the model, records what it said on the flow, and asks the person when the edit adds something. */
export async function proposeCrossPlatform(runner: ModelRunner, root: string, id: string, now: Date): Promise<CrossPlatform> {
  const change = loadChange(root, id);
  if (change.status !== "neutral") throw new Error(`${id} is ${change.status}: a cross-platform proposal is for an edit the frozen specification holds`);
  const ws = Workspace.load(root);
  const targets = asArray<string>(ws.config?.["targets"]);
  const { text } = readerContext(root, id);
  const reply = await runner.call<{ adds: boolean; behaviour: string; proposal: { words: string; mapping: { target: string; how: string }[] }; gap: { what: string; extension: string } }>({
    role: "diffReader",
    label: `cross.platform:${id}`,
    ir: change.ir,
    system: [{ text: `${prompt("cross-platform")}\n\n${prompt("ir-semantics")}\n\n${DATA_RULE}`, cache: true }],
    messages: [{ role: "user", content: `${text}\n\nThe app is built for: ${targets.join(", ")}. The edit was made on ${change.target}.` }],
    output: { schema: OUTPUT },
  });
  const out = reply.output;
  const words = out?.proposal?.words?.trim() ?? "";
  const gap = out?.gap?.what?.trim() ?? "";
  const record: CrossPlatform = {
    at: now.toISOString(),
    adds: out?.adds === true && (out.behaviour ?? "").trim() !== "",
    behaviour: (out?.behaviour ?? "").trim(),
    ...(words ? { proposal: { words, mapping: asArray<{ target: string; how: string }>(out?.proposal?.mapping).filter((m) => targets.includes(m.target)) } } : {}),
    ...(gap ? { gap: { what: gap, extension: (out?.gap?.extension ?? "").trim() } } : {}),
  };
  const latest = loadChange(root, id);
  latest.crossplatform = record;
  if (record.adds) {
    const n = latest.questions.filter((q) => q.by === "crossplatform").length + 1;
    const q: ChangeQuestion =
      record.proposal && !record.gap
        ? {
            id: `XP-${n}`,
            by: "crossplatform",
            question: `Your edit on ${change.target} adds ${record.behaviour}, which no other platform does. Sherpa proposes that the specification says it: ${record.proposal.words} ${record.proposal.mapping.map((m) => `On ${m.target}: ${m.how}.`).join(" ")} Should every platform do it?`,
            options: CROSS_OPTIONS,
            default: CROSS_OPTIONS[0]!,
            about: [change.ir],
          }
        : {
            id: `XP-${n}`,
            by: "crossplatform",
            question: `Your edit on ${change.target} adds ${record.behaviour}, which no other platform does, and the specification has no way to say it: ${record.gap?.what ?? "its vocabulary has none"}. Sherpa proposes an extension for people to review: ${record.gap?.extension || "none named"}. Keep the edit on this platform only until then, or set it aside?`,
            options: GAP_OPTIONS,
            default: GAP_OPTIONS[0]!,
            about: [change.ir],
          };
    latest.questions.push(q);
  }
  saveChange(root, latest);
  return record;
}

/** The person's answer to a cross-platform proposal (S2-07). */
export function answerCrossPlatform(root: string, change: ChangeRecord, q: ChangeQuestion, answer: string, now: Date): void {
  const word = /^\s*(accept|refuse|keep|set aside)\b/i.exec(answer)?.[1]?.toLowerCase();
  const allowed = q.options.map((o) => o.split(":")[0]!);
  if (!word || !allowed.includes(word)) throw new Error(`${q.id} is answered ${allowed.map((a) => `"${a}"`).join(" or ")}, then why`);
  const record = change.crossplatform!;
  if (word === "accept") {
    // The flow becomes a backport of the proposal: a draft of the feature, and the change asked of the reviser.
    const ws = Workspace.load(root);
    if (ws.file(change.ir)!.data["status"] === "frozen") bumpIr(root, change.ir, "minor");
    upholdChange(root, change, change.ir, `g2.crossplatform:${change.id}:${q.id}`, "g2.crossplatform", `Say in the specification: ${record.proposal!.words} (${record.behaviour}).`, answer, "a cross-platform proposal a person accepted (S2-07)", now);
    change.route = "backport";
    return;
  }
  if (word === "keep" && record.gap) {
    // Recorded for people to review, never applied (S2-07): a separate change that goes through G0 (§8.2).
    writeYaml(join(root, ".sherpa", "followups", `${change.id}.yaml`), { change: change.id, target: change.target, behaviour: record.behaviour, missing: record.gap.what, extension: record.gap.extension, at: now.toISOString() }, "A pack or schema extension a cross-platform proposal named (S2-07). Recorded for people to review; never applied by the engine.");
  }
}

/** The fate a cross-platform answer leaves for the Result of a neutral flow: kept on this platform, or set aside. */
export function crossFate(change: ChangeRecord): { fate: "platform-only"; reason: "platform-quirk" } | { fate: "discarded" } | undefined {
  const q = change.questions.filter((x) => x.by === "crossplatform" && x.answer !== undefined).at(-1);
  if (!q) return undefined;
  if (/^\s*(refuse|keep)\b/i.test(q.answer!)) return { fate: "platform-only", reason: "platform-quirk" };
  if (/^\s*set aside\b/i.test(q.answer!)) return { fate: "discarded" };
  return undefined;
}
