/**
 * M9's deciding measure (0108): the chain of G2's judges, read three times, on a suite of seeded defects and on sound IR files.
 *
 *   tsx scripts/judges.ts <base> <suite> [--readings 3] [--parallel 3] [--only tuning|held-out|sound|defects] [--out <file>]
 *
 * <base> is a copy of the sample whose G0 baseline counts (its signers and its accepted baseline): every reading runs in a
 * new copy of it, so no answer comes from the call cache. <suite> is a folder of cases (`cases/<id>.yaml`: file, edits,
 * expected.elements) with `split.yaml` (tuning, held-out). The chain is the one of G2: the verifier and the probe on
 * every file, the high-risk reviewer on a file whose risk is high. A case is found when a blocking finding names one of
 * its expected elements, or the part after the dot. The sound files are the four frozen ones and sixteen variants made
 * by program that the deterministic layer and the scenarios see as the same.
 *
 * Blind (0108): the held-out cases are never printed one by one, only counted. The tuning cases and the sound files are.
 */
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { isMap, isPair, isScalar, parse, parseDocument, stringify, visit } from "yaml";
import { contextOf } from "../src/core/api.js";
import { inspectG2 } from "../src/core/gates/g2.js";
import { checkWorkspace } from "../src/core/ir/checks.js";
import { Workspace } from "../src/core/workspace.js";

type Case = { id: string; file: string; edits: { find: string; replace: string }[]; expected: string[]; set: "tuning" | "held-out" | "sound"; kind?: string };
type Finding = { id: string; severity: string; element: string; message: string; judge: string; question?: { calls: number; raised: number; blocking: number } };

const args = process.argv.slice(2);
const flag = (name: string, fallback: string) => (args.includes(`--${name}`) ? args[args.indexOf(`--${name}`) + 1]! : fallback);
const [base, suite] = args;
if (!base || !suite) throw new Error("usage: tsx scripts/judges.ts <base> <suite> [--readings 3] [--parallel 3] [--only <set>] [--out <file>]");
const READINGS = Number(flag("readings", "3"));
const PARALLEL = Number(flag("parallel", "3"));
const ONLY = flag("only", "all");
const OUT = flag("out", join(tmpdir(), `judges-${Date.now()}.json`));
const FILES = ["notes.domain.yaml", "note-store.port.yaml", "notes.feature.yaml", "app.composition.yaml"].map((f) => `.sherpa/ir/${f}`);

/** The file under review at G2 is a draft of a new major version; the files it requires stay frozen. */
function asDraft(text: string): string {
  const cut = text.indexOf("\nfrozen:\n");
  return (cut >= 0 ? text.slice(0, cut + 1) : text).replace(/^status: frozen$/m, "status: draft").replace(/^version: (\d+)\.\d+\.\d+$/m, (_, major) => `version: ${Number(major) + 1}.0.0`);
}

function copyOf(): string {
  const dir = mkdtempSync(join(tmpdir(), "judges-"));
  cpSync(base!, dir, { recursive: true, filter: (from) => !/\/(\.sherpa\/(cache|runs|reports|findings)|generated|build|\.build|\.gradle|\.swiftpm)$/.test(from) });
  return dir;
}

function applied(dir: string, c: Pick<Case, "file" | "edits">): void {
  const path = join(dir, c.file);
  let text = readFileSync(path, "utf8");
  for (const e of c.edits) {
    if (text.split(e.find).length !== 2) throw new Error(`an edit does not apply once to ${c.file}`);
    text = text.replace(e.find, () => e.replace);
  }
  writeFileSync(path, asDraft(text));
}

function errorsOf(dir: string): string[] {
  return checkWorkspace(Workspace.load(dir)).filter((d) => d.severity === "error").map((d) => `${d.file} ${d.ruleId} ${d.message}`);
}

/** The keys whose values are prose for the people who read the IR: a rename leaves them as they are (report-m9 §3.2 C, §8.4). */
const PROSE = new Set(["title", "description", "rationale", "statement", "reason", "summary", "note", "excerpt", "intent"]);

/** The prose of a file, in order: what a rename must not change. */
function proseOf(text: string): string[] {
  const out: string[] = [];
  visit(parseDocument(text), { Pair: (_, pair) => void (isScalar(pair.key) && PROSE.has(String(pair.key.value)) && isScalar(pair.value) && out.push(String(pair.value.value))) });
  return out;
}

