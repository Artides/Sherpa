#!/usr/bin/env node
import { createInterface } from "node:readline/promises";
import * as api from "../core/api.js";
import type { Diagnostic } from "../core/diagnostics.js";
import type { GateResult } from "../core/gates/gate.js";
import { RunStop } from "../core/model/types.js";

const USAGE = `sherpa <command> [--root <folder>] [--json] [--run <id>]

  interview <brief> [--request <text>] [--fixture <file>]   interview the developer and write the brief
  gate run <G1|G2> <brief or IR>                            run a gate
  gate run G3 <IR> --target <target>                        run the gate of the generated code of an IR
  approve <G1|G2> <brief or IR> --by <name>                 approve what the gate shows
  approve G3 <IR> --target <target> --by <name>             approve the generated code of an IR
  question close <brief> <Q-n> --by <name> [--answer <text>]  close an open question (its default without --answer)
  decision add <log> <text> [--supersedes <D-n>]            append to a decision log
  finding list <G1|G2|G3> <artifact>
  finding accept|reject <gate> <artifact> <id> [--evidence <text>]
  finding uphold|dismiss <gate> <artifact> <id> --by <name> --reason <text>
  ir write <brief>                                          generate the IR files from an approved brief
  ir check                                                  the deterministic checks of G2, on every file
  ir link                                                   write interface snapshots and asset hashes
  ir view                                                   write the Markdown views
  ir graph [<IR>]                                           the projections, as Mermaid
  ir vectors <IR>                                           the test vectors the core computes
  ir freeze <IR>                                            run G2 and freeze
  ir bump <IR> <patch|minor|major>                          open a new version of a frozen IR
  pack install <target> [--force]                           copy a pack of the engine into .sherpa/packs
  generate [<IR>] --target <target> [--plan]                generate code from the frozen IR files
  status

Exit status: 0 done or passed, 1 failed, 2 usage, 3 waits for a person, 4 paused, 5 refused.`;

interface Args {
  words: string[];
  flags: Map<string, string>;
}

function parseArgs(argv: string[]): Args {
  const words: string[] = [];
  const flags = new Map<string, string>();
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!;
    if (!arg.startsWith("--")) words.push(arg);
    else if (arg === "--json") flags.set("json", "true");
    else if (arg === "--plan") flags.set("plan", "true");
    else if (arg === "--force") flags.set("force", "true");
    else flags.set(arg.slice(2), argv[++i] ?? "");
  }
  return { words, flags };
}

function line(d: Diagnostic): string {
  return `${d.file}:${d.range.start.line + 1}:${d.range.start.character + 1} ${d.severity} ${d.ruleId} ${d.message}`;
}

function printGate(result: GateResult): void {
  for (const layer of result.layers) {
    console.log(`layer ${layer.layer} ${layer.name}: ${layer.status}${layer.note ? ` (${layer.note})` : ""}`);
    layer.diagnostics.forEach((d) => console.log(`  ${line(d)}`));
    layer.findings.forEach((f) => console.log(`  ${f.severity} ${f.status} ${f.id}: ${f.message}`));
  }
  console.log(`${result.gate} ${result.artifact}: ${result.status}${result.approval ? ` (approval ${result.approval})` : ""}`);
}

const GATE_EXIT = { pass: 0, fail: 1, "needs-human": 3 } as const;

