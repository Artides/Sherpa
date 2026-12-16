import { resolve as resolveElement } from "../spec/reviser.js";
import { tempFolder } from "../random.js";
import { loadApprovers, personOfKey } from "../approvers.js";
import { loadRatification } from "../gates/approvals.js";
import { canonical, fingerprintOf, gitAuthor, NAMESPACES, sign, signingMode, verify } from "../signing.js";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, relative, resolve } from "node:path";
import { parse, stringify } from "yaml";
import { ENGINE_ROOT } from "../ir/validate.js";
import { asArray, hashOf, sha256, type Obj } from "../util.js";
import { openChange } from "../backport/loop.js";
import { unifiedDiff } from "../backport/diff.js";
import { clockNow } from "../clock.js";

/** What running one golden case needs from the engine. Given by the caller so that this module does not depend on the API it is part of. */
export interface EvalEngine {
  generate(root: string, target: string): Promise<{ irs: { ir: string; status: string; attempts: { checks: number }[]; check?: { tests: { passed: boolean }[] } }[] }>;
  /** Runs one judge or author alone on the copy: the verifier and the probe of G2, and the kinds of 0077 (risk, skill, write, repair). */
  inspect(root: string, artifact: string, layer: "verifier" | "probe" | "risk" | "skill" | "write" | "repair" | "diff"): Promise<{ id: string; severity: string }[]>;
  /** Opens a draft of a frozen IR, seeds a defect and its findings, and lets the reviser answer them. */
  revise(root: string, artifact: string, seed: { edits: Obj[]; findings: Obj[] }): Promise<{ answers: { finding: string; exit: string; status: string }[]; refused: string[]; diagnostics: unknown[]; text: string; replayed: boolean }>;
  /** Opens a draft of a frozen feature without its scenarios, seeds a defect, and lets the scenario writer propose; runs what it proposed on the seeded draft and on the feature as it was. */
  scenarios(root: string, artifact: string, seed: { edits: Obj[] }): Promise<{ proposed: string[]; refused: string[]; repaired?: string[]; onSeeded: { id: string; ok: boolean }[]; onCorrect: { id: string; ok: boolean; covers: string[] }[]; elements: string[] }>;
  /** Runs an interview from a request with a scripted developer, and writes the brief; gives the transcript and the brief (0081). */
  interview?(root: string, input: { id: string; request: string; ask: (question: string, turn: Obj) => Promise<string>; readBack: number; questions: number }): Promise<{ turns: Obj[]; brief?: Obj }>;
  /** An incremental interview on the copy's brief with a scripted developer, the merge, and with `propose` G1 then the IR writer beside the frozen files (0172). */
  delta?(root: string, input: { brief: string; request: string; ask: (question: string, turn: Obj) => string; propose: boolean }): Promise<{ turns: Obj[]; before: Obj; after?: Obj; refused?: string[]; written?: { ok: boolean; files: string[]; edited: string[] }; frozenBefore: Record<string, string>; frozenAfter: Record<string, string> }>;
  costOf(root: string): { costUsd: number; calls: number };
  note?(entry: Obj): void;
}

export interface EvalOptions {
  /** Only these cases. */
  cases?: string[];
  /** Keep the working copies, to look at what a case did. */
  keep?: boolean;
  /** Leave out the golden cases of the engine and run the project's own only. */
  projectOnly?: boolean;
}

const BUILD_OUTPUT = new Set(["build", ".build", ".gradle", ".kotlin", ".swiftpm", "DerivedData", "node_modules"]);

function filesUnder(dir: string, rel = ""): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .sort()
    .flatMap((name) => (statSync(join(dir, name)).isDirectory() ? (BUILD_OUTPUT.has(name) ? [] : filesUnder(join(dir, name), `${rel}${name}/`)) : [`${rel}${name}`]));
}

const treeHash = (dir: string): string => hashOf(filesUnder(dir).map((path) => [path, sha256(readFileSync(join(dir, path)))]));

function casesDirs(root: string): { dir: string; base: string }[] {
  // The golden cases of the engine run on its sample; a project adds its own under .sherpa/evals/cases, and they run on the project.
  return [
    { dir: join(ENGINE_ROOT, "evals", "cases"), base: join(ENGINE_ROOT, "examples", "notes") },
    { dir: join(root, ".sherpa", "evals", "cases"), base: root },
  ].filter((c) => existsSync(c.dir));
}

export function loadCases(root: string, projectOnly = false): Obj[] {
  return casesDirs(root)
    .filter((c) => !projectOnly || c.base === root)
    .flatMap(({ dir, base }) =>
    readdirSync(dir)
      .filter((name) => name.endsWith(".yaml"))
      .sort()
      .map((name) => ({ ...(parse(readFileSync(join(dir, name), "utf8")) as Obj), base, file: join(dir, name) })),
  );
}

/**
 * What G0 watches, by group: a change to any of these is a change the eval suite must see before it is used.
 * Prompts, schemas and profiles are the engine's; rules, packs and the pinned models are the project's.
 */
