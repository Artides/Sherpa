import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { describe, expect, it, vi } from "vitest";
import * as api from "../src/core/api.js";
import { guessDecisions } from "../src/core/gates/findings.js";
import { loadLog } from "../src/core/spec/decisions.js";
import { Workspace } from "../src/core/workspace.js";
import { IR, NOW, briefed, edit, standIn, type Override } from "./support/stand-in.js";
import { OWNER, freezeAs } from "./support/signers.js";

// One test takes the probe's G0 cases away, so that the probe is a judge no G0 case measures (0076).
const unmeasured = vi.hoisted(() => ({ probe: false }));
vi.mock("../src/core/eval/run.js", async (original) => {
  const real = await original<typeof import("../src/core/eval/run.js")>();
  return { ...real, loadCases: (root: string, projectOnly?: boolean) => real.loadCases(root, projectOnly).filter((c) => !(unmeasured.probe && c["kind"] === "probe")) };
});

type Guess = { element: string; question: string; blocking: boolean };

/** The stand-in's own answer to the probe on the domain, with the guesses of each call (`ios:1`, `android:2`, ...) added. */
function probeOnDomain(guesses: (call: string) => Guess[]): Override {
  const holder: { inner?: ReturnType<typeof standIn>; root?: string } = {};
  const override: Override & { holder?: typeof holder } = (call) => {
    if (!call.label.startsWith("g2.probe:notes.domain:")) return undefined;
    holder.inner ??= standIn(holder.root!);
    const output = JSON.parse(JSON.stringify((holder.inner as any).respond(call).output));
    output.guesses.push(...guesses(call.label.split(":").slice(-2).join(":")));
    return { label: call.label, output };
  };
  override.holder = holder;
  return override;
}

async function domainSession(guesses: (call: string) => Guess[], real = false) {
  const override = probeOnDomain(guesses) as Override & { holder: { root?: string } };
  const session = await briefed(override, { real });
  override.holder.root = session.root;
  return session;
}

const probeLayer = (result: { layers: { name: string; status: string; findings: any[] }[] }) => result.layers.find((l) => l.name === "implementer-proxy probe")!;