async function main(argv: string[]): Promise<number> {
  const { words, flags } = parseArgs(argv);
  const json = flags.has("json");
  const root = flags.get("root") ?? process.cwd();
  // G3 runs on an IR and a target: `sherpa gate run G3 notes.feature --target ios`.
  const artifactOf = (gate: string, artifact: string): string => (gate === "G3" && !artifact.includes("@") ? `${artifact}@${need("target")}` : artifact);
  const session: api.Session = { root, ...(flags.has("run") ? { runId: flags.get("run")! } : {}) };
  const need = (name: string): string => flags.get(name) ?? usage(`--${name} is required`);
  const word = (index: number, what: string): string => words[index] ?? usage(`${what} is missing`);
  const out = (value: unknown, text: () => void): void => (json ? console.log(JSON.stringify(value, null, 2)) : text());
  const command = words.slice(0, 2).join(" ");

  if (words[0] === "status") {
    const s = api.status(root);
    out(s, () => console.log(JSON.stringify(s, null, 2)));
    return 0;
  }
  if (words[0] === "interview") {
    const id = word(1, "the brief");
    const input: api.InterviewInput = flags.has("fixture") ? api.interviewFixture(flags.get("fixture")!) : { ...(flags.has("request") ? { request: flags.get("request")! } : {}) };
    if (!flags.has("fixture") && process.stdin.isTTY && !json) {
      const terminal = createInterface({ input: process.stdin, output: process.stdout });
      input.ask = (question) => terminal.question(`\n${question}\n> `);
      try {
        const result = await api.interviewRun(session, id, input);
        console.log(result.brief ? `brief written: ${result.brief}` : "the interview is not finished");
        return 0;
      } finally {
        terminal.close();
      }
    }
    const result = await api.interviewRun(session, id, input);
    out(result, () => console.log(result.question ? `question: ${result.question}` : `brief written: ${result.brief} (${result.diagnostics?.length ?? 0} finding(s))`));
    return result.question ? 3 : (result.diagnostics?.length ?? 0) > 0 ? 1 : 0;
  }
  if (command === "gate run") {
    const result = await api.gateRun(session, word(2, "the gate"), artifactOf(word(2, "the gate"), word(3, "the artifact")));
    out(result, () => printGate(result));
    return GATE_EXIT[result.status];
  }
  if (words[0] === "approve") {
    const { result, approval } = await api.gateApprove(session, word(1, "the gate"), artifactOf(word(1, "the gate"), word(2, "the artifact")), need("by"));
    out({ result, approval: approval?.id ?? null }, () => {
      printGate(result);
      console.log(approval ? `approval recorded: ${approval.id}` : "nothing was approved: the gate has not reached its human layer, or was already approved");
    });
    return GATE_EXIT[result.status];
  }
  if (command === "question close") {
    const result = api.questionClose(root, word(2, "the brief"), word(3, "the question"), { by: need("by"), ...(flags.has("answer") ? { answer: flags.get("answer")! } : {}) });
    out(result, () => console.log(`closed by ${result.decision}`));
    return 0;
  }
  if (command === "decision add") {
    const result = api.decisionAdd(root, word(2, "the log"), word(3, "the decision"), { ...(flags.has("supersedes") ? { supersedes: flags.get("supersedes")! } : {}), ...(flags.has("by") ? { by: flags.get("by")! } : {}) });
    out(result, () => console.log(result.id));
    return 0;
  }
  if (words[0] === "finding") {
    const [action, gate] = [word(1, "the action"), word(2, "the gate")];
    const artifact = artifactOf(gate, word(3, "the artifact"));
    if (action === "list") {
      const result = api.findingList(root, gate, artifact);
      out(result, () => result.findings.forEach((f) => console.log(`${f.severity} ${f.status} ${f.id}: ${f.message}`)));
      return 0;
    }
    const id = word(4, "the finding");
    if (action === "accept" || action === "reject") {
      const finding = api.findingAnswer(root, gate, artifact, id, action, flags.get("evidence"));
      out(finding, () => console.log(`${finding.id}: ${finding.status}`));
      return 0;
    }
    if (action === "uphold" || action === "dismiss") {
      const finding = api.findingDecide(root, gate, artifact, id, action, need("by"), need("reason"));
      out(finding, () => console.log(`${finding.id}: ${finding.status}`));
      return 0;
    }
    return usage(`finding ${action} is not a command`);
  }
  if (words[0] === "pack" && words[1] === "install") {
    const result = api.packInstall(root, word(2, "the target"), flags.has("force"));
    out(result, () => console.log(`${result.path}: ${result.files} file(s)`));
    return 0;
  }
  if (words[0] === "generate") {
    const target = need("target");
    if (flags.has("plan")) {
      const result = api.generatePlan(root, target);
      out(result, () => result.units.forEach((u) => console.log(`${String(u["state"]).padEnd(8)} ${String(u["writer"]).padEnd(8)} ${result.root}/${u["path"]}`)));
      return 0;
    }
    const result = await api.generateRun(session, target, words[1]);
    out(result, () => {
      console.log(`${result.written.length} file(s) written by programs under ${result.root}`);
      for (const ir of result.irs) {
        const by = (how: string) => ir.units.filter((u) => u.how === how).length;
        console.log(`${ir.ir}: ${ir.status} (${by("current")} current, ${by("cache")} from cache, ${by("model")} written, ${by("repair")} repaired; ${ir.attempts.map((a) => `${a.role} ${a.checks} failed check(s)`).join(", ") || "no repair"})`);
        if (ir.gap) console.log(`  spec gap at ${ir.gap.element}: ${ir.gap.question}`);
        if (ir.defect) console.log(`  test defect reported for ${ir.defect.test}: ${ir.defect.reason}`);
        if (ir.check && !ir.check.ok) ir.check.problems.slice(0, 20).forEach((p) => console.log(`  ${ir.check!.stage}: ${p.file ?? ""}${p.line ? `:${p.line}` : ""} ${p.message}`));
        (ir.outside ?? []).forEach((o) => console.log(`  changed outside the IR's change: ${o.unit} at ${o.region}`));
      }
    });
    return result.ok ? 0 : result.irs.some((i) => i.status === "needs-human" || i.status === "gap" || i.status === "test-defect") ? 3 : 1;
  }
  if (words[0] === "ir") {
    switch (words[1]) {
      case "check": {
        const result = api.irCheck(root);
        out(result, () => {
          result.diagnostics.forEach((d) => console.log(line(d)));
          console.log(`${result.files.length} file(s), ${result.diagnostics.length} finding(s)`);
        });
        return result.ok ? 0 : 1;
      }
      case "link": {
        const result = api.irLink(root);
        out(result, () => console.log(result.changed.length > 0 ? result.changed.join("\n") : "nothing to write"));
        return 0;
      }
      case "view": {
        const result = api.irView(root);
        out(result, () => [...result.written, ...result.problems].forEach((l) => console.log(l)));
        return result.ok ? 0 : 1;
      }
      case "graph": {
        const result = api.irGraph(root, words[2]);
        out(result, () => {
          result.graphs.forEach((g) => console.log(`%% ${g.id}: ${g.title}\n${g.mermaid}\n`));
          result.problems.forEach((p) => console.log(p));
        });
        return result.ok ? 0 : 1;
      }
      case "vectors":
        console.log(JSON.stringify(api.irVectors(root, word(2, "the IR")), null, 2));
        return 0;
      case "write": {
        const result = await api.irWrite(session, word(2, "the brief"));
        out(result, () => {
          result.diagnostics.forEach((d) => console.log(line(d)));
          console.log(`${result.ok ? "written" : "refused"} after ${result.attempts} attempt(s): ${result.files.join(", ")}`);
        });
        return result.ok ? 0 : 1;
      }
      case "freeze": {
        const { result, frozen } = await api.irFreeze(session, word(2, "the IR"));
        out({ result, frozen: frozen ?? null }, () => {
          printGate(result);
          if (frozen) console.log(`frozen: ${frozen.ir} ${frozen.version} ${frozen.hash}`);
        });
        return GATE_EXIT[result.status];
      }
      case "bump": {
        const level = word(3, "the level");
        if (level !== "patch" && level !== "minor" && level !== "major") return usage("the level is patch, minor or major");
        const result = api.irBump(root, word(2, "the IR"), level);
        out(result, () => console.log(`${result.impact.ir} ${result.impact.from} -> ${result.version}; impact report: ${result.report}`));
        return 0;
      }
    }
  }
  return usage(words.length === 0 ? "" : `${words.join(" ")} is not a command`);
}

class Usage extends Error {}

function usage(message: string): never {
  throw new Usage(message);
}

main(process.argv.slice(2)).then(
  (code) => (process.exitCode = code),
  (error: unknown) => {
    const json = process.argv.includes("--json");
    if (error instanceof Usage) {
      console.error(error.message ? `${error.message}\n\n${USAGE}` : USAGE);
      process.exitCode = 2;
    } else if (error instanceof RunStop) {
      if (json) console.log(JSON.stringify({ status: error.pause ? "paused" : "refused", reason: error.code, message: error.message }, null, 2));
      else console.error(`${error.pause ? "paused" : "refused"} (${error.code}): ${error.message}`);
      process.exitCode = error.pause ? 4 : 5;
    } else {
      if (json) console.log(JSON.stringify({ status: "error", message: error instanceof Error ? error.message : String(error) }, null, 2));
      else console.error(error instanceof Error ? error.message : String(error));
      process.exitCode = 1;
    }
  },
);