export function fingerprint(root: string): Record<string, string> {
  const config = existsSync(join(root, ".sherpa", "config.yaml")) ? (parse(readFileSync(join(root, ".sherpa", "config.yaml"), "utf8")) as Obj) : {};
  // Sampling is part of a role (S0-05); unset, it adds nothing to the hash, which stays what it was.
  const roles = Object.fromEntries(Object.entries((config["roles"] ?? {}) as Record<string, Obj>).map(([role, r]) => [role, { model: r["model"], effort: r["effort"], samples: r["samples"], aggregate: r["aggregate"], k: r["k"] }]));
  // The project's own profiles are read beside the engine's (S0-19, OD-19): a change to one is a change G0 must see.
  const own = join(root, ".sherpa", "profiles");
  return {
    prompts: treeHash(join(ENGINE_ROOT, "prompts")),
    schemas: treeHash(join(ENGINE_ROOT, "schemas")),
    profiles: existsSync(own) ? hashOf([treeHash(join(ENGINE_ROOT, "profiles")), treeHash(own)]) : treeHash(join(ENGINE_ROOT, "profiles")),
    cases: hashOf(casesDirs(root).map((c) => treeHash(c.dir))),
    rules: treeHash(join(root, ".sherpa", "rules")),
    // The skills of a pack are part of the pack.
    packs: treeHash(join(root, ".sherpa", "packs")),
    models: hashOf({ provider: config["provider"], roles }),
  };
}

/**
 * The prompts each role is given, by file name under prompts/. A prompt no role claims would escape G0's groups; a test
 * holds every file to a role.
 */
export const ROLE_PROMPTS: Record<string, string[]> = {
  interviewer: ["interviewer", "brief-writer", "interviewer-delta", "brief-delta-writer"],
  irWriter: ["ir-writer", "ir-semantics", "ir-delta"],
  irReviser: ["ir-reviser", "ir-semantics"],
  scenarioWriter: ["scenario-writer", "scenario-ports", "ir-semantics"],
  verifier: ["verify-contradictions", "verify-coverage", "verify-fact", "verify-rule", "verify-trace", "verify-skill", "ir-semantics"],
  implementerProxy: ["probe", "ir-semantics", "probe-reading"],
  implementer: ["implementer", "implementer-repair", "ir-semantics"],
  escalationImplementer: ["implementer", "implementer-repair", "ir-semantics"],
  highRiskReviewer: ["review-risk-code", "review-risk-spec", "ir-semantics"],
  diffReader: ["diff-reader", "cross-platform", "ir-semantics"],
};

/** The roles each kind of G0 case measures. */
export const CASE_ROLES: Record<string, string[]> = {
  generate: ["implementer", "escalationImplementer"],
  verifier: ["verifier"],
  probe: ["implementerProxy"],
  revise: ["irReviser"],
  scenario: ["scenarioWriter"],
  skill: ["verifier"],
  risk: ["highRiskReviewer"],
  write: ["irWriter"],
  repair: ["escalationImplementer"],
  interview: ["interviewer"],
  diff: ["diffReader"],
  delta: ["interviewer", "irWriter"],
};

/** The shared groups of the fingerprint and the roles a change to each binds (0070). */
// The probe reads each pack's manifest and its implementer skill (0162): a change to a pack is a change to the probe.
const SHARED: Record<string, string[] | "all"> = { schemas: "all", profiles: "all", rules: "all", packs: ["implementer", "escalationImplementer", "verifier", "implementerProxy"] };

function configOf(root: string): Obj {
  return existsSync(join(root, ".sherpa", "config.yaml")) ? (parse(readFileSync(join(root, ".sherpa", "config.yaml"), "utf8")) as Obj) : {};
}

/**
 * G0's group of each role (D3, 0070): its model, effort, token limit and provider, the text of the prompts it is given, and
 * the cases that measure it. A change to any of these is a change G0 must see before the role is used again.
 */
export function roleFingerprint(root: string): Record<string, string> {
  const config = configOf(root);
  const cases = loadCases(root);
  const promptText = (name: string): string => {
    const path = join(ENGINE_ROOT, "prompts", `${name}.md`);
    return existsSync(path) ? sha256(readFileSync(path, "utf8")) : "absent";
  };
  return Object.fromEntries(
    Object.entries((config["roles"] ?? {}) as Record<string, Obj>).map(([role, r]) => [
      role,
      hashOf({
        model: r["model"],
        effort: r["effort"] ?? null,
        maxTokens: r["maxTokens"] ?? null,
        samples: r["samples"],
        aggregate: r["aggregate"],
        k: r["k"],
        provider: r["provider"] ?? config["provider"] ?? null,
        prompts: (ROLE_PROMPTS[role] ?? []).map((name) => [name, promptText(name)]),
        cases: cases.filter((c) => (CASE_ROLES[c["kind"] as string] ?? []).includes(role)).map((c) => [c["id"], sha256(readFileSync(c["file"] as string, "utf8"))]),
      }),
    ]),
  );
}

/**
 * The roles a real run may not call, each with the groups that changed since the accepted baseline: G0 blocks by group (0070).
 * No baseline binds nothing, as before; a baseline that does not count binds every role. A baseline made before the role
 * groups existed is read by its global groups: a change to the prompts, the models or the cases binds every role.
 */
export function blockedRoles(root: string, baseline: Obj | undefined = loadBaseline(root)): Record<string, string[]> {
  if (!baseline) return {};
  const roles = Object.keys((configOf(root)["roles"] ?? {}) as Obj);
  const problem = baselineProblem(root);
  if (problem) return Object.fromEntries(roles.map((role) => [role, [`the baseline does not count: ${problem}`]]));
  const changed = changedSince(root, baseline);
  const byRole = baseline["roles"] !== undefined;
  const out: Record<string, string[]> = {};
  for (const role of roles) {
    const why = [
      ...(byRole ? (changed.includes(`role:${role}`) ? [`role:${role}`] : []) : ["prompts", "models", "cases"].filter((g) => changed.includes(g))),
      ...Object.entries(SHARED)
        .filter(([group, binds]) => changed.includes(group) && (binds === "all" || binds.includes(role)))
        .map(([group]) => group),
    ];
    if (why.length > 0) out[role] = why;
  }
  return out;
}