/** One ID renamed in ID positions only: every scalar that is not prose (keys `id`, references, expressions), whole words. */
function renamedIn(text: string, id: string): string {
  const doc = parseDocument(text);
  const word = new RegExp(`\\b${id}\\b`, "g");
  visit(doc, {
    Scalar: (_, node, path) => {
      const parent = path.at(-1);
      if (isPair(parent) && parent.value === node && isScalar(parent.key) && PROSE.has(String(parent.key.value))) return;
      if (isMap(parent)) return;
      if (typeof node.value === "string" && word.test(node.value)) node.value = node.value.replace(word, `${id}Item`);
      word.lastIndex = 0;
    },
  });
  return doc.toString({ lineWidth: 0 });
}

/** Sixteen sound variants, four per file, each checked by program to load and pass exactly as the frozen file does. */
function soundVariants(): Case[] {
  const perFile: Case[][] = [];
  for (const file of FILES) {
    const original = readFileSync(join(base!, file), "utf8");
    const data = parse(original);
    const candidates: { kind: string; text: string }[] = [];
    // Restyled: the same data written again by the YAML library, block style throughout.
    candidates.push({ kind: "restyled", text: stringify(data, { lineWidth: 0 }) });
    // Renamed: one ID local to the file (a scenario, a step, an invariant) renamed everywhere it occurs, whole words only.
    const local = [...new Set([...original.matchAll(/\bid: ([a-z][A-Za-z0-9]{3,})\b/g)].map((m) => m[1]!))].filter((id) => {
      const occurs = (t: string) => (t.match(new RegExp(`\\b${id}\\b`, "g")) ?? []).length;
      return FILES.filter((f) => f !== file).every((f) => occurs(readFileSync(join(base!, f), "utf8")) === 0) && occurs(original) >= 1;
    });
    const renamed = (id: string) => renamedIn(original, id);
    for (const id of local) candidates.push({ kind: `renamed ${id}`, text: renamed(id) });
    // Both: a rename, then the file written again by the library.
    for (const id of local) candidates.push({ kind: `renamed ${id}, restyled`, text: stringify(parse(renamed(id)), { lineWidth: 0 }) });
    let kept = 0;
    const variants: Case[] = [];
    perFile.push(variants);
    for (const c of candidates) {
      if (kept === 8) break;
      const dir = copyOf();
      try {
        writeFileSync(join(dir, file), asDraft(c.text));
        const plain = copyOf();
        writeFileSync(join(plain, file), asDraft(original));
        const same = JSON.stringify(errorsOf(dir)) === JSON.stringify(errorsOf(plain));
        rmSync(plain, { recursive: true, force: true });
        // A variant is the same data: its prose is unchanged, word for word.
        if (!same || JSON.stringify(proseOf(c.text)) !== JSON.stringify(proseOf(original))) continue;
        variants.push({ id: `sound-${file.split("/").at(-1)!.replace(/\.yaml$/, "")}-${++kept}`, file, edits: [{ find: original, replace: c.text }], expected: [], set: "sound", kind: c.kind });
      } finally {
        rmSync(dir, { recursive: true, force: true });
      }
    }
  }
  // Sixteen, taken in turn from each file, so that a file with few equivalent forms (the domain, whose IDs the others use) leaves its share to the others.
  const chosen: Case[] = [];
  for (let round = 0; chosen.length < 16 && perFile.some((v) => v.length > round); round++) for (const v of perFile) if (v[round] && chosen.length < 16) chosen.push(v[round]!);
  return chosen;
}

function loadSuite(): Case[] {
  const split = parse(readFileSync(join(suite!, "split.yaml"), "utf8")) as Record<string, unknown>;
  const setOf = (id: string): Case["set"] => ((split["held-out"] as string[]).includes(id) ? "held-out" : "tuning");
  const held = split["held-out"];
  if (!Array.isArray(held) || held.length === 0) throw new Error("split.yaml names no held-out case: nothing would stay blind, so nothing runs");
  return readdirSync(join(suite!, "cases")).filter((n) => n.endsWith(".yaml")).sort().map((n) => {
    const c = parse(readFileSync(join(suite!, "cases", n), "utf8"));
    return { id: c.id, file: c.file, edits: c.edits, expected: c.expected?.elements ?? [], set: setOf(c.id) };
  });
}

