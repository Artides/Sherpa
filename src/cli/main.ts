#!/usr/bin/env node
import { chmodSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { createInterface } from "node:readline/promises";
import { parse, stringify } from "yaml";
import * as api from "../core/api.js";
import * as flow from "../core/flow/flow.js";
import { Waiting } from "../core/questions.js";
import type { ChangeRecord } from "../core/backport/change.js";
import { ChangeStopped } from "../core/backport/loop.js";
import { ChangeBehind } from "../core/change/base.js";
import { ChangeCancelled } from "../core/change/session.js";
import type { Diagnostic } from "../core/diagnostics.js";
import type { GateResult } from "../core/gates/gate.js";
import { RunStop } from "../core/model/types.js";
import { RenameRefused } from "../core/ir/rename.js";
import { UnknownField } from "../core/targets.js";
import { METHODS, RpcServer } from "../server/rpc.js";
import { Locked, takeLock } from "../core/lock.js";
import { packetText } from "../core/change/packets.js";
import { serveStdio, serveWebSocket } from "../server/serve.js";
import { clockNow, clockRefusal, setClock } from "../core/clock.js";
import { setAllowEnv } from "../core/settings.js";
import type { Refactor } from "../core/change/refactor.js";

const USAGE = `sherpa <command> [--root <folder>] [--json] [--run <id>] [--now <ISO>] [--allow-env]

  interview <brief> [--request <text>] [--answer <text>] [--fixture <file>]   interview the developer and write the brief
  gate run <G1|G2> <brief or IR>                            run a gate
  gate run G3 <IR> --target <target>                        run the gate of the generated code of an IR
  gate run G5 <composition>@<target>[:<env>]                run the release gate of an app on a target: record, floors, local signing checks, package
  gate packet <G1|G2|G3|G5> <artifact> [--target <target>]  show what a person approves at a gate, and its hash
  gate approve <G1|G2|G3|G5> <artifact> [--target <target>] --packet <hash> [--key <file>]  approve that packet, signed with your SSH key
  approvers list                                            who may sign, and whether the approvers file holds and is trusted here
  approvers sign <people.yaml> [--key <file>]               sign the next version of the approvers file (a listed person's key)
  approvers trust                                           trust, in your settings, the first version of this project's approvers file
  approvers simulate                                        on a copy with no approvers file: a throwaway signer, simulated-owner
  approvals ratify [--key <file>]                           accept once the approvals and the G0 baseline made before M6a
  question close <brief|IR> <id> [--answer <text>] [--convention <text>] [--key <file>]
                                                            close an open question of a brief (Q-n) or one the reviser asked
                                                            about an IR (by its finding), signed; its default without --answer;
                                                            with --convention the answer also becomes a convention of the team
  scenario propose <IR> [--intent <text>]                   the scenario writer adds scenarios to a draft feature, from the intent
  flow create <brief> --request <text>                      flow A the first time: an interview for a new app, then G1, the IR,
                                                            G2, one Result (freeze, code on both targets, G3) and G4
  flow create --irs <a,b>                                   flow A the first time from drafts the engine wrote (ir write)
  flow spec <intent> --ir <IR> [--key <file>]               flow A on a frozen feature, from your intent (signed)
  flow spec --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]
                                                            flow A as a refactor: the engine renames a top-level element and
                                                            its references, with no model call; then G2, one Result and G4
  flow preview --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]
                                                            what that refactor would change, and the derived names to tick;
                                                            writes nothing
  flow spec <request> --brief <brief>                       flow A for a new feature: an incremental interview on the brief
  flow code <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>] [--branch] [--worktree <dir>]
                                                            flow B: your edit of a target's code, to the specification and back
  flow status <CH-n>                                        where a flow stands: its phase, who must act and on what, its next step
  flow next <CH-n> [--fate discarded|platform-only] [--reason <text>] [--confirm]
                                                            run the flow's one next machine step; a neutral edit's fate
  flow answer <CH-n> <answer> [--question <Q>]              answer what the flow asks: the interviewer, or the diff reader
  flow approve <CH-n> <hash> [--fate ...] [--reason ...] [--key <file>]
                                                            sign what the flow waits for: the brief, Behavior, or the Result
  flow intent <CH-n> <text> [--neutral] [--key <file>]      your intent, in your own words, signed
  flow resolve <CH-n> <Q> code|intent|platform              answer a divergence: the code is right, the intent is, or the platform
  flow decide <CH-n> freeze|close|park [--key <file>]       a person decides a flow's exception packet
  flow resume <CH-n>                                        resume a parked flow
  flow show [<CH-n>]                                        a flow's record, or every flow's
  flow rebase|count|cost <CH-n>                             take its new base; its decisions and interactions; its three numbers
  flow open <target> <patch>|--diff-file <file> [--intent <text>] [--blind] [--ir <id>]
                                                            advanced: open M8's record from a diff, without the token rung
  flow read|scenarios|revise|check|verify|ready|packet <CH-n>
                                                            advanced: one machine step by its name (flow next runs the right one)
  flow packet-text <CH-n> <hash>                            a packet the flow staged, as the person was shown it (kept by hash)
  flow behavior <CH-n> <hash> [--key <file>]                advanced: sign the Behavior packet (flow approve does it)
  flow result-packet <CH-n> [--fate absorbed|discarded|platform-only] [--reason <text>]
                                                            advanced: the Result packet, staged in a copy and told in words
  flow result <CH-n> <hash> [--fate ...] [--reason ...] [--key <file>]
                                                            advanced: the Result decision (flow approve does it)
  change <step> ...                                         deprecated: the same as flow <step>, kept for one version (0171)
  e1 table                                                  E1's table per change, written to .sherpa/reports/e1.*
  expect transcribe <IR> <file>                             the scenario writer turns an expectation held aside into scenarios
  expect check <IR> <file>                                  run transcribed scenarios on the frozen IR in the interpreter
  policy show <IR> [--version <v>]                          the policy's verdict at each freeze, in shadow: P1-P8 with their evidence
  policy show <IR> --gate G3 [--target <target>]            the policy's verdict on the code of an IR at G3, in shadow, per target
  inbox list                                                what waits for each person, with due dates
  inbox notify                                              run notify.command of your settings for what was born, due or parked
  inbox reopen <brief|IR> <id> [--key <file>]               let a parked question wait again
  decision add <log> <text> [--supersedes <D-n>] [--side spec|code] [--touches <a,b>] [--key <file>]
                                                            append a signed decision to a decision log
  finding list <G1|G2|G3> <artifact>
  finding accept|reject <gate> <artifact> <id> [--evidence <text>]
  finding uphold|dismiss <gate> <artifact> <id> --reason <text> [--key <file>]
  ir write <brief>                                          generate the IR files from an approved brief
  ir check                                                  the deterministic checks of G2, on every file
  ir link                                                   write interface snapshots and asset hashes
  ir view                                                   write the Markdown views
  ir graph [<IR>]                                           the projections, as Mermaid
  ir vectors <IR>                                           the test vectors the core computes
  ir read <IR> [--view yaml|markdown]                       an IR file's text, or its Markdown view, with the version of the file
  ir refs <IR> <element>                                    where an element is named: its declaration, its file, the files that require it, the prose
  ir views <IR>                                             the accessibility tree the view tests of a feature must read after each step
  ir freeze <IR>                                            run G2 and freeze
  ir bump <IR> <patch|minor|major>                          open a new version of a frozen IR
  vectors write <IR>                                         compute the frozen IR's vectors again with this engine's oracle, show what changes; reopens G3
  walks write <IR>                                           compute the frozen feature's random walks again with this engine's oracle, show what changes; reopens G3
  ir revise <IR>                                            the reviser answers the open findings of G2: operations on elements, a rejection with evidence, or a question
  ir replay [<IR>]                                          apply the recorded operations of the drafts again, with no model, and compare the bytes
  pack install <target> [--force]                           copy a pack of the engine into .sherpa/packs
  generate [<IR>] --target <target> [--plan] [--cold]       generate code from the frozen IR files; --cold writes every model unit again in a copy, with no cache
  generate --target <target> --cold --proof [--k <n>] [--units <a,b>]
                                                            the cold proof: the chosen units written from nothing k times, each on a fresh copy
  hand adopt <file> --target <target> --rung <seed|unit> [--reason <reason>] [--owner <person>] [--key <file>]
                                                            keep a person's bytes in a generated file, signed: a seed, or a unit with a reason and an owner
  hand declare <file> --target <target> [--note <text>]     declare an edit by hand as work in progress; G3 and G4 refuse it until it is adopted or taken back
  hand decide <file> <keep|accept|adapt> --target <target> [--key <file>]
                                                            the owner's decision on an escalated file, signed
  hand cap <IR> --target <target> [--key <file>]            a person accepts, signed, more units of code people write than limits.personUnits
  hand list                                                 every record of code people write, and the counts per target
  hand notify                                               run notify.command of your settings for what happened to code people write
  tools ensure [<target>] [--tool <name>]                   fetch the tools the packs pin into your cache, each checked against its hash
  tools gradle [--version <v>]                              deprecated, for one version: tools ensure android --tool gradle
  target show [<target>] [--app <composition>] [--env <env>] [--group <g>]   every setting: value or reference, scope, where it came from
  target link <target> --set <field>[@<env>]=<value> ... [--app <composition>] [--per-project] [--key <file>]
                                                            set settings: identity fields as a new owner-signed version of the release record
  target unlink <target> <field>[@<env>] ... [--app <composition>] [--per-project] [--key <file>]
                                                            remove settings; identity fields as a new version of the record
  target secret <target> <field> (--ref <ref> | --prompt)   where a secret is (keychain:, env:, file:); --prompt stores it in your OS store
  target check [<target>] [--app <composition>] [--env <env>] [--online]     what G5's record, floors and local layers would say; changes nothing
  release cut <app> <version> [--key <file>]                a new version of the release record with the next build number, signed
  release show [<app>]                                      the release record's head and history
  release propose [<app>]                                   what the next release must at least be, and why; cuts nothing (also: release cut <app>)
  delivery show [<app>]                                     how each target delivers the composition: app or library form, and from where
  library surface <app> --target <target>                   a library's public surface on a target, as its api.json holds it
  app facts <composition> --target <target>                 the neutral facts of an app on a target: capabilities, data, ports, icon, languages
  replay                                                    what generate would write and call on every target, drift, and the replay of every draft; no model, no tool
  lock migrate [--target <target>]                          rewrite the generated trees' locks made before M6a
  gate run G4 <composition IR>                              run the gate of an app: drift, integrated build, parity
  drift [--target <target>] [--restore]                     say where generated code is not what the engine wrote
  hook install                                              refuse commits of generated code edited by hand
  metrics [--run <run>]                                     what the pipeline cost and where it stands
  eval [--case <id,...>] [--keep] [--accept [--key <file>]]  G0: run the golden cases against the accepted baseline; --accept signs a passing result as the new one
  eval --check                                              say whether anything G0 watches changed since the baseline
  eval --blocked                                            the roles a real run may not call now, each with what changed since the baseline
  eval --canary [--case <ids>] [--keep]                     run the judges' cases again and compare each with the baseline; accepts nothing
  serve [--port <port> [--host <host>] [--token <token>] [--token-file <file>]] [--watch <seconds>]
                                                            the same use cases over JSON-RPC 2.0 (docs/protocol.md): stdio, or WebSocket on a port
  workspace                                                 everything an IDE's tree shows: briefs, IRs, gates, findings, approvals, changes, the inbox
  file read <path>                                          a file of the project, with its version (not .git, not the cache)
  status

--now <ISO> (or SHERPA_NOW): the clock starts at that instant; a test facility, only with SHERPA_RECORDING and never on the engine's own sample.
--allow-env: a project setting may come from a SHERPA_<TARGET>_<FIELD> variable, shown as an override by target show; without it only .sherpa/config.yaml sets it.
Exit status: 0 done or passed, 1 failed, 2 usage, 3 waits for a person, 4 paused, 5 refused.`;

/** The engine's version, as the server tells it in the handshake. */
const ENGINE_VERSION = (JSON.parse(readFileSync(new URL("../../package.json", import.meta.url), "utf8")) as { version: string }).version;

interface Args {
  words: string[];
  flags: Map<string, string>;
}

/** The flags that take no value. Every other flag takes the word after it. */
const SWITCHES = new Set(["json", "allow-env", "plan", "force", "restore", "check", "keep", "accept", "cold", "proof", "canary", "blocked", "blind", "neutral", "per-project", "online", "prompt", "branch", "confirm"]);

function parseArgs(argv: string[]): Args {
  const words: string[] = [];
  const flags = new Map<string, string>();
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!;
    if (!arg.startsWith("--")) words.push(arg);
    else if (SWITCHES.has(arg.slice(2))) flags.set(arg.slice(2), "true");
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
  for (const [target, s] of Object.entries((result.gate === "G4" ? (result.packet?.["targets"] ?? {}) : {}) as Record<string, Record<string, unknown>>)) console.log(`  ${target}: ${JSON.stringify(s)}`);
  console.log(`${result.gate} ${result.artifact}: ${result.status}${result.approval ? ` (approval ${result.approval})` : ""}`);
}

const GATE_EXIT = { pass: 0, fail: 1, "needs-human": 3 } as const;

/** A change waits for a person on an exception packet or an open divergence; a build that disagrees with nothing to ask fails. */
function changeExit(change: ChangeRecord): number {
  const open = change.questions.some((q) => q.by === "divergence" && !q.answer);
  if (change.status === "exception" || change.status === "diverged" || change.status === "behind") return 3;
  if (change.status === "disagree") return open ? 3 : 1;
  return 0;
}

function printFlow(s: flow.FlowStatus): void {
  console.log(`${s.id}: flow ${s.flow} (${s.mode}, from ${s.entry}), phase ${s.phase}, step ${s.step}${s.behind ? `; behind its base: ${s.behind}` : ""}`);
  if (s.waiting) {
    console.log(`  waits for the ${s.waiting.who}: ${s.waiting.what}${s.waiting.subject ? ` on ${s.waiting.subject}` : ""}${s.waiting.why ? ` (${s.waiting.why})` : ""}; with ${s.waiting.act}`);
    for (const q of s.waiting.questions ?? []) console.log(`  ${q.id} (${q.by}): ${q.question}${q.options ? ` [${q.options.join(" | ")}]` : ""}${q.default ? ` default ${q.default}` : ""}`);
    if (s.waiting.packet) console.log(`  packet ${s.waiting.packet}\n  to sign it: sherpa flow approve ${s.id} ${s.waiting.packet}`);
  } else if (s.next) console.log(`  next: sherpa flow next ${s.id} (${s.next})`);
  console.log(`  ${s.count.decisions} decision(s), ${s.count.interactions} interaction(s)`);
}

function printChange(change: ChangeRecord): void {
  console.log(`${change.id} on ${change.target}: ${change.ir} from ${change.from}, ${change.arm} arm, ${change.status}${change.outcome ? `; ${change.outcome}` : ""}`);
  if (change.intent) console.log(`  intent (${change.intent.decision}${change.intent.neutral ? ", neutral" : ""}): ${change.intent.text}`);
  for (const r of change.rounds) {
    console.log(`  round ${r.n}: ${r.proposals} proposal(s), ${r.revisions} revision(s); added ${r.added.join(", ") || "none"}${r.dropped.length > 0 ? `; not discriminating ${r.dropped.join(", ")}` : ""}${r.behavior ? `; Behavior signed by ${r.behavior.by}` : ""}`);
    if (r.check) console.log(`    C2 ${r.check.c2.passed.length} passed, ${r.check.c2.failed.length} failed; C3 ${r.check.c3.passed.length} passed, ${r.check.c3.failed.length} failed; walks ${r.check.walks.passed} passed, ${r.check.walks.failed.length} failed${r.check.stage ? `; stopped at the ${r.check.stage}` : ""}`);
  }
  for (const q of change.questions) console.log(`  ${q.id} (${q.by}) ${q.answer ? `answered: ${q.answer}` : `open, default ${q.default}`}: ${q.question}${q.answer ? "" : ` [${q.options.join(" | ")}]`}`);
  if (change.exception && !change.exception.decided) console.log(`${change.exception.packet}\nto decide it: sherpa flow decide ${change.id} freeze|close|park`);
}

/** Flags any command takes, which say nothing about whether it writes. */
const GLOBAL_FLAGS = new Set(["root", "json", "now", "allow-env", "run"]);

/**
 * Whether a command line only reads (S1-04: it takes no lock): it is the command-line form of a method the server answers as
 * a read, with every flag that form requires and no flag it does not name.
 */
function readsOnly(words: string[], flags: Map<string, string>): boolean {
  return Object.values(METHODS).some((m) => {
    if (!m.reads || !m.cli) return false;
    const prefix: string[] = [];
    for (const t of m.cli.split(" ")) {
      if (/^[<[-]/.test(t)) break;
      prefix.push(t);
    }
    if (prefix.length === 0 || prefix.some((w, i) => words[i] !== w)) return false;
    const named = new Set([...m.cli.matchAll(/--([a-z][a-z-]*)/g)].map((x) => x[1]!));
    const required = [...m.cli.replace(/\[[^\]]*\]/g, "").matchAll(/--([a-z][a-z-]*)/g)].map((x) => x[1]!);
    return required.every((f) => flags.has(f)) && [...flags.keys()].every((f) => named.has(f) || GLOBAL_FLAGS.has(f));
  });
}

async function main(argv: string[]): Promise<number> {
  const { words, flags } = parseArgs(argv);
  // One writer at a time across processes (S1-04): a command that writes holds the project's lock while it runs; `serve`
  // takes it for each call it queues, so that a command can run between two of them.
  const root = resolve(flags.get("root") ?? process.cwd());
  const release = words.length === 0 || words[0] === "serve" || readsOnly(words, flags) ? () => undefined : takeLock(root, words.join(" "));
  try {
    return await commands(argv);
  } finally {
    release();
  }
}

async function commands(argv: string[]): Promise<number> {
  const { words, flags } = parseArgs(argv);
  const json = flags.has("json");
  const root = resolve(flags.get("root") ?? process.cwd());
  // A test run may start the clock at another instant (S0-15, 0174): never on the engine's own sample, only with a recording.
  const nowAt = flags.get("now") ?? process.env["SHERPA_NOW"];
  if (nowAt !== undefined) {
    const refused = clockRefusal(root);
    if (refused) {
      if (json) console.log(JSON.stringify({ status: "refused", message: refused }, null, 2));
      else console.error(refused);
      return 5;
    }
    try {
      setClock(nowAt);
    } catch (error) {
      return usage((error as Error).message);
    }
  }
  // Project settings come from the config only, unless this run allows the environment (OD-19, S0-10).
  setAllowEnv(flags.has("allow-env"));
  // G3 runs on an IR and a target: `sherpa gate run G3 notes.feature --target ios`.
  const artifactOf = (gate: string, artifact: string): string => (gate === "G3" && !artifact.includes("@") ? `${artifact}@${need("target")}` : artifact);
  const session: api.Session = { root, ...(flags.has("run") ? { runId: flags.get("run")! } : {}) };
  const need = (name: string): string => flags.get(name) ?? usage(`--${name} is required`);
  // An answer is signed with the person's key; a name typed after --by proves nothing (0052).
  const noBy = () => {
    if (flags.has("by")) throw new Error("--by is no longer taken: an answer is signed with your key (--key <file>, or the key of your settings)");
  };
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
    const input: api.InterviewInput = flags.has("fixture") ? api.interviewFixture(flags.get("fixture")!) : { ...(flags.has("request") ? { request: flags.get("request")! } : {}), ...(flags.has("answer") ? { answers: [flags.get("answer")!] } : {}) };
    if (!flags.has("fixture") && !flags.has("answer") && process.stdin.isTTY && !json) {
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
  if (command === "gate packet") {
    const shown = await api.gatePacket(session, word(2, "the gate"), artifactOf(word(2, "the gate"), word(3, "the artifact")));
    const { result, packet, packetHash } = shown;
    const text = "text" in shown ? shown.text : undefined;
    out({ result, packet: packet ?? null, packetHash: packetHash ?? null, ...(text ? { text } : {}) }, () => {
      printGate(result);
      if (packet) console.log(`${text ?? stringify(packet, { lineWidth: 0 })}\npacket ${packetHash}\nto approve it: sherpa gate approve ${result.gate} ${word(3, "the artifact")}${flags.has("target") ? ` --target ${flags.get("target")}` : ""} --packet ${packetHash}`);
      else console.log("no packet: the gate has not reached its human layer, or needs no person");
    });
    return GATE_EXIT[result.status];
  }
  if (command === "gate approve") {
    if (flags.has("by")) throw new Error("--by is gone: an approval is signed with your SSH key (--key <file>, or key in your sherpa settings), and names the packet you were shown (--packet <hash>)");
    const { result, approval } = await api.gateApprove(session, word(2, "the gate"), artifactOf(word(2, "the gate"), word(3, "the artifact")), need("packet"), flags.get("key"));
    out({ result, approval: approval?.id ?? null }, () => {
      printGate(result);
      console.log(approval ? `approval recorded: ${approval.id}` : "nothing was approved: the gate has not reached its human layer, or was already approved");
    });
    return GATE_EXIT[result.status];
  }
  if (command === "question close") {
    noBy();
    const result = api.questionClose(root, word(2, "the brief"), word(3, "the question"), { ...(flags.has("answer") ? { answer: flags.get("answer")! } : {}), ...(flags.has("convention") ? { convention: flags.get("convention")! } : {}), ...(flags.has("key") ? { key: flags.get("key")! } : {}) });
    out(result, () => console.log(`closed by ${result.decision}${result.convention ? `; convention ${result.convention}` : ""}`));
    return 0;
  }
  if (command === "policy show" && flags.has("gate")) {
    if (flags.get("gate") !== "G3") return usage("--gate is G3; without it the verdicts are those of the freezes");
    const verdicts = api.policyShowG3(root, word(2, "the IR"), flags.get("target"));
    out(verdicts, () => {
      if (verdicts.length === 0) console.log(`there is no verdict of the policy on the code of ${word(2, "the IR")}${flags.has("target") ? ` on ${flags.get("target")}` : ""}: it is written when G3 is approved`);
      for (const v of verdicts) {
        console.log(`${v.ir} ${v.version} on ${v.target}: ${v.verdict} (in shadow; approved by ${v.approval ?? "nobody"})`);
        for (const c of v.conditions) console.log(`  ${c.id} ${c.holds}: ${c.title}\n${c.evidence.map((e) => `      ${e}`).join("\n")}`);
      }
    });
    return 0;
  }
  if (command === "policy show") {
    const verdicts = api.policyShow(root, word(2, "the IR"), flags.get("version"));
    out(verdicts, () => {
      for (const v of verdicts) {
        console.log(`${v.ir} ${v.version}: ${v.verdict} (in shadow; approved by ${v.approval ?? "nobody"})`);
        for (const c of v.conditions) console.log(`  ${c.id} ${c.holds}: ${c.title}\n${c.evidence.map((e) => `      ${e}`).join("\n")}`);
      }
    });
    return 0;
  }
  if (command === "scenario propose") {
    const result = await api.scenarioPropose(session, word(2, "the IR"), flags.get("intent"));
    out(result, () => {
      for (const r of result.runs) console.log(`${r.id}: ${r.ok ? "passes on the draft" : `fails on the draft (${r.failure})`}`);
      for (const r of result.refused) console.log(`refused ${r}`);
      if (result.added.length === 0) console.log("no scenario added");
    });
    return 0;
  }
  if (words[0] === "change") console.error("note: \"sherpa change\" is deprecated; it is \"sherpa flow\" (0171) and goes for good in the next version");
  if (words[0] === "flow") {
    const step = word(1, "the step");
    const now = clockNow();
    const steps = (): api.Session => {
      const controller = new AbortController();
      process.once("SIGINT", () => controller.abort());
      return { ...session, signal: controller.signal, ...(json ? {} : { onProgress: (p) => console.error(`... ${p.step}: ${p.what}`) }) };
    };
    const shown = (s: flow.FlowStatus): number => {
      out(s, () => printFlow(s));
      return s.behind || (s.waiting && s.phase !== "done") ? 3 : changeExit(s.change);
    };
    // A refactor a person proposes (S1-18): `--rename <element>=<new>`, with `--derived <a>=<b>,...` ticked from the preview.
    const refactor = (): Refactor | undefined => {
      if (!flags.has("rename")) return undefined;
      const pair = (text: string): { element: string; to: string } => {
        const [element, to, ...rest] = text.split("=").map((x) => x.trim());
        if (!element || !to || rest.length > 0) return usage(`${text} is not <element>=<new>`);
        return { element, to };
      };
      const derived = flags.has("derived") ? flags.get("derived")!.split(",").filter((x) => x.trim()).map(pair) : [];
      return { kind: "rename", ...pair(flags.get("rename")!), ...(derived.length > 0 ? { derived } : {}) };
    };
    if (step === "preview") {
      const wanted = refactor();
      if (!wanted || !flags.has("ir")) return usage("flow preview --ir <IR> --rename <element>=<new> [--derived <a>=<b>,...]");
      const result = api.flowPreview(root, flags.get("ir")!, wanted, now);
      out(result, () => {
        for (const v of result.versions) console.log(`${v.ir} ${v.from} -> ${v.to}`);
        for (const c of result.changed) console.log(`${c.file} ${c.path.join("/")}: ${c.before} -> ${c.after}`);
        for (const p of result.prose) console.log(`prose names it, not changed: ${p.file}:${p.line} ${p.path.join("/")}`);
        for (const d of result.derived) console.log(`derived, to tick with --derived: ${d.element}=${d.to}`);
      });
      return 0;
    }
    if (step === "create" || step === "spec" || step === "code") {
      const list = (name: string) => (flags.has(name) ? flags.get(name)!.split(",").map((x) => x.trim()).filter(Boolean) : undefined);
      const input: Parameters<typeof flow.flowStart>[1] =
        step === "create"
          ? { mode: "create", ...(words[2] && !flags.has("irs") ? { brief: words[2] } : {}), ...(flags.has("request") ? { request: flags.get("request")! } : {}), ...(list("irs") ? { irs: list("irs")! } : {}) }
          : step === "spec"
            ? { mode: "spec", ...(flags.has("ir") ? { ir: flags.get("ir")! } : {}), ...(refactor() ? { refactor: refactor()! } : {}), ...(list("irs") ? { irs: list("irs")! } : {}), ...(flags.has("brief") ? { brief: flags.get("brief")!, ...(words[2] ? { request: words[2] } : {}) } : words[2] ? { intent: words[2] } : {}), ...(flags.has("key") ? { key: flags.get("key")! } : {}) }
            : { mode: "code", target: word(2, "the target"), ...(words[3] ? { diff: words[3] } : flags.has("diff-file") ? { diffFile: resolve(flags.get("diff-file")!) } : usage("flow code takes the diff: its text, or --diff-file <file>")), ...(flags.has("intent") ? { intent: flags.get("intent")! } : {}), ...(flags.has("blind") ? { blind: true } : {}), ...(flags.has("ir") ? { ir: flags.get("ir")! } : {}) };
      const change = flow.flowStart(root, { ...input, ...(flags.has("branch") ? { branch: true } : {}), ...(flags.has("worktree") ? { worktree: resolve(flags.get("worktree")!) } : {}) }, now);
      if (change.worktree) console.error(`the flow lives in ${change.worktree}: run its next steps there (--root ${change.worktree})`);
      return shown(flow.flowStatus(change.worktree ?? root, change.id, now));
    }
    if (step === "status") return shown(flow.flowStatus(root, word(2, "the flow"), now));
    if (step === "next") {
      const fate = flags.get("fate");
      if (fate !== undefined && fate !== "absorbed" && fate !== "discarded" && fate !== "platform-only") return usage("the fate is absorbed, discarded or platform-only");
      const result = await flow.flowNext(steps(), word(2, "the flow"), { ...(fate ? { fate } : {}), ...(flags.has("reason") ? { reason: flags.get("reason")! } : {}), ...(flags.has("confirm") ? { confirm: true } : {}) });
      if (!json) console.log(result.ran ? `ran ${result.ran}` : "nothing ran: a person acts first");
      return shown(result.status);
    }
    if (step === "answer") return shown(flow.flowAnswer(root, word(2, "the flow"), word(3, "the answer"), flags.get("question"), now));
    if (step === "approve") {
      noBy();
      const fate = flags.get("fate");
      if (fate !== undefined && fate !== "absorbed" && fate !== "discarded" && fate !== "platform-only") return usage("the fate is absorbed, discarded or platform-only");
      return shown(await flow.flowApprove(steps(), word(2, "the flow"), word(3, "the packet's hash"), { ...(flags.has("key") ? { key: flags.get("key")! } : {}), ...(fate ? { fate } : {}), ...(flags.has("reason") ? { reason: flags.get("reason")! } : {}) }));
    }
    // Every other step is the Change's own, under its new name.
    words[0] = "change";
  }
  if (words[0] === "change") {
    const action = word(1, "the step");
    if (action === "open") {
      if (!words[3] && !flags.has("diff-file")) return usage("a change is opened with a diff: its text, or --diff-file <file>");
      const change = api.changeOpen(root, {
        target: word(2, "the target"),
        ...(words[3] ? { diff: words[3] } : { diffFile: resolve(flags.get("diff-file")!) }),
        ...(flags.has("intent") ? { given: flags.get("intent")! } : {}),
        ...(flags.has("blind") ? { blind: true } : {}),
        ...(flags.has("ir") ? { ir: flags.get("ir")! } : {}),
      });
      out(change, () => printChange(change));
      return changeExit(change);
    }
    if (action === "start") {
      const spec = flags.get("spec");
      if (spec === undefined && !words[3] && !flags.has("diff-file")) return usage("a Code Change starts with a diff: its text, or --diff-file <file>; a Spec Change with --spec <IR>");
      const change = api.changeStart(root, {
        ...(spec !== undefined ? { mode: "spec" as const, ir: spec } : { target: word(2, "the target"), ...(words[3] ? { diff: words[3] } : { diffFile: resolve(flags.get("diff-file")!) }), ...(flags.has("ir") ? { ir: flags.get("ir")! } : {}) }),
        ...(flags.has("intent") ? { given: flags.get("intent")! } : {}),
        ...(flags.has("blind") ? { blind: true } : {}),
        ...(flags.has("branch") ? { branch: true } : {}),
        ...(flags.has("worktree") ? { worktree: resolve(flags.get("worktree")!) } : {}),
      });
      out(change, () => {
        printChange(change);
        if (change.worktree) console.log(`the Change lives in ${change.worktree}: run its next steps there (--root ${change.worktree})`);
      });
      return changeExit(change);
    }
    if (action === "show") {
      const changes = api.changeShow(root, words[2]);
      out(changes, () => (changes.length === 0 ? console.log("no change is open or recorded") : changes.forEach(printChange)));
      return 0;
    }
    const id = word(2, "the change");
    const latest = (): ChangeRecord => api.changeShow(root, id)[0]!;
    // A Change's long step: Ctrl-C cancels it between its parts (exit 4), and each part is told on stderr.
    const steps = (): api.Session => {
      const controller = new AbortController();
      process.once("SIGINT", () => controller.abort());
      return { ...session, signal: controller.signal, ...(flags.has("json") ? {} : { onProgress: (p) => console.error(`... ${p.step}: ${p.what}`) }) };
    };
    const fateOf = () => {
      const fate = flags.get("fate");
      if (fate !== undefined && fate !== "absorbed" && fate !== "discarded" && fate !== "platform-only") return usage("the fate is absorbed, discarded or platform-only");
      return { ...(fate ? { fate: fate as "absorbed" | "discarded" | "platform-only" } : {}), ...(flags.has("reason") ? { reason: flags.get("reason")! } : {}) };
    };
    switch (action) {
      case "read": {
        const result = await api.changeRead(session, id);
        out(result, () => {
          for (const q of result.kept) console.log(`${q.id}: ${q.question} [${q.options.join(" | ")}] default ${q.default}`);
          for (const r of result.refused) console.log(`dropped: ${r}`);
          if (result.kept.length === 0) console.log("the diff reader asked nothing that was kept");
        });
        return changeExit(latest());
      }
      case "answer": {
        const result = api.changeAnswer(root, id, word(3, "the question"), word(4, "the answer"));
        out(result, () => console.log(`${result.id}: ${result.answer}`));
        return 0;
      }
      case "intent": {
        noBy();
        const change = api.changeIntent(root, id, word(3, "the intent"), { ...(flags.has("neutral") ? { neutral: true } : {}), ...(flags.has("key") ? { key: flags.get("key")! } : {}) });
        out(change, () => console.log(`${change.id}: intent recorded as ${change.intent?.decision}, round ${change.rounds.at(-1)?.n ?? 0}; next: sherpa change scenarios ${change.id}`));
        return changeExit(change);
      }
      case "scenarios": {
        const result = await api.changeScenarios(session, id);
        out(result, () => {
          console.log(result.added.length > 0 ? `added ${result.added.join(", ")}` : "no scenario added");
          if (result.dropped.length > 0) console.log(`not discriminating, left out: ${result.dropped.join(", ")}`);
          for (const r of result.refused) console.log(`refused ${r}`);
          console.log(`${id}: ${result.status}`);
        });
        return changeExit(latest());
      }
      case "packet-text": {
        const kept = packetText(root, id, word(3, "the packet's hash"));
        out(kept, () => console.log(kept.text));
        return 0;
      }
      case "packet": {
        const packet = api.changeBehaviorPacket(root, id);
        out(packet, () => {
          console.log(packet.text);
          packet.problems.forEach((p) => console.log(`not in words: ${p}`));
          console.log(`packet ${packet.hash}\nto sign it: sherpa change behavior ${id} ${packet.hash}`);
        });
        return packet.problems.length > 0 ? 1 : 0;
      }
      case "behavior": {
        noBy();
        const round = api.changeBehavior(root, id, word(3, "the packet's hash"), flags.get("key"));
        out(round, () => console.log(`${id} round ${round.n}: Behavior signed by ${round.behavior?.by}; locked ${round.behavior?.scenarios.join(", ")}`));
        return 0;
      }
      case "revise": {
        const result = await api.changeRevise(session, id);
        out(result, () => {
          for (const a of result.answers) console.log(`${a.finding}: ${a.exit} (${a.status})`);
          for (const q of result.questions) console.log(`question on ${q.finding}: ${q.question} [${q.options.join(" | ")}] default ${q.default}`);
          for (const r of result.refused) console.log(`refused: ${r}`);
          console.log(`${result.applied} operation(s) applied`);
        });
        return result.ok ? changeExit(latest()) : 1;
      }
      case "check": {
        const change = await api.changeCheck(session, id);
        out(change, () => printChange(change));
        return changeExit(change);
      }
      case "resolve": {
        const answer = word(4, "the answer");
        if (answer !== "code" && answer !== "intent" && answer !== "platform") return usage("a divergence is answered code, intent or platform");
        const change = api.changeResolve(root, id, word(3, "the question"), answer);
        out(change, () => printChange(change));
        return changeExit(change);
      }
      case "verify": {
        const result = await api.changeVerify(steps(), id);
        out(result, () => {
          for (const b of result.blocking) console.log(`blocks: ${b.check}: ${b.message}`);
          for (const a of result.advisory) console.log(`advice: ${a.id} (${a.severity}${a.verified ? ", evidence checked" : ""}): ${a.message}`);
          console.log(`${id}: Verify ${result.ok ? "passes" : "fails"} on ${result.hash.slice(0, 19)}; now ${latest().status}`);
        });
        return result.ok ? 0 : 1;
      }
      case "result-packet": {
        const packet = await api.changeResultPacket(steps(), id, fateOf());
        out(packet, () => {
          console.log(packet.text);
          packet.problems.forEach((p) => console.log(`not in words: ${p}`));
          console.log(`packet ${packet.hash}\nto sign it: sherpa change result ${id} ${packet.hash}`);
        });
        return packet.problems.length > 0 ? 1 : 0;
      }
      case "result": {
        noBy();
        const change = await api.changeResult(steps(), id, word(3, "the packet's hash"), { ...fateOf(), ...(flags.has("key") ? { key: flags.get("key")! } : {}) });
        out(change, () => printChange(change));
        return changeExit(change);
      }
      case "ready": {
        const result = await api.changeReady(steps(), id);
        out(result, () => {
          for (const g of result.g4) console.log(`G4 ${g.artifact}: ${g.status}`);
          console.log(`${id}: ${result.change.status}; ${result.count.decisions} decision(s), ${result.count.interactions} interaction(s), at most ${result.count.humanMinutes} human minute(s)`);
        });
        return changeExit(result.change);
      }
      case "status": {
        const result = api.changeStatus(root, id);
        out(result, () => {
          printChange(result.change);
          if (result.behind) console.log(`behind its base: ${result.behind}; to go on: sherpa change rebase ${id}`);
          console.log(`${result.count.decisions} decision(s), ${result.count.interactions} interaction(s)`);
        });
        return result.behind ? 3 : changeExit(result.change);
      }
      case "rebase": {
        const change = api.changeRebase(root, id);
        out(change, () => printChange(change));
        return changeExit(change);
      }
      case "count": {
        const count = api.changeCount(root, id);
        out(count, () => {
          for (const i of count.items) console.log(`${i.kind}: ${i.what}${i.holds ? "" : " (no longer holds)"}, ${i.minutes} min`);
          console.log(`${count.decisions} decision(s), ${count.interactions} interaction(s), at most ${count.humanMinutes} human minute(s)`);
        });
        return 0;
      }
      case "cost": {
        const cost = api.changeCost(root, id);
        out(cost, () => console.log(`${id}: $${cost.costUsd.toFixed(4)}, ${cost.machineMinutes} machine minute(s); ${cost.people.decisions} decision(s), ${cost.people.interactions} interaction(s), at most ${cost.people.humanMinutes} human minute(s)`));
        return 0;
      }
      case "resume": {
        const status = flow.flowResume(root, id);
        out(status, () => console.log(`${id}: resumed; it waits for ${status.waiting?.what ?? status.next ?? "nothing"}`));
        return 0;
      }
      case "decide": {
        noBy();
        const choice = word(3, "the choice");
        if (choice !== "freeze" && choice !== "close" && choice !== "park") return usage("the choice is freeze, close or park");
        const change = api.changeDecide(root, id, choice, flags.get("key"));
        out(change, () => printChange(change));
        return 0;
      }
    }
    return usage(`change ${action} is not a command`);
  }
  if (command === "e1 table") {
    const result = api.e1Table(root);
    out(result, () => console.log(`${readFileSync(resolve(root, result.table), "utf8")}written to ${result.report} and ${result.table}`));
    return 0;
  }
  if (command === "expect transcribe") {
    const result = await api.expectTranscribe(session, word(2, "the IR"), readFileSync(resolve(word(3, "the file of the expectation")), "utf8"));
    out(result, () => {
      console.log(result.scenarios.length > 0 ? stringify({ scenarios: result.scenarios }, { lineWidth: 0 }) : "no scenario: the vocabulary cannot say it");
      for (const r of result.refused) console.log(`refused ${r}`);
    });
    return 0;
  }
  if (command === "expect check") {
    const scenarios = ((parse(readFileSync(resolve(word(3, "the file of scenarios")), "utf8")) ?? {}) as { scenarios?: Record<string, unknown>[] }).scenarios ?? [];
    const result = api.expectCheck(root, word(2, "the IR"), scenarios);
    out(result, () => {
      for (const r of result.results) console.log(`${r.id}: ${r.ok ? "passes" : `fails (${r.failure})`} on ${result.ir} ${result.version}`);
      if (result.results.length === 0) console.log("no scenario to run");
    });
    return result.results.every((r) => r.ok) ? 0 : 1;
  }
  if (command === "inbox list") {
    const result = api.inboxList(root);
    out(result, () => {
      if (result.entries.length === 0) console.log("nothing waits for anyone");
      for (const e of result.entries) console.log(`${e.person}: ${e.subject} ${e.question} ${e.status}${e.due ? `, due ${e.due.slice(0, 10)}` : ""}${e.delegated ? " (delegated)" : ""}: ${e.text}`);
    });
    return 0;
  }
  if (command === "inbox notify") {
    const result = api.inboxNotify(root);
    out(result, () => console.log(result.command ? `${result.events.length - result.failed.length} told, ${result.failed.length} failed` : `no notify.command in your settings: ${result.events.length} event(s) not told`));
    return result.failed.length > 0 ? 1 : 0;
  }
  if (command === "inbox reopen") {
    const result = api.inboxReopen(root, word(2, "the subject"), word(3, "the question"), flags.get("key"));
    out(result, () => console.log(`reopened by ${result.decision}, due ${result.due.slice(0, 10)}`));
    return 0;
  }
  if (command === "decision add") {
    noBy();
    const side = flags.get("side");
    if (side !== undefined && side !== "spec" && side !== "code") return usage("--side is spec or code");
    const result = api.decisionAdd(root, word(2, "the log"), word(3, "the decision"), {
      ...(flags.has("supersedes") ? { supersedes: flags.get("supersedes")! } : {}),
      ...(side ? { side } : {}),
      ...(flags.has("touches") ? { touches: flags.get("touches")!.split(",").map((t) => t.trim()).filter(Boolean) } : {}),
      ...(flags.has("change") ? { change: flags.get("change")! } : {}),
      ...(flags.has("key") ? { key: flags.get("key")! } : {}),
    });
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
      noBy();
      const finding = api.findingDecide(root, gate, artifact, id, action, need("reason"), flags.get("key"));
      out(finding, () => console.log(`${finding.id}: ${finding.status}`));
      return 0;
    }
    return usage(`finding ${action} is not a command`);
  }
  if (words[0] === "workspace") {
    const result = api.workspaceState(root);
    out(result, () => console.log(JSON.stringify(result, null, 2)));
    return 0;
  }
  if (command === "file read") {
    const result = api.fileRead(root, word(2, "the file"));
    out(result, () => process.stdout.write(result.encoding === "utf8" ? result.text : Buffer.from(result.text, "base64")));
    return 0;
  }
  if (words[0] === "serve") {
    const watch = flags.has("watch") ? Number(flags.get("watch")) : 30;
    if (!(Number.isFinite(watch) && watch >= 0)) return usage("--watch is a number of seconds, 0 for none");
    const rpc = new RpcServer(root, {}, { engine: ENGINE_VERSION, watchSeconds: watch });
    const unwatch = rpc.watch(watch);
    if (flags.has("port")) {
      const served = await serveWebSocket(rpc, { port: Number(flags.get("port")), ...(flags.has("host") ? { host: flags.get("host")! } : {}), ...(flags.has("token") ? { token: flags.get("token")! } : {}) });
      const address = { url: served.url, port: served.port, token: served.token };
      // For an IDE that starts the server: the address in a file only its owner reads, not on a stream another program may log.
      if (flags.has("token-file")) {
        writeFileSync(resolve(flags.get("token-file")!), `${JSON.stringify(address)}\n`, { mode: 0o600 });
        chmodSync(resolve(flags.get("token-file")!), 0o600);
      }
      // The address and the token go to standard error: standard output stays free for a client that reads it.
      console.error(json ? JSON.stringify(address) : `sherpa serves ${root} at ${served.url}`);
      await new Promise<void>((resolve) => {
        const stop = (): void => void served.close().then(resolve);
        process.once("SIGINT", stop);
        process.once("SIGTERM", stop);
      });
      unwatch();
      return 0;
    }
    await serveStdio(rpc);
    unwatch();
    return 0;
  }
  if (words[0] === "eval") {
    if (flags.has("blocked")) {
      const result = api.evalBlocked(root);
      out(result, () => {
        for (const [role, why] of Object.entries(result)) console.log(`${role}: ${why.join(", ")}`);
        console.log(Object.keys(result).length === 0 ? "G0 blocks no role" : `G0 blocks ${Object.keys(result).length} role(s) until a new baseline is accepted`);
      });
      return Object.keys(result).length === 0 ? 0 : 1;
    }
    if (flags.has("canary")) {
      const result = await api.evalCanary(session, { ...(flags.has("case") ? { cases: flags.get("case")!.split(",") } : {}), keep: flags.has("keep") });
      out(result, () => {
        for (const c of result.canary.cases) {
          console.log(`${c.id} (${c.kind}): ${c.problems.length > 0 ? "fell" : "holds"}  ${JSON.stringify(c.metrics ?? {})}`);
          c.problems.forEach((p) => console.log(`  ${p}`));
        }
        for (const [role, why] of Object.entries(result.canary.roles)) console.log(`${role}: drifted; ${why.join("; ")}`);
        console.log(`canary: ${result.canary.status}, written to ${result.path}; nothing was accepted`);
      });
      return result.canary.status === "pass" ? 0 : 1;
    }
    if (flags.has("check")) {
      const result = api.evalCheck(root);
      out(result, () => console.log(result.ok ? `nothing G0 watches changed since the baseline ${result.baseline?.["acceptedBy"]} accepted at ${result.baseline?.["acceptedAt"]}` : `G0: changed since the accepted baseline: ${result.changed.join(", ")}. Run "sherpa eval" and accept its result`));
      return result.ok ? 0 : 1;
    }
    const result = (await api.evalRun(session, { ...(flags.has("case") ? { cases: flags.get("case")!.split(",") } : {}), keep: flags.has("keep"), ...(flags.has("accept") ? { accept: flags.get("key") ?? "" } : {}) })) as any;
    out(result, () => {
      for (const c of result.cases) {
        console.log(`${c.id} (${c.kind}): ${c.failed.length > 0 ? "fail" : "pass"}  ${JSON.stringify(c.metrics ?? {})}  $${(c.costUsd ?? 0).toFixed(4)}, ${c.calls ?? 0} call(s)${c.workspace ? `  ${c.workspace}` : ""}`);
        for (const l of c.labels ?? []) console.log(`  ${l.agrees ? "agrees   " : "DISAGREES"} ${l.expect.padEnd(7)} ${l.match}${(l.found ?? []).length > 0 ? `  found ${l.found.join(", ")}` : ""}`);
        for (const [target, t] of Object.entries((c.targets ?? {}) as Record<string, any>)) console.log(`  ${target}: ${t.firstPass}/${t.irs} IR(s) passed their first check, ${t.testsPassed}/${t.tests} test(s) passed, ${t.gaps} gap(s)  ${JSON.stringify(t.statuses)}`);
        c.failed.forEach((f: string) => console.log(`  ${f}`));
      }
      console.log(`summary: ${JSON.stringify(result.summary)}`);
      if (result.baseline) console.log(`baseline (${result.baseline.acceptedBy}, ${result.baseline.acceptedAt}): ${JSON.stringify(result.baseline.summary)}${result.baseline.changed.length > 0 ? `; changed since: ${result.baseline.changed.join(", ")}` : ""}`);
      else console.log("there is no accepted baseline yet");
      result.regressed.forEach((r: string) => console.log(`regression: ${r}`));
      console.log(`G0: ${result.status}${result.partial ? " (a part of the suite; not compared with the baseline as a whole)" : ""}${result.accepted ? `; accepted as ${result.accepted}` : ""}`);
    });
    return result.status === "pass" ? 0 : 1;
  }
  if (words[0] === "metrics") {
    const m = api.metrics(root, flags.get("run")) as any;
    out(m, () => {
      const row = (name: string, s: any) => console.log(`  ${name.padEnd(24)} ${String(s.calls).padStart(5)} call(s) ${String(s.cached).padStart(4)} cached  $${s.costUsd.toFixed(4).padStart(8)}  in ${s.inputTokens + s.cacheReadTokens + s.cacheWriteTokens} out ${s.outputTokens}`);
      console.log(`${m.runs} run(s)`);
      row("total", m.total);
      for (const [title, group] of [["by role", m.byRole], ["by model", m.byModel], ["by gate", m.byGate]] as const) {
        if (Object.keys(group).length === 0) continue;
        console.log(`${title}:`);
        for (const [name, s] of Object.entries(group)) row(name, s);
      }
      console.log("by IR:");
      for (const ir of m.irs) console.log(`  ${ir.id.padEnd(24)} ${ir.status.padEnd(7)} ${String(ir.calls).padStart(5)} call(s)  $${ir.costUsd.toFixed(4).padStart(8)}  findings ${ir.findings.blocking} blocking, ${ir.findings.advisory} advisory, ${ir.findings.open} open  spec gaps ${ir.specGaps}`);
      for (const [target, g] of Object.entries(m.generation as Record<string, any>)) console.log(`generation ${target}: ${g.irs} IR run(s), first-pass rate ${g.firstPassRate ?? "n/a"}, test pass rate ${g.testPassRate ?? "n/a"}, ${g.failedChecks} failed check(s), ${g.gaps} gap(s)`);
      for (const [gate, g] of Object.entries(m.gates as Record<string, any>)) console.log(`gate ${gate}: ${Object.entries(g).map(([k, v]) => `${v} ${k}`).join(", ")}`);
      for (const [target, t] of Object.entries((m.targets ?? {}) as Record<string, any>)) console.log(`target ${target}: ${t.units.total} unit(s) (${t.units.template} template, ${t.units.data} data, ${t.units.model} model), ${JSON.stringify(t.states)}, drift ${t.drift}, G3 approved ${Object.values(t.g3).filter(Boolean).length}/${Object.keys(t.g3).length}`);
      console.log(`stops: ${m.stops.refused} refused, ${m.stops.paused} paused, ${m.stops.retries} retries`);
    });
    return 0;
  }
  if (words[0] === "drift") {
    if (flags.has("restore")) {
      const result = api.driftRestore(root, flags.get("target"));
      out(result, () => {
        result.restored.forEach((path) => console.log(`restored ${path}`));
        result.left.forEach((e) => console.log(`${e.state.padEnd(8)} ${e.path}: ${e.message}`));
      });
      return result.left.length > 0 ? 1 : 0;
    }
    const result = api.driftCheck(root, flags.get("target"));
    const drifted = result.entries.filter((e) => e.state === "edited" || e.state === "missing" || e.state === "unknown");
    out(result, () => {
      result.entries.forEach((e) => console.log(`${e.state.padEnd(8)} ${e.path}: ${e.message}`));
      console.log(drifted.length > 0 ? `${drifted.length} file(s) are not what the engine wrote; "sherpa drift --restore" puts back what it can` : result.entries.length > 0 ? `${result.entries.length} file(s) wait for "sherpa generate"; nothing was edited by hand` : "the generated code is what the engine wrote");
    });
    // An input that changed is no drift: the code waits to be generated again. A commit is refused only for a change nobody declared.
    return drifted.length > 0 ? 1 : 0;
  }
  if (command === "approvers list") {
    const result = api.approversList(root);
    out(result, () => {
      result.people.forEach((p) => console.log(`${p.id.padEnd(16)} ${p.name}`));
      console.log(result.ok ? `${result.versions} version(s); the chain holds and its root is trusted here` : `nobody can approve: ${result.problems.join("; ")}`);
    });
    return result.ok ? 0 : 1;
  }
  if (command === "approvers sign") {
    const result = api.approversSign(root, word(2, "the file of people"), flags.get("key"));
    out(result, () => console.log(`${result.path} written, version ${result.version}${result.root ? `; its root is ${result.root}: run "sherpa approvers trust" on every machine that approves` : ""}`));
    return 0;
  }
  if (command === "approvers simulate") {
    const result = api.approversSimulate(root);
    out(result, () => console.log(`simulated-owner signs here with ${result.key}  ${result.ratified} record(s) ratified. Not a person: never for a real project`));
    return 0;
  }
  if (command === "approvers trust") {
    const result = api.approversTrust(root);
    out(result, () => console.log(`trusted ${result.root} in ${result.settings}`));
    return 0;
  }
  if (command === "approvals ratify") {
    const result = api.approvalsRatify(root, flags.get("key"));
    out(result, () => console.log(`ratified ${result.records} approval record(s)${result.baseline ? " and the G0 baseline" : ""}`));
    return 0;
  }
  if (command === "ir revise") {
    const result = await api.irRevise(session, word(2, "the IR"));
    out(result, () => {
      for (const a of result.answers) console.log(`${a.finding}: ${a.exit} (${a.status})`);
      for (const q of result.questions) console.log(`question on ${q.finding}: ${q.question} [${q.options.join(" | ")}] default ${q.default}`);
      for (const r of result.refused) console.log(`refused: ${r}`);
      for (const d of result.diagnostics) console.log(`${d.file}:${d.range.start.line + 1} ${d.ruleId}: ${d.message}`);
      console.log(result.answers.length === 0 && result.refused.length === 0 ? "no open finding to answer" : `${result.applied} operation(s) applied`);
    });
    return result.ok ? 0 : 1;
  }
  if (command === "ir replay") {
    const result = api.irReplay(root, words[2]);
    out(result, () => {
      for (const f of result.files) console.log(`${f.file}: ${f.ok ? `${f.operations} operation(s) give the same bytes` : f.problem}`);
      if (result.files.length === 0) console.log("no draft to replay");
    });
    return result.ok ? 0 : 1;
  }
  if (command === "vectors write" || command === "walks write") {
    const result = api.oracleWrite(root, word(2, "the IR"), words[0] === "walks" ? "walks" : "vectors");
    out(result, () => {
      console.log(result.changed ? `${result.file} written` : `${result.file} unchanged`);
      for (const r of result.records) console.log(`  changed: ${r}`);
      if (result.changed) console.log(`the tests of ${result.ir} change at the next "sherpa generate", and G3 opens again`);
    });
    return 0;
  }
  if (command === "lock migrate") {
    const result = api.lockMigrate(root, flags.get("target"));
    out(result, () => {
      for (const t of result.targets) console.log(t.already ? `${t.target}: already in the current format` : t.refused.length > 0 ? `${t.target}: not migrated; these files are not what the lock says: ${t.refused.join(", ")}` : `${t.target}: ${t.files} file(s) migrated`);
    });
    return result.ok ? 0 : 1;
  }
  if (words[0] === "hand") {
    const action = word(1, "the action");
    if (action === "list") {
      const result = api.handStatus(root);
      out(result, () => {
        if (result.records.length === 0) console.log("no code people write is kept");
        for (const r of result.records) console.log(`${r.target} ${r.path}: ${r.rung}${r.reason ? ` (${r.reason})` : ""}, ${r.status}, owner ${r.owner}, kept ${r.keeps} time(s)`);
        for (const [target, counts] of Object.entries(result.counts)) console.log(`${target}: ${JSON.stringify(counts)}`);
      });
      return 0;
    }
    if (action === "notify") {
      const result = api.handNotifyRun(root);
      out(result, () => console.log(result.command ? `${result.events.length - result.failed.length} told, ${result.failed.length} failed` : `no notify.command in your settings: ${result.events.length} event(s) not told`));
      return result.failed.length > 0 ? 1 : 0;
    }
    if (action !== "adopt" && action !== "declare" && action !== "decide" && action !== "cap") return usage(`hand ${action} is not a command`);
    const target = need("target");
    if (action === "adopt") {
      const rung = need("rung");
      if (rung !== "seed" && rung !== "unit") return usage("--rung is seed or unit");
      const record = await api.handAdopt(session, target, word(2, "the file"), { rung, ...(flags.has("reason") ? { reason: flags.get("reason")! } : {}), ...(flags.has("owner") ? { owner: flags.get("owner")! } : {}), ...(flags.has("key") ? { key: flags.get("key")! } : {}) });
      out(record, () => console.log(`${record.path}: kept as a ${record.rung}${record.reason ? ` (${record.reason})` : ""}, owner ${record.owner}`));
      return 0;
    }
    if (action === "declare") {
      const result = api.handDeclare(root, target, word(2, "the file"), flags.get("note"));
      out(result, () => console.log(`${result.path}: ${result.state}`));
      return 0;
    }
    if (action === "decide") {
      const choice = word(3, "the choice");
      if (choice !== "keep" && choice !== "accept" && choice !== "adapt") return usage("the choice is keep, accept or adapt");
      const result = await api.handDecide(session, target, word(2, "the file"), choice, flags.get("key"));
      out(result, () => console.log(`${word(2, "the file")}: ${result.choice}`));
      return result.check.ok ? 0 : 1;
    }
    const result = api.handCap(root, target, word(2, "the IR"), flags.get("key"));
    out(result, () => console.log(`${result.ir} on ${result.target}: ${result.count} unit(s) of code people write accepted by ${result.by}`));
    return 0;
  }
  if (command === "tools gradle") {
    console.error('"sherpa tools gradle" is deprecated and goes in the next version: use "sherpa tools ensure android --tool gradle"');
    const result = await api.toolsGradle(root, flags.get("version"));
    out(result, () => console.log(`Gradle ${result.version}: ${result.path}${result.downloaded ? " (downloaded)" : " (already there)"}`));
    return 0;
  }
  if (command === "tools ensure") {
    const result = await api.toolsEnsure(root, words[2], flags.get("tool"));
    out(result, () => result.tools.forEach((t) => console.log(`${t.target} ${t.name} ${t.version}: ${t.path}${t.downloaded ? " (downloaded)" : " (already there)"}`)));
    return 0;
  }
  if (words[0] === "target") {
    const action = word(1, "the action");
    const env = flags.get("env");
    if (env !== undefined && env !== "debug" && env !== "release") return usage("--env is debug or release");
    const app = flags.has("app") ? { app: flags.get("app")! } : {};
    if (action === "show") {
      const result = api.targetShow(root, words[2], { ...app, ...(env ? { env } : {}), ...(flags.has("group") ? { group: flags.get("group")! } : {}) });
      out(result, () => {
        for (const t of result.targets) {
          console.log(`${t.target}:`);
          for (const s of t.settings) console.log(`  ${String(s["field"]).padEnd(20)} ${String(s["scope"]).padEnd(9)} ${s["value"] ?? s["reference"] ?? "(unset)"}  ${s["source"] ?? ""}`);
        }
        result.problems.forEach((p) => console.log(`${p.severity} ${p.rule} ${p.message}`));
      });
      return 0;
    }
    if (action === "link") {
      // --set may be given many times.
      const sets = argv.flatMap((a, i) => (a === "--set" && argv[i + 1] !== undefined ? [argv[i + 1]!] : []));
      if (sets.length === 0) return usage("target link takes --set <field>[@<env>]=<value>, once per setting");
      const result = api.targetLink(root, word(2, "the target"), sets, { ...app, ...(flags.has("key") ? { key: flags.get("key")! } : {}), ...(flags.has("per-project") ? { perProject: true } : {}) });
      out(result, () => {
        result.written.forEach((w) => console.log(`${w["field"]}${w["env"] ? `@${w["env"]}` : ""} (${w["scope"]}): ${w["path"]}`));
        if (result.record) console.log(`release record version ${result.record.version}: ${result.record.path}`);
      });
      return 0;
    }
    if (action === "unlink") {
      const fields = words.slice(3);
      if (fields.length === 0) return usage("target unlink takes the fields to remove");
      const result = api.targetUnlink(root, word(2, "the target"), fields, { ...app, ...(flags.has("key") ? { key: flags.get("key")! } : {}), ...(flags.has("per-project") ? { perProject: true } : {}) });
      out(result, () => {
        result.removed.forEach((w) => console.log(`removed ${w["field"]} (${w["scope"]}): ${w["path"]}`));
        if (result.record) console.log(`release record version ${result.record.version}: ${result.record.path}`);
      });
      return 0;
    }
    if (action === "secret") {
      if (flags.has("ref") === flags.has("prompt")) return usage("target secret takes --ref <reference> or --prompt");
      const result = api.targetSecret(root, word(2, "the target"), word(3, "the field"), flags.has("prompt") ? { prompt: true } : { ref: flags.get("ref")! });
      out(result, () => console.log(`${result.field}: ${result.reference} (${result.path})`));
      return 0;
    }
    if (action === "check") {
      const result = await api.targetCheck(root, words[2], { ...app, ...(env ? { env } : {}), ...(flags.has("online") ? { online: true } : {}) });
      out(result, () => {
        for (const t of result.targets) {
          console.log(`${t.target}: ${t.status}`);
          t.diagnostics.forEach((d) => console.log(`  ${line(d)}`));
          t.missing.forEach((m) => console.log(`  missing ${m}`));
        }
      });
      return GATE_EXIT[result.status];
    }
    return usage(`target ${action} is not a command`);
  }
  if (command === "release propose" || (command === "release cut" && words[3] === undefined)) {
    const result = api.releasePropose(root, words[2]);
    out(result, () => console.log(JSON.stringify(result, null, 2)));
    return 0;
  }
  if (command === "release cut") {
    const result = api.releaseCut(root, word(2, "the app"), word(3, "the version"), flags.get("key"));
    out(result, () => console.log(`${result.app} ${result.version}, build ${result.build}: record version ${result.record.version} (${result.record.path})`));
    return 0;
  }
  if (command === "release show") {
    const result = api.releaseShow(root, words[2]);
    out(result, () => {
      console.log(result.head ? `${result.app}: ${JSON.stringify(result.head)}` : `${result.app} has no release record`);
      console.log(`${result.history.length} version(s)`);
      result.problems.forEach((p) => console.log(`problem: ${JSON.stringify(p)}`));
    });
    return result.problems.length > 0 ? 1 : 0;
  }
  if (command === "delivery show") {
    const result = api.deliveryShow(root, words[2]);
    out(result, () => Object.entries(result.targets).forEach(([t, d]) => console.log(`${t}: ${d.form} (from ${d.source})${d.offered ? "" : ", not offered by the pack"}`)));
    return 0;
  }
  if (command === "library surface") {
    const result = api.librarySurfaceOf(root, word(2, "the composition"), need("target"));
    out(result, () => console.log(JSON.stringify(result, null, 2)));
    return 0;
  }
  if (command === "app facts") {
    const result = api.appFactsOf(root, word(2, "the composition"), need("target"));
    out(result, () => console.log(JSON.stringify(result, null, 2)));
    return 0;
  }
  if (words[0] === "replay") {
    const result = api.replayRun(root);
    out(result, () => {
      for (const t of result.targets) {
        const said = [...t.wouldWrite.map((p) => `would write ${p}`), ...t.wouldRemove.map((p) => `would remove ${p}`), ...t.wouldCall.map((p) => `would call a model for ${p}`), ...t.wouldRevalidate.map((p) => `would check again ${p}`)];
        console.log(`${t.target}: ${said.length === 0 ? "0 writes, 0 calls" : said.join("; ")}`);
      }
      for (const e of result.drift) console.log(`drift: ${e.path} ${e.state}`);
      for (const f of result.provenance.files.filter((x) => !x.ok)) console.log(`replay: ${JSON.stringify(f)}`);
      console.log(result.ok ? "replay: ok" : "replay: failed");
    });
    return result.ok ? 0 : 1;
  }
  if (command === "hook install") {
    const result = api.hookInstall(root);
    out(result, () => console.log(`pre-commit hook written: ${result.path}`));
    return 0;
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
      out(result, () => {
        result.units.forEach((u) => console.log(`${String(u["state"]).padEnd(8)} ${String(u["writer"]).padEnd(8)} ${result.root}/${u["path"]}`));
        result.waiting.forEach((w) => console.log(`${w.ir}: waits; ${w.why}`));
      });
      return 0;
    }
    if (flags.has("reuse")) {
      const reused = api.generateReuse(root, resolve(flags.get("reuse")!));
      if (!flags.has("json")) console.log(`${reused.taken} file(s) models wrote taken from ${flags.get("reuse")}${reused.skipped.length ? `; left out, not what their lock says: ${reused.skipped.join(", ")}` : ""}`);
    }
    if (flags.has("proof")) {
      if (!flags.has("cold")) return usage("--proof goes with --cold");
      const k = flags.has("k") ? Number(flags.get("k")) : undefined;
      if (k !== undefined && !(Number.isInteger(k) && k > 0)) return usage("--k is a whole number above zero");
      const proof = await api.coldProof(session, target, { ...(k !== undefined ? { k } : {}), ...(flags.has("units") ? { units: flags.get("units")!.split(",").map((u) => u.trim()).filter(Boolean) } : {}) });
      out(proof, () => {
        for (const c of proof.chosen) console.log(`chosen ${c.unit} (${c.kind}): ${c.why}`);
        for (const r of proof.runs) console.log(`run ${r.run}: ${r.units.map((u) => `${u.unit} ${u.how}, ${u.status}${u.firstPass ? ", first pass" : ""}`).join("; ")}`);
        console.log(`the cold proof on ${proof.target} ${proof.holds ? "holds" : "does not hold"} over ${proof.k} run(s); report: ${proof.report}`);
      });
      return proof.holds ? 0 : 1;
    }
    const result = flags.has("cold") ? await api.generateCold(session, target, words[1]) : await api.generateRun(session, target, words[1]);
    out(result, () => {
      console.log(`${result.written.length} file(s) written by programs under ${result.root}`);
      for (const ir of result.irs) {
        const by = (how: string) => ir.units.filter((u) => u.how === how).length;
        console.log(`${ir.ir}: ${ir.status} (${by("current")} current, ${by("cache")} from cache, ${by("model")} written, ${by("repair")} repaired; ${ir.attempts.map((a) => `${a.role} ${a.checks} failed check(s)`).join(", ") || "no repair"})`);
        if (ir.gap) console.log(`  spec gap at ${ir.gap.element}: ${ir.gap.question}`);
        if (ir.defect) console.log(`  test defect reported for ${ir.defect.test}: ${ir.defect.reason}`);
        if (ir.check && !ir.check.ok) ir.check.problems.slice(0, 20).forEach((p) => console.log(`  ${ir.check!.stage}: ${p.file ?? ""}${p.line ? `:${p.line}` : ""} ${p.message}`));
        (ir.outside ?? []).forEach((o) => console.log(`  changed outside the IR's change: ${o.unit} at ${o.region}`));
        (ir.escalations ?? []).forEach((e) => console.log(`  escalated to its owner (${e.kind}): ${e.path}; decide with "sherpa hand decide ${e.path} <keep|accept|adapt> --target ${target}" (default ${e.default})`));
      }
      result.waiting.forEach((w) => console.log(`${w.ir}: waits; ${w.why}`));
    });
    // An escalation of code people write waits for its owner (0090), like a gap or a defect of a test.
    return result.ok ? 0 : result.irs.some((i) => i.status === "needs-human" || i.status === "gap" || i.status === "test-defect" || (i.escalations ?? []).length > 0) ? 3 : 1;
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
      case "views":
        console.log(JSON.stringify(api.viewVectorsOf(root, word(2, "the IR")), null, 2));
        return 0;
      case "vectors":
        console.log(JSON.stringify(api.irVectors(root, word(2, "the IR")), null, 2));
        return 0;
      case "read": {
        const view = flags.get("view") ?? "yaml";
        if (view !== "yaml" && view !== "markdown") return usage("--view is yaml or markdown");
        const result = api.irRead(root, word(2, "the IR"), view);
        out(result, () => process.stdout.write(`${result.text}${result.text.endsWith("\n") ? "" : "\n"}# ${result.path} ${result.fileVersion}\n`));
        return 0;
      }
      case "refs": {
        const result = api.irRefs(root, word(2, "the IR"), word(3, "the element"));
        out(result, () => {
          if (result.declaration) console.log(`${result.declaration.file}:${result.declaration.line} declaration`);
          else console.log(`${result.element} is not a top-level element of ${result.ir}`);
          for (const r of result.references) console.log(`${r.file}:${r.line} ${r.kind}${r.frozen ? " (frozen)" : ""} ${r.path.join("/")}: ${r.text}`);
        });
        return 0;
      }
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
    } else if (error instanceof Waiting) {
      // Exit 3: the subject waits for a person (a question), or is parked until one is reopened.
      if (json) console.log(JSON.stringify({ status: error.status, subject: error.subject, questions: error.questions.map((q) => ({ id: q.id, due: q.due })), message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 3;
    } else if (error instanceof ChangeStopped) {
      // Exit 3: a change stopped at a limit or a cap of its cost, and a person decides whether it goes on.
      if (json) console.log(JSON.stringify({ status: "needs-human", message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 3;
    } else if (error instanceof ChangeBehind) {
      // Exit 3: the base of the Change moved; a person rebases it.
      if (json) console.log(JSON.stringify({ status: "behind", message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 3;
    } else if (error instanceof ChangeCancelled) {
      if (json) console.log(JSON.stringify({ status: "cancelled", message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 4;
    } else if (error instanceof UnknownField) {
      if (json) console.log(JSON.stringify({ status: "usage", message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 2;
    } else if (error instanceof RenameRefused) {
      if (json) console.log(JSON.stringify({ status: "refused", rule: error.rule, message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 5;
    } else if (error instanceof Locked) {
      if (json) console.log(JSON.stringify({ status: "paused", reason: "locked", holder: error.holder, message: error.message }, null, 2));
      else console.error(error.message);
      process.exitCode = 4;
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