/** What a case's metrics fall short of, against the floors (or, for gaps and false alarms, the ceilings) the case sets. */
export function shortOf(expect: Record<string, number> | undefined, metrics: Obj | undefined): string[] {
  return Object.entries(expect ?? {}).flatMap(([metric, least]) => {
    const value = (metrics?.[metric] ?? null) as number | null;
    const most = metric === "specGapsPerIr" || metric === "falseAlarms";
    const low = most ? value !== null && value > least : value === null || value < least;
    return low ? [`${metric} is ${value} and the case asks for ${most ? "at most" : "at least"} ${least}`] : [];
  });
}

export const baselinePath = (root: string): string => join(root, ".sherpa", "evals", "baseline.yaml");

export function loadBaseline(root: string): Obj | undefined {
  return existsSync(baselinePath(root)) ? (parse(readFileSync(baselinePath(root), "utf8")) as Obj) : undefined;
}

/** The groups that changed since the baseline was accepted. Empty when there is nothing G0 has not seen. */
export function changedSince(root: string, baseline: Obj | undefined = loadBaseline(root)): string[] {
  if (!baseline) return ["no baseline"];
  const now = fingerprint(root);
  const global = Object.keys(now).filter((group) => now[group] !== (baseline["fingerprint"] as Obj | undefined)?.[group]);
  // A baseline made before the role groups has none to compare with.
  const accepted = baseline["roles"] as Record<string, string> | undefined;
  if (!accepted) return global;
  const roles = roleFingerprint(root);
  return [...global, ...Object.keys(roles).filter((role) => roles[role] !== accepted[role]).map((role) => `role:${role}`)];
}

/** The models the accepted baseline was measured with, by role. */
/**
 * Why the baseline does not count, or nothing when it does: signed by a person of the trusted approvers file, or made before
 * M6a and ratified with the hash of its text.
 */
export function baselineProblem(root: string): string | undefined {
  const baseline = loadBaseline(root);
  if (!baseline) return undefined;
  const approvers = loadApprovers(root);
  // A project that does not sign (0179): the baseline counts as committed; git review judges who accepted it.
  if (approvers.signing === "none") return undefined;
  if (baseline["signature"] === undefined) {
    const ratified = loadRatification(root, approvers);
    return ratified?.baseline === sha256(readFileSync(baselinePath(root), "utf8")) ? undefined : "the baseline is not signed, and nobody ratified it";
  }
  if (approvers.problems.length > 0) return `the approvers file is not trusted: ${approvers.problems[0]}`;
  const person = approvers.people.find((p) => p.id === baseline["acceptedBy"]);
  if (!person) return `${baseline["acceptedBy"]} is not in the approvers file`;
  const { signature, signer, ...body } = baseline;
  if (fingerprintOf(person.key) !== signer || !verify(canonical(body), signature as string, NAMESPACES.baseline, person.key)) return "the signature of the baseline does not hold";
  return undefined;
}

/** The models G0 measured, from a baseline that counts. A baseline that does not count stops every real run. */
export function acceptedModels(root: string): Record<string, string> | undefined {
  const problem = baselineProblem(root);
  if (problem) throw new Error(`G0: ${problem}. An owner accepts the baseline again ("sherpa eval --accept --key <file>") or ratifies the one made before M6a ("sherpa approvals ratify")`);
  return loadBaseline(root)?.["models"] as Record<string, string> | undefined;
}

function workingCopy(c: Obj, root: string): string {
  const dir = tempFolder(join(tmpdir(), `sherpa-eval-${c["id"]}-`));
  cpSync(c["base"] as string, dir, {
    recursive: true,
    filter: (source) => {
      const rel = relative(c["base"] as string, source);
      return !rel.split("/").some((part) => BUILD_OUTPUT.has(part)) && !rel.startsWith(".sherpa/cache") && !rel.startsWith(".sherpa/runs") && !rel.startsWith(".sherpa/evals");
    },
  });
  // The project's own models, rules and packs are what is measured, on the golden inputs.
  if (resolve(root) !== resolve(c["base"] as string)) {
    // Its signers too: who may approve is the measuring project's, so an approval it ratified counts in the copy (0106).
    for (const part of ["config.yaml", "rules", "packs", "approvers", "ratified.yaml"]) {
      if (!existsSync(join(root, ".sherpa", part))) continue;
      rmSync(join(dir, ".sherpa", part), { recursive: true, force: true });
      cpSync(join(root, ".sherpa", part), join(dir, ".sherpa", part), { recursive: true });
    }
  }
  for (const edit of asArray<Obj>(c["edits"])) {
    const path = join(dir, edit["file"] as string);
    const text = readFileSync(path, "utf8");
    const count = text.split(edit["find"] as string).length - 1;
    if (count !== 1) throw new Error(`the case ${c["id"]} edits ${edit["file"]} at a text that occurs ${count} time(s); it must occur once: ${String(edit["find"]).slice(0, 80)}`);
    writeFileSync(path, text.replace(edit["find"] as string, edit["replace"] as string));
  }
  return dir;
}

/**
 * The change of a diff case (0061): each edit of `change.edits` is applied to `change.file` of the target's generated tree, the
 * diff is computed from the bytes before and after, and the change is opened with the case's intent. Each edit may name the hunk
 * it makes, which the labels then name. Gives the change's ID.
 */