const onTarget = (f: Finding, expected: string[]) => expected.some((e) => [e, e.split(".").at(-1)].includes(f.element) || [e, e.split(".").at(-1)].includes(f.element?.split(".").at(-1)));

async function reading(c: Case, n: number): Promise<{ findings: Finding[]; cost: number; byJudge: Record<string, number> }> {
  const dir = copyOf();
  try {
    if (c.edits.length > 0) applied(dir, c);
    else writeFileSync(join(dir, c.file), asDraft(readFileSync(join(dir, c.file), "utf8")));
    const ws = Workspace.load(dir);
    const file = ws.files.find((f) => f.path === c.file)!;
    const ctx = await contextOf({ root: dir, runId: `judges-${c.id}-${n}` } as never);
    const judges = ["verifier", "probe", ...((file.data["risk"] as { level?: string } | undefined)?.level === "high" ? ["risk"] : [])] as const;
    const findings: Finding[] = [];
    for (const judge of judges) for (const f of await inspectG2(ctx, file.id, judge)) findings.push({ ...f, judge });
    const runs = join(dir, ".sherpa", "runs");
    const entries = existsSync(runs) ? readdirSync(runs).flatMap((r) => readFileSync(join(runs, r), "utf8").trim().split("\n")).filter((l) => l.trim() !== "").map((l) => JSON.parse(l) as { role?: string; costUsd?: number }) : [];
    const cost = entries.map((e) => Number(e.costUsd ?? 0)).reduce((a, b) => a + b, 0);
    // The cost of each judge, by the role of its calls (report-m9 §8.4).
    const role: Record<string, string> = { verifier: "verifier", implementerProxy: "probe", highRiskReviewer: "risk" };
    const byJudge: Record<string, number> = {};
    for (const e of entries) if (e.costUsd) byJudge[role[e.role ?? ""] ?? e.role ?? "other"] = (byJudge[role[e.role ?? ""] ?? e.role ?? "other"] ?? 0) + e.costUsd;
    return { findings, cost, byJudge };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

async function pool<T, R>(items: T[], n: number, work: (t: T) => Promise<R>): Promise<R[]> {
  const out: R[] = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: n }, async () => {
    while (next < items.length) {
      const i = next++;
      out[i] = await work(items[i]!);
    }
  }));
  return out;
}

const cases = [...loadSuite(), ...soundVariants(), ...FILES.map((file, i): Case => ({ id: `sound-frozen-${i + 1}`, file, edits: [], expected: [], set: "sound", kind: "frozen" }))].filter((c) =>
  ONLY === "all" ? true : ONLY === "defects" ? c.set !== "sound" : c.set === ONLY,
);
const jobs = cases.flatMap((c) => Array.from({ length: READINGS }, (_, n) => ({ c, n })));
let done = 0;
const results = await pool(jobs, PARALLEL, async ({ c, n }) => {
  try {
    const r = await reading(c, n);
    process.stderr.write(`\r${++done}/${jobs.length} readings`);
    return { id: c.id, n, ...r };
  } catch (error) {
    process.stderr.write(`\r${++done}/${jobs.length} readings`);
    return { id: c.id, n, findings: [] as Finding[], cost: 0, byJudge: {} as Record<string, number>, error: (error as Error).message.slice(0, 300) };
  }
});
process.stderr.write("\n");