describe("every guess of the probe reaches a person (0160, 0161)", () => {
  it("whatever its blocking flag, however few calls raised it, on whichever file: an open question that holds the freeze", async () => {
    const session = await domainSession((call) => [
      // Raised by one call of four, and not blocking in that call.
      ...(call === "ios:1" ? [{ element: "Note", checked: "none settles it", question: "May a title hold a line break?", observable: "two outcomes", blocking: false }] : []),
      // Raised by two calls, blocking in one.
      ...(call.endsWith(":2") ? [{ element: "InvalidNote", checked: "none settles it", question: "Which invariant is named when two break?", observable: "two outcomes", blocking: call === "android:2" }] : []),
      // An element no file has.
      ...(call === "android:1" ? [{ element: "noSuchElement", checked: "none settles it", question: "What is this?", observable: "two outcomes", blocking: false }] : []),
    ]);
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(result.status).toBe("needs-human");
    const layer = probeLayer(result);
    expect(layer.status).toBe("needs-human");
    const found = Object.fromEntries(layer.findings.map((f) => [f.id, [f.severity, f.status, f.question]]));
    expect(found).toEqual({
      "g2.guess:Note": ["blocking", "escalated", { calls: 4, raised: 1, blocking: 0 }],
      "g2.guess:InvalidNote": ["blocking", "escalated", { calls: 4, raised: 2, blocking: 1 }],
      "g2.guess:noSuchElement": ["blocking", "escalated", { calls: 4, raised: 1, blocking: 0 }],
    });
    // Nobody but a person closes a question: the author cannot reject it, and the freeze waits.
    expect(() => api.findingAnswer(session.root, "G2", "notes.domain", "g2.guess:Note", "reject", "The rules say so.", NOW())).toThrow(/a question for a person/);
    const { frozen } = await freezeAs(session, "notes.domain");
    expect(frozen).toBeUndefined();
  });

  it("a person answers a guess (the answer waits for a revision) or dismisses it with the rule that answers it; both are kept for calibration", async () => {
    let asked = true;
    const session = await domainSession((call) =>
      asked && call === "ios:1"
        ? [
            { element: "Note", checked: "none settles it", question: "Is a title counted in code points?", observable: "two outcomes", blocking: true },
            { element: "InvalidNote", checked: "none settles it", question: "Which invariant is named when two break?", observable: "two outcomes", blocking: true },
          ]
        : [],
    );
    expect((await api.gateRun(session, "G2", "notes.domain")).status).toBe("needs-human");

    // A dismissal says what answers the guess: it is what teaches the probe.
    expect(() => api.findingDecide(session.root, "G2", "notes.domain", "g2.guess:Note", "dismiss", "Not a gap.", OWNER, NOW())).toThrow(/answered by/);
    const dismissed = api.findingDecide(session.root, "G2", "notes.domain", "g2.guess:Note", "dismiss", "answered by the rule of ir-semantics: size(text) counts Unicode code points.", OWNER, NOW());
    expect(dismissed.status).toBe("dismissed");
    const entry = loadLog(session.root, "notes")!.entries.at(-1)!;
    expect(entry).toMatchObject({ source: "gate", closes: "g2.guess:Note", signature: expect.stringContaining("BEGIN SSH SIGNATURE") });

    // An answer is upheld: the gate stays closed until the IR says it.
    const answered = api.findingDecide(session.root, "G2", "notes.domain", "g2.guess:InvalidNote", "uphold", "The first invariant that does not hold, in the order written.", OWNER, NOW());
    expect(answered.status).toBe("upheld");

    const kept = guessDecisions(session.root);
    expect(kept.map((d) => [d.finding, d.decision, d.ir, d.reason])).toEqual([
      ["g2.guess:Note", "dismissed", "notes.domain", "answered by the rule of ir-semantics: size(text) counts Unicode code points."],
      ["g2.guess:InvalidNote", "answered", "notes.domain", "The first invariant that does not hold, in the order written."],
    ]);
    expect(kept[0]).toMatchObject({ question: expect.stringContaining("code points"), calls: { calls: 4, raised: 1, blocking: 1 }, by: "sample-developer" });
    expect(parse(readFileSync(join(session.root, ".sherpa/calibration/guesses.yaml"), "utf8"))).toHaveLength(2);

    // The probe asks the same again: the dismissal holds while the element is as it was; the answer still waits for its revision.
    const again = await api.gateRun(session, "G2", "notes.domain");
    expect(again.status).toBe("fail");
    expect(Object.fromEntries(probeLayer(again).findings.map((f) => [f.id, f.status]))).toEqual({ "g2.guess:Note": "dismissed", "g2.guess:InvalidNote": "upheld" });

    // The revision: the IR says it, and the probe no longer asks.
    edit(session.root, IR("notes.domain"), (d) => {
      const error = d.errors.find((e: any) => e.id === "InvalidNote");
      error.fields[0].description = "The ID of the first invariant, in the order written, that does not hold.";
    });
    asked = false;
    const revised = await api.gateRun(session, "G2", "notes.domain");
    expect(probeLayer(revised).status).toBe("pass");
    // The calibration record outlives the findings: the probe no longer raises them, and both decisions are still there.
    expect(guessDecisions(session.root)).toHaveLength(2);
  });

  it("a dismissed guess comes back to a person when its element changes", async () => {
    const session = await domainSession((call) => (call === "ios:1" ? [{ element: "InvalidNote", checked: "none settles it", question: "Which invariant is named?", observable: "two outcomes", blocking: false }] : []));
    await api.gateRun(session, "G2", "notes.domain");
    api.findingDecide(session.root, "G2", "notes.domain", "g2.guess:InvalidNote", "dismiss", "answered by the rule of ir-semantics on preconditions.", OWNER, NOW());
    edit(session.root, IR("notes.domain"), (d) => (d.errors.find((e: any) => e.id === "InvalidNote").description = "A note breaks an invariant of its type."));
    const result = await api.gateRun(session, "G2", "notes.domain");
    expect(probeLayer(result).findings.map((f) => [f.id, f.status])).toEqual([["g2.guess:InvalidNote", "escalated"]]);
  });

  it("a probe no G0 case measures still sends its guesses to a person: none is turned into advice", async () => {
    unmeasured.probe = true;
    try {
      const session = await domainSession((call) => (call === "ios:1" ? [{ element: "Note", checked: "none settles it", question: "May a title hold a line break?", observable: "two outcomes", blocking: true }] : []));
      const result = await api.gateRun(session, "G2", "notes.domain");
      expect(probeLayer(result).findings.map((f) => [f.id, f.severity, f.status])).toEqual([["g2.guess:Note", "blocking", "escalated"]]);
      expect(result.status).toBe("needs-human");
    } finally {
      unmeasured.probe = false;
    }
  });

  it("the probe reads each pack's implementer skill next to its manifest", async () => {
    const session = await domainSession(() => [], true);
    await api.gateRun(session, "G2", "notes.domain");
    const call = session.provider.calls.find((c) => c.label === "g2.probe:notes.domain:ios:1")!;
    const system = call.system.map((s) => s.text).join("\n");
    const path = join(Workspace.load(session.root).packs.get("ios")!.dir, "skills", "implementer.md");
    expect(existsSync(path)).toBe(true);
    const skill = readFileSync(path, "utf8");
    expect(system).toContain(skill.split("\n").find((l) => l.trim().length > 40)!);
    expect(system).toMatch(/The implementer skill of the target ios/);
  });
});