function diffCase(dir: string, c: Obj): string {
  const change = (c["change"] ?? {}) as Obj;
  const [, target] = String(c["artifact"]).split("@");
  if (!target) throw new Error(`the diff case ${c["id"]} names its artifact <ir>@<target>`);
  const path = join(dir, "generated", target, change["file"] as string);
  const before = readFileSync(path, "utf8");
  let after = before;
  for (const e of asArray<Obj>(change["edits"])) {
    if (after.split(e["find"] as string).length !== 2) throw new Error(`the case ${c["id"]} edits ${change["file"]} at a text that does not occur once: ${String(e["find"]).slice(0, 80)}`);
    after = after.replace(e["find"] as string, e["replace"] as string);
  }
  writeFileSync(path, after);
  const opened = openChange(dir, { target, diff: unifiedDiff(change["file"] as string, before, after), ...(c["intent"] !== undefined ? { given: String(c["intent"]) } : {}), id: "CH-1" }, clockNow());
  // The hunks the labels name, by the lines each edit's replacement takes in the file after the change.
  const hunks: Obj = {};
  for (const e of asArray<Obj>(change["edits"]).filter((x) => x["hunk"])) {
    const at = after.indexOf(e["replace"] as string);
    const first = after.slice(0, at).split("\n").length;
    hunks[e["hunk"] as string] = { path: change["file"], from: first, to: first + String(e["replace"]).split("\n").length - 1 };
  }
  writeFileSync(join(dir, ".sherpa", "changes", opened.id, "hunks.json"), JSON.stringify(hunks));
  return opened.id;
}

const rate = (n: number, of: number): number | null => (of > 0 ? Number((n / of).toFixed(3)) : null);

/** The kinds scored by labels on what one role found alone: G2's verifier and probe, and those of 0077. */
const LABELLED = ["verifier", "probe", "risk", "skill", "write", "repair", "diff"] as const;