// Per case and reading: blocked at all, found (blocking on target), seen (any finding on target), by judge.
// Blocking is what holds the freeze: since 0161 every guess does, until a person closes it. `own` is run 2's reading, by the
// flag of the calls: a guess counts only when one of the probe's calls marked it blocking.
const holds = (f: Finding) => f.severity === "blocking";
const ownFlag = (f: Finding) => f.severity === "blocking" && (!f.question || f.question.blocking > 0);
const by = new Map<string, typeof results>();
for (const r of results) by.set(r.id, [...(by.get(r.id) ?? []), r]);
const rows = cases.map((c) => {
  const rs = by.get(c.id) ?? [];
  const verdicts = rs.map((r) => ({
    blocked: r.findings.some(holds),
    found: r.findings.some((f) => holds(f) && onTarget(f, c.expected)),
    blockedOwn: r.findings.some(ownFlag),
    foundOwn: r.findings.some((f) => ownFlag(f) && onTarget(f, c.expected)),
    seen: r.findings.some((f) => onTarget(f, c.expected)),
    judges: [...new Set(r.findings.filter((f) => holds(f) && onTarget(f, c.expected)).map((f) => f.judge))],
    error: (r as { error?: string }).error,
  }));
  return { c, rs, verdicts };
});
const majority = (xs: boolean[]) => xs.filter(Boolean).length * 2 > xs.length;
const defects = rows.filter((r) => r.c.set !== "sound");
const sound = rows.filter((r) => r.c.set === "sound");
const rate = (rs: typeof rows, pick: (v: (typeof rows)[number]["verdicts"][number]) => boolean) => `${rs.filter((r) => majority(r.verdicts.map(pick))).length}/${rs.length}`;
const judgeNames = ["verifier", "probe", "risk"];
const summary = {
  readings: READINGS,
  costUsd: Number(results.reduce((a, r) => a + r.cost, 0).toFixed(4)),
  costByJudge: Object.fromEntries([...new Set(results.flatMap((r) => Object.keys(r.byJudge)))].map((j) => [j, Number(results.reduce((a, r) => a + (r.byJudge[j] ?? 0), 0).toFixed(4))])),
  errors: results.filter((r) => (r as { error?: string }).error).length,
  found: { all: rate(defects, (v) => v.found), tuning: rate(defects.filter((r) => r.c.set === "tuning"), (v) => v.found), heldOut: rate(defects.filter((r) => r.c.set === "held-out"), (v) => v.found) },
  foundOwnFlag: { all: rate(defects, (v) => v.foundOwn), tuning: rate(defects.filter((r) => r.c.set === "tuning"), (v) => v.foundOwn), heldOut: rate(defects.filter((r) => r.c.set === "held-out"), (v) => v.foundOwn) },
  seen: { all: rate(defects, (v) => v.seen), tuning: rate(defects.filter((r) => r.c.set === "tuning"), (v) => v.seen), heldOut: rate(defects.filter((r) => r.c.set === "held-out"), (v) => v.seen) },
  byJudge: Object.fromEntries(judgeNames.map((j) => [j, { own: rate(defects, (v) => v.judges.includes(j)), marginal: `${defects.filter((r) => majority(r.verdicts.map((v) => v.judges.includes(j) && v.judges.length === 1))).length}/${defects.length}` }])),
  stable: `${rows.filter((r) => new Set(r.verdicts.map((v) => `${v.blocked}:${v.found}`)).size === 1).length}/${rows.length}`,
  stableOwnFlag: `${rows.filter((r) => new Set(r.verdicts.map((v) => `${v.blockedOwn}:${v.foundOwn}`)).size === 1).length}/${rows.length}`,
  falseBlocks: { all: rate(sound, (v) => v.blocked), frozen: rate(sound.filter((r) => r.c.kind === "frozen"), (v) => v.blocked), variants: rate(sound.filter((r) => r.c.kind !== "frozen"), (v) => v.blocked) },
  falseBlocksOwnFlag: { all: rate(sound, (v) => v.blockedOwn), frozen: rate(sound.filter((r) => r.c.kind === "frozen"), (v) => v.blockedOwn), variants: rate(sound.filter((r) => r.c.kind !== "frozen"), (v) => v.blockedOwn) },
  // By file, so that one file's five variants do not weigh as five causes (report-m9 §3.1, §8.4).
  falseBlocksByFile: Object.fromEntries(FILES.map((file) => [file.split("/").at(-1)!, { held: rate(sound.filter((r) => r.c.file === file), (v) => v.blocked), ownFlag: rate(sound.filter((r) => r.c.file === file), (v) => v.blockedOwn) }])),
};
// What may be read one by one: tuning cases and sound files. Held-out cases stay counted only.
const open = rows.filter((r) => r.c.set !== "held-out").map((r) => ({
  id: r.c.id,
  set: r.c.set,
  kind: r.c.kind,
  verdicts: r.verdicts,
  blocking: r.rs.flatMap((x) => x.findings.filter((f) => f.severity === "blocking").map((f) => `${x.n} ${f.judge} ${f.id}${f.question ? ` [raised ${f.question.raised}/${f.question.calls}, blocking ${f.question.blocking}]` : ""}: ${f.message.slice(0, 400)}`)),
}));
writeFileSync(OUT, JSON.stringify({ summary, open }, null, 2));
console.log(JSON.stringify(summary, null, 2));
console.log(`details of the tuning cases and the sound files: ${OUT}`);