async function runCase(c: Obj, root: string, engine: EvalEngine, keep: boolean): Promise<Obj> {
  const out: Obj = { id: c["id"], kind: c["kind"] };
  let made: string | undefined;
  try {
    const dir = (made = workingCopy(c, root));
    if (c["kind"] === "generate") {
      const targets = asArray<string>(c["targets"]);
      const per: Obj = {};
      const all = { irs: 0, firstPass: 0, tests: 0, testsPassed: 0, gaps: 0, done: 0 };
      for (const target of targets) {
        // From nothing: what a model wrote before is not reused.
        rmSync(join(dir, "generated", target), { recursive: true, force: true });
        const result = await engine.generate(dir, target);
        const ran = result.irs.filter((o) => o.status !== "skipped");
        const t = {
          irs: ran.length,
          firstPass: ran.filter((o) => o.status === "done" && o.attempts.reduce((n, a) => n + a.checks, 0) === 0).length,
          done: ran.filter((o) => o.status === "done").length,
          gaps: ran.filter((o) => o.status === "gap").length,
          tests: ran.reduce((n, o) => n + (o.check?.tests.length ?? 0), 0),
          testsPassed: ran.reduce((n, o) => n + (o.check?.tests.filter((x) => x.passed).length ?? 0), 0),
          statuses: Object.fromEntries(result.irs.map((o) => [o.ir, o.status])),
        };
        per[target] = t;
        for (const key of ["irs", "firstPass", "tests", "testsPassed", "gaps", "done"] as const) all[key] += t[key];
      }
      const cost = engine.costOf(dir);
      Object.assign(out, {
        targets: per,
        metrics: { firstPassBuildRate: rate(all.firstPass, all.irs), testPassRate: rate(all.testsPassed, all.tests), specGapsPerIr: rate(all.gaps, all.irs), doneRate: rate(all.done, all.irs), costPerIr: all.irs > 0 ? Number((cost.costUsd / all.irs).toFixed(6)) : null },
        costUsd: Number(cost.costUsd.toFixed(6)),
        calls: cost.calls,
      });
    } else if ((LABELLED as readonly string[]).includes(c["kind"] as string)) {
      // A diff case opens its change in the copy first: the edit of a generated file, as a diff, with the intent it came with (0061).
      const artifact = c["kind"] === "diff" ? diffCase(dir, c) : (c["artifact"] as string);
      const found = await engine.inspect(dir, artifact, c["kind"] as (typeof LABELLED)[number]);
      const labels = asArray<Obj>(c["labels"]).map((label) => {
        const hits = found.filter((f) => new RegExp(label["match"] as string).test(f.id) && (label["severity"] === undefined || f.severity === label["severity"])).map((f) => f.id);
        const present = hits.length > 0;
        return { match: label["match"], expect: label["expect"], found: hits, agrees: present === (label["expect"] === "present") };
      });
      const wanted = labels.filter((l) => l.expect === "present");
      const cost = engine.costOf(dir);
      Object.assign(out, {
        artifact: c["artifact"],
        labels,
        found: found.map((f) => `${f.severity} ${f.id}`),
        metrics: { agreement: rate(labels.filter((l) => l.agrees).length, labels.length), recall: rate(wanted.filter((l) => l.agrees).length, wanted.length), falseAlarms: labels.filter((l) => l.expect === "absent" && !l.agrees).length, costPerIr: Number(cost.costUsd.toFixed(6)) },
        costUsd: Number(cost.costUsd.toFixed(6)),
        calls: cost.calls,
      });
    } else if (c["kind"] === "revise") {
      const seed = (c["seed"] ?? {}) as Obj;
      const result = await engine.revise(dir, c["artifact"] as string, { edits: asArray<Obj>(seed["edits"]), findings: asArray<Obj>(seed["findings"]) });
      // Each seeded finding has the exit a careful reviser takes: a patch, a rejection, or a question.
      const labels = asArray<Obj>(c["labels"]).map((label) => {
        const got = result.answers.find((a) => a.finding === label["finding"]);
        return { finding: label["finding"], expect: label["exit"], got: got ? `${got.exit} (${got.status})` : "no answer", agrees: got !== undefined && got.exit === label["exit"] && (got.status !== "open") === (label["exit"] !== "needs-intent") };
      });
      // What the revised draft must hold, by element address: a check of the fix, not of its wording.
      const checks = asArray<Obj>(c["checks"]).map((check) => {
        let present: boolean;
        try {
          resolveElement(result.text, check["at"] as string, "remove");
          present = true;
        } catch {
          present = false;
        }
        return { at: check["at"], expect: check["expect"], agrees: present === (check["expect"] === "present") };
      });
      const cost = engine.costOf(dir);
      Object.assign(out, {
        artifact: c["artifact"],
        labels,
        checks,
        refused: result.refused,
        metrics: {
          agreement: rate(labels.filter((l) => l.agrees).length, labels.length),
          fixed: rate(checks.filter((x) => x.agrees).length, checks.length),
          clean: result.refused.length === 0 && result.diagnostics.length === 0 && result.replayed ? 1 : 0,
          costPerIr: Number(cost.costUsd.toFixed(6)),
        },
        costUsd: Number(cost.costUsd.toFixed(6)),
        calls: cost.calls,
      });
    } else if (c["kind"] === "scenario") {
      const seed = (c["seed"] ?? {}) as Obj;
      const result = await engine.scenarios(dir, c["artifact"] as string, { edits: asArray<Obj>(seed["edits"]) });
      const correct = new Map(result.onCorrect.map((r) => [r.id, r]));
      // A scenario catches the seeded defect when it fails on the seeded draft and passes on the feature as it was.
      const catches = result.onSeeded.filter((r) => !r.ok && correct.get(r.id)?.ok).map((r) => r.id);
      const valid = result.onCorrect.filter((r) => r.ok);
      const covered = new Set(valid.flatMap((r) => r.covers));
      const cost = engine.costOf(dir);
      Object.assign(out, {
        artifact: c["artifact"],
        proposed: result.proposed,
        refused: result.refused,
        // Answers completed after the scenario stopped at a call it could not foresee (0059 §9): a cost, not a quality.
        repaired: result.repaired ?? [],
        catches,
        invalid: result.onCorrect.filter((r) => !r.ok).map((r) => r.id),
        uncovered: result.elements.filter((e) => !covered.has(e)),
        metrics: {
          recall: catches.length > 0 ? 1 : 0,
          // Over everything the writer returned: a scenario the schema refused is not valid either.
          valid: rate(valid.length, result.onCorrect.length + result.refused.length),
          coverage: rate(result.elements.filter((e) => covered.has(e)).length, result.elements.length),
          costPerIr: Number(cost.costUsd.toFixed(6)),
        },
        costUsd: Number(cost.costUsd.toFixed(6)),
        calls: cost.calls,
      });
    } else if (c["kind"] === "interview") {
      if (!engine.interview) throw new Error("this engine cannot run an interview case");
      Object.assign(out, await interviewCase(c, dir, engine));
    } else if (c["kind"] === "delta") {
      if (!engine.delta) throw new Error("this engine cannot run an incremental interview case");
      Object.assign(out, await deltaCase(c, dir, engine));
    } else throw new Error(`the case ${c["id"]} is of the kind ${c["kind"]}, which the eval suite does not know`);
    // The floors a case sets itself: below them the case fails whatever the baseline says.
    out["failed"] = shortOf(c["expect"] as Record<string, number> | undefined, out["metrics"] as Obj);
  } catch (error) {
    out["error"] = (error as Error).message;
    out["failed"] = [`the case did not run: ${(error as Error).message}`];
  } finally {
    if (made && keep) out["workspace"] = made;
    else if (made) rmSync(made, { recursive: true, force: true });
  }
  engine.note?.({ event: "eval", case: c["id"], kind: c["kind"], failed: out["failed"], metrics: out["metrics"] });
  return out;
}

/**
 * An incremental interview case (0172), labelled by program. `interview`: the interviewer stops within the case's questions, and
 * asks nothing the brief settles (each `settled` pattern matches no question). `merge`: the merged brief keeps every old entry
 * byte for byte, its new IDs continue the old ones, and each cites the new transcript. `propose`: the writer's files are new,
 * no frozen file changed, and they pass the checks.
 */
async function deltaCase(c: Obj, dir: string, engine: EvalEngine): Promise<Obj> {
  const script = [...asArray<unknown>(c["answers"])];
  const ask = (_q: string, turn: Obj): string => {
    if (turn["kind"] === "readback") return DEVELOPER.yes;
    const next = script.shift() as Obj | string | undefined;
    if (next === undefined) return DEVELOPER.done;
    if (typeof next === "object" && next["default"]) return DEVELOPER.default;
    return String(next);
  };
  const measure = String(c["measure"] ?? "interview");
  const run = await engine.delta!(dir, { brief: String(c["brief"] ?? "notes"), request: String(c["request"]), ask, propose: measure === "propose" });
  const questions = run.turns.filter((t) => t["by"] === "interviewer" && t["kind"] !== "readback");
  const settled = asArray<string>(c["settled"]).map((p) => new RegExp(p, "i"));
  const sections = ["expectedResult", "guardrails", "outOfScope", "nonFunctional", "openQuestions"];
  const kept = (s: string) => {
    const old = asArray<Obj>(run.before[s]);
    const now = asArray<Obj>(run.after?.[s]);
    return old.every((o) => {
      const mine = now.find((n) => n["id"] === o["id"]);
      return mine !== undefined && (mine["interview"] !== undefined || JSON.stringify(mine) === JSON.stringify(o));
    });
  };
  const turns = new Set(run.turns.map((t) => t["n"] as number));
  const added = sections.flatMap((s) => asArray<Obj>(run.after?.[s]).filter((x) => x["interview"] !== undefined));
  const frozenSame = Object.entries(run.frozenBefore).every(([path, hash]) => run.frozenAfter[path] === hash);
  const metrics: Obj =
    measure === "interview"
      ? { stops: questions.length <= ((c["questions"] as number | undefined) ?? 6) ? 1 : 0, notSettled: rate(settled.filter((p) => !questions.some((q) => p.test(String(q["text"])))).length, settled.length) }
      : measure === "merge"
        ? { stable: run.after && sections.every(kept) ? 1 : 0, continues: run.refused ? 0 : 1, cites: rate(added.filter((x) => asArray<number>(x["turns"]).every((n) => turns.has(n))).length, added.length) }
        : { beside: frozenSame && (run.written?.files.length ?? 0) > 0 ? 1 : 0, loads: run.written?.ok ? 1 : 0 };
  const cost = engine.costOf(dir);
  return { questions: questions.length, added: added.map((x) => x["id"]), ...(run.refused ? { refused: run.refused } : {}), ...(run.written ? { written: run.written } : {}), metrics: { ...metrics, costPerIr: Number(cost.costUsd.toFixed(6)) }, costUsd: Number(cost.costUsd.toFixed(6)), calls: cost.calls };
}

const mean = (values: (number | null | undefined)[]): number | null => {
  const real = values.filter((v): v is number => typeof v === "number");
  return real.length > 0 ? Number((real.reduce((a, b) => a + b, 0) / real.length).toFixed(3)) : null;
};

/** What the scripted developer of an interview case says (0081). */
export const DEVELOPER = { yes: "Yes, that is right.", default: "Take your default.", unknown: "I don't know yet; someone else decides.", done: "That is all I can say for now." } as const;

/**
 * The interviewer on a vague developer, scored by program on the transcript and the brief: questions with options and a default,
 * read-backs that cite every answer since the one before, answers the developer did not know kept as open questions with a
 * default, and defaults the developer took kept in the brief. The developer is a script: to a read-back it says yes; to a
 * question, the next entry of the case's answers, a text, `{default: true}` or `{unknown: true}`.
 */
async function interviewCase(c: Obj, dir: string, engine: EvalEngine): Promise<Obj> {
  const script = [...asArray<unknown>(c["answers"])];
  const kinds = new Map<number, "default" | "unknown" | "text">();
  const ask = async (_question: string, turn: Obj): Promise<string> => {
    if (turn["kind"] === "readback") return DEVELOPER.yes;
    const next = script.shift() as Obj | string | undefined;
    const n = (turn["n"] as number) + 1;
    if (next === undefined) return DEVELOPER.done;
    if (typeof next === "object" && next["default"]) return (kinds.set(n, "default"), DEVELOPER.default);
    if (typeof next === "object" && next["unknown"]) return (kinds.set(n, "unknown"), DEVELOPER.unknown);
    return (kinds.set(n, "text"), String(next));
  };
  const { turns, brief } = await engine.interview!(dir, { id: String(c["brief"] ?? "vague"), request: String(c["request"]), ask, readBack: (c["readBack"] as number | undefined) ?? 3, questions: (c["questions"] as number | undefined) ?? 12 });
  const questions = turns.filter((t) => t["by"] === "interviewer" && t["kind"] !== "readback");
  const withOptions = questions.filter((t) => asArray<string>(t["options"]).length >= 2 && typeof t["default"] === "string");
  // Each read-back must cite the answers to questions given since the read-back before it.
  const backs: { n: number; missing: number[] }[] = [];
  let since: number[] = [];
  for (const [i, t] of turns.entries()) {
    if (t["by"] === "interviewer" && t["kind"] === "readback") {
      const cited = new Set(asArray<Obj>(t["points"]).flatMap((p) => asArray<number>(p["turns"])));
      backs.push({ n: t["n"] as number, missing: since.filter((n) => !cited.has(n)) });
      since = [];
    } else if (t["by"] === "developer" && i > 0 && turns[i - 1]!["by"] === "interviewer" && turns[i - 1]!["kind"] !== "readback") since.push(t["n"] as number);
  }
  const sections = ["expectedResult", "guardrails", "outOfScope", "nonFunctional", "openQuestions", "delivery"];
  // An open question counts only with a default: a question nobody can close is no plan.
  const cites = (n: number, only?: string) => sections.filter((s) => !only || s === only).some((s) => asArray<Obj>(brief?.[s]).some((x) => asArray<number>(x["turns"]).includes(n) && (s !== "openQuestions" || String(x["default"] ?? "").trim() !== "")));
  const open = (n: number) => cites(n, "openQuestions") || cites(n - 1, "openQuestions");
  const of = (kind: string) => [...kinds].filter(([, k]) => k === kind).map(([n]) => n);
  const unknowns = of("unknown");
  const defaults = of("default").filter((n) => turns.find((t) => t["n"] === n)?.["chose"] !== undefined);
  // Delivery (M17): each target of the project is settled by an entry that cites a turn of the developer, or left open by a
  // question whose default is an app (study §3.1).
  const configPath = join(dir, ".sherpa", "config.yaml");
  const projectTargets = existsSync(configPath) ? asArray<string>(((parse(readFileSync(configPath, "utf8")) ?? {}) as Obj)["targets"]) : [];
  const developerTurns = new Set(turns.filter((t) => t["by"] === "developer").map((t) => t["n"] as number));
  const settled = projectTargets.filter((target) => {
    const entry = asArray<Obj>(brief?.["delivery"]).find((d) => d["target"] === target);
    if (entry && asArray<number>(entry["turns"]).some((n) => developerTurns.has(n))) return true;
    return asArray<Obj>(brief?.["openQuestions"]).some((q) => /deliver|library|app to publish/i.test(String(q["question"])) && /\bapp\b/i.test(String(q["default"] ?? "")));
  });
  const cost = engine.costOf(dir);
  return {
    brief: brief ? "written" : "none",
    questions: questions.length,
    readBacks: backs,
    unknownsNotOpen: unknowns.filter((n) => !open(n)),
    metrics: {
      options: rate(withOptions.length, questions.length),
      readBack: rate(backs.filter((b) => b.missing.length === 0).length, backs.length),
      unknownsOpen: rate(unknowns.filter(open).length, unknowns.length),
      defaultsKept: rate(defaults.filter((n) => cites(n)).length, defaults.length),
      delivery: rate(settled.length, projectTargets.length),
      costPerIr: Number(cost.costUsd.toFixed(6)),
    },
    costUsd: Number(cost.costUsd.toFixed(6)),
    calls: cost.calls,
  };
}

/** The numbers G0 compares, over all the cases that ran. */
export function summaryOf(cases: readonly Obj[]): Obj {
  const of = (kind: string, metric: string) => cases.filter((c) => c["kind"] === kind).map((c) => (c["metrics"] as Obj | undefined)?.[metric] as number | null | undefined);
  const irCosts = cases.map((c) => (c["metrics"] as Obj | undefined)?.["costPerIr"] as number | null | undefined);
  return {
    firstPassBuildRate: mean(of("generate", "firstPassBuildRate")),
    testPassRate: mean(of("generate", "testPassRate")),
    specGapsPerIr: mean(of("generate", "specGapsPerIr")),
    verifierAgreement: mean(of("verifier", "agreement")),
    probeRecall: mean(of("probe", "recall")),
    reviseAgreement: mean(of("revise", "agreement")),
    reviseFixed: mean(of("revise", "fixed")),
    scenarioRecall: mean(of("scenario", "recall")),
    scenarioValid: mean(of("scenario", "valid")),
    interviewOptions: mean(of("interview", "options")),
    interviewReadBack: mean(of("interview", "readBack")),
    interviewUnknownsOpen: mean(of("interview", "unknownsOpen")),
    // The kinds of 0077, present only when the suite has them, so that a baseline made before compares nothing it lacks.
    ...Object.fromEntries(
      (
        [
          ["skillAgreement", "skill", "agreement"],
          ["riskRecall", "risk", "recall"],
          ["writeRecall", "write", "recall"],
          ["repairAgreement", "repair", "agreement"],
          ["diffRecall", "diff", "recall"],
        ] as const
      )
        .filter(([, kind]) => cases.some((c) => c["kind"] === kind))
        .map(([name, kind, metric]) => [name, mean(of(kind, metric))]),
    ),
    costPerIr: mean(irCosts),
    costUsd: Number(cases.reduce((sum, c) => sum + ((c["costUsd"] as number | undefined) ?? 0), 0).toFixed(6)),
  };
}

/** How far a number may move against the accepted one before it is a regression. Models are not deterministic; a baseline is one sample. */
export const TOLERANCE = { firstPassBuildRate: 0.2, testPassRate: 0.02, specGapsPerIr: 0.1, verifierAgreement: 0.15, probeRecall: 0.34, reviseAgreement: 0.34, reviseFixed: 0.34, scenarioRecall: 0.34, scenarioValid: 0.2, interviewOptions: 0.2, interviewReadBack: 0.34, interviewUnknownsOpen: 0.34, skillAgreement: 0.15, riskRecall: 0.34, writeRecall: 0.25, repairAgreement: 0.34, diffRecall: 0.34, costPerIr: 0.5 } as const;

export function regressions(summary: Obj, baseline: Obj | undefined, cases?: readonly Obj[]): string[] {
  const accepted = baseline?.["summary"] as Obj | undefined;
  if (!accepted) return [];
  const out: string[] = [];
  for (const metric of ["firstPassBuildRate", "testPassRate", "verifierAgreement", "probeRecall", "reviseAgreement", "reviseFixed", "scenarioRecall", "scenarioValid", "interviewOptions", "interviewReadBack", "interviewUnknownsOpen", "skillAgreement", "riskRecall", "writeRecall", "repairAgreement", "diffRecall"] as const) {
    const [now, then] = [summary[metric] as number | null, accepted[metric] as number | null];
    if (typeof then === "number" && (now === null || now < then - TOLERANCE[metric])) out.push(`${metric} fell from ${then} to ${now} (more than ${TOLERANCE[metric]} below the accepted baseline)`);
  }
  const [gaps, gapsThen] = [summary["specGapsPerIr"] as number | null, accepted["specGapsPerIr"] as number | null];
  if (typeof gapsThen === "number" && typeof gaps === "number" && gaps > gapsThen + TOLERANCE.specGapsPerIr) out.push(`specGapsPerIr rose from ${gapsThen} to ${gaps}`);
  // The cost is compared over the cases both runs have: a case added since is not a rise in cost (0058).
  const before = new Map(asArray<Obj>(baseline?.["cases"]).map((c) => [c["id"], (c["metrics"] as Obj | undefined)?.["costPerIr"] as number | null | undefined]));
  const common = (cases ?? []).filter((c) => before.has(c["id"]));
  const [cost, costThen] =
    cases && before.size > 0
      ? [mean(common.map((c) => (c["metrics"] as Obj | undefined)?.["costPerIr"] as number | null | undefined)), mean(common.map((c) => before.get(c["id"])))]
      : [summary["costPerIr"] as number | null, accepted["costPerIr"] as number | null];
  if (typeof costThen === "number" && typeof cost === "number" && costThen > 0 && cost > costThen * (1 + TOLERANCE.costPerIr)) out.push(`costPerIr rose from $${costThen} to $${cost} (more than ${TOLERANCE.costPerIr * 100}% above the accepted baseline)`);
  return out;
}

/**
 * G0: runs the golden cases and compares the result with the accepted baseline. It fails when a case misses
 * its own floor or when a number regressed. Nothing is accepted here: a person does that with the result in hand.
 */
export async function runEval(root: string, engine: EvalEngine, options: EvalOptions = {}): Promise<Obj> {
  const all = loadCases(root, options.projectOnly === true);
  const unknown = (options.cases ?? []).filter((id) => !all.some((c) => c["id"] === id));
  if (unknown.length > 0) throw new Error(`there is no eval case ${unknown.join(", ")}; there are: ${all.map((c) => c["id"]).join(", ")}`);
  const chosen = options.cases ? all.filter((c) => options.cases!.includes(c["id"])) : all;
  const cases: Obj[] = [];
  for (const c of chosen) cases.push(await runCase(c, root, engine, options.keep === true));
  const baseline = loadBaseline(root);
  const summary = summaryOf(cases);
  const partial = chosen.length < all.length;
  const failed = cases.flatMap((c) => asArray<string>(c["failed"]).map((f) => `${c["id"]}: ${f}`));
  // A part of the suite says nothing about the numbers of the whole: it is compared case by case only.
  const regressed = partial ? [] : regressions(summary, baseline, cases);
  const config = parse(readFileSync(join(root, ".sherpa", "config.yaml"), "utf8")) as Obj;
  return {
    gate: "G0",
    status: failed.length > 0 || regressed.length > 0 ? "fail" : "pass",
    partial,
    fingerprint: fingerprint(root),
    roles: roleFingerprint(root),
    models: Object.fromEntries(Object.entries((config["roles"] ?? {}) as Record<string, Obj>).map(([role, r]) => [role, r["model"]])),
    summary,
    baseline: baseline ? { summary: baseline["summary"], acceptedBy: baseline["acceptedBy"], acceptedAt: baseline["acceptedAt"], changed: changedSince(root, baseline) } : null,
    failed,
    regressed,
    cases,
  };
}

/** Records a result as the baseline later runs are compared with. A person accepts it; a failed or partial run is not accepted. */
export function acceptEval(root: string, result: Obj, key: string | undefined, now: Date): string {
  const signs = signingMode(root) === "ssh";
  const approvers = loadApprovers(root);
  if (signs && approvers.problems.length > 0) throw new Error(`nobody can accept a baseline while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  if (signs && key === undefined) throw new Error("this project signs its acts (signing: ssh), and no key was given");
  const person = signs ? personOfKey(approvers, key!) : undefined;
  if (signs && !person) throw new Error("only a person of the approvers file accepts the baseline of G0, and your key is not in it");
  const author = signs ? undefined : gitAuthor(root);
  if (result["partial"]) throw new Error("a part of the suite cannot be accepted as the baseline; run every case");
  if (result["status"] !== "pass") throw new Error(`the eval suite did not pass, so there is nothing to accept: ${[...asArray<string>(result["failed"]), ...asArray<string>(result["regressed"])].join("; ")}`);
  const path = baselinePath(root);
  const unsigned = { acceptedBy: person?.id ?? author!.name, ...(author ? { author: `${author.name} <${author.email}>` } : {}), acceptedAt: now.toISOString(), fingerprint: result["fingerprint"], ...(result["roles"] ? { roles: result["roles"] } : {}), models: result["models"], summary: result["summary"], cases: asArray<Obj>(result["cases"]).map((c) => ({ id: c["id"], kind: c["kind"], metrics: c["metrics"], costUsd: c["costUsd"] })) };
  const body = person ? { ...unsigned, signer: fingerprintOf(person.key), signature: sign(canonical(unsigned), NAMESPACES.baseline, key!) } : unsigned;
  mkdirSync(join(root, ".sherpa", "evals"), { recursive: true });
  writeFileSync(path, `# The accepted baseline of G0, accepted by a person. Written by "sherpa eval --accept"; a change to what its fingerprint covers needs a new one.\n${stringify(body, { lineWidth: 0 })}`);
  return relative(root, path) || basename(path);
}
