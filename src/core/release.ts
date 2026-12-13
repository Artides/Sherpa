import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { stringify } from "yaml";
import { loadApprovers, personOfKey } from "./approvers.js";
import { SourceDocument } from "./ir/document.js";
import { validateAgainst } from "./ir/validate.js";
import { settingsOf, type Environment } from "./settings.js";
import { NAMESPACES, canonical, sign, verify } from "./signing.js";
import { Paths, listFiles, writeText } from "./store.js";
import { compareVersions, sha256, type Obj } from "./util.js";
import type { Workspace } from "./workspace.js";

/**
 * The release record of an app (M16, 0142): who the app belongs to on each target and which release it is, in one chain of
 * versions under `.sherpa/release/<composition>/`, `0001.yaml` and on, built like the approvers file. Each version names the
 * hash of the text of the one before it and is signed, in the namespace sherpa-release, by an owner of the current approvers
 * file (0046): a version counts only while its signer is an owner there. Each version holds the whole state.
 *
 * Not IR: an identifier and a version change with no change of behaviour, so they reopen no G2–G4. The release units carry the
 * head's values into the project's bytes, outside the G3 hash; G5 binds its approval to the head.
 */

export interface ReleaseVersion {
  version: number;
  previous: string | null;
  app: string;
  release?: { version: string; build?: number; surface?: { closure: Record<string, string>; elements: Record<string, string> } };
  targets: Record<string, Obj>;
  signedBy: string;
  signature: string;
}

export interface RecordProblem {
  rule: string;
  file: string;
  message: string;
}

export interface ReleaseRecord {
  app: string;
  versions: ReleaseVersion[];
  /** The last version, when the whole chain holds. */
  head?: ReleaseVersion;
  /** The hash of the head's text: what G5's packet names. */
  headHash?: string;
  problems: RecordProblem[];
}

/** Android's limit on a version code, the lower of the stores'. */
export const MAX_BUILD = 2_100_000_000;

export function releaseDir(root: string, app: string): string {
  return join(new Paths(root).dir, "release", app);
}

function signedPart(v: Omit<ReleaseVersion, "signature">): string {
  return canonical({ version: v.version, previous: v.previous, app: v.app, release: v.release ?? null, targets: v.targets, signedBy: v.signedBy });
}

/** Whether the build and the version only grow from one version of the record to the next. */
export function monotonicProblem(before: ReleaseVersion["release"], after: ReleaseVersion["release"]): string | undefined {
  if (!after) return before ? "the release was removed from the record" : undefined;
  if (after.build !== undefined && after.build > MAX_BUILD) return `the build ${after.build} is over ${MAX_BUILD}, the stores' limit`;
  if (!before) return undefined;
  if (before.version === after.version && before.build === after.build) return undefined;
  if (compareVersions(after.version, before.version) < 0) return `the version goes back from ${before.version} to ${after.version}`;
  if (before.build !== undefined && (after.build === undefined || after.build <= before.build)) return `the build goes from ${before.build} to ${after.build ?? "none"}; it only grows`;
  return undefined;
}

/** Reads and checks the whole chain of an app's record. Nothing counts unless every version up to the head holds. */
export function loadRecord(root: string, app: string): ReleaseRecord {
  const dir = releaseDir(root, app);
  const files = listFiles(dir, ".yaml");
  const problems: RecordProblem[] = [];
  const versions: ReleaseVersion[] = [];
  if (files.length === 0) return { app, versions, problems };
  const approvers = loadApprovers(root);
  let before: { v: ReleaseVersion; text: string } | undefined;
  for (const [i, path] of files.entries()) {
    const file = `.sherpa/release/${app}/${basename(path)}`;
    const text = readFileSync(path, "utf8");
    const source = new SourceDocument(file, text);
    const shape = validateAgainst(source, "release.schema.json");
    const v = (source.data ?? {}) as ReleaseVersion;
    if (shape.length > 0) {
      problems.push({ rule: "release/shape", file, message: `${file} is not a release record: ${shape.map((d) => d.message).join("; ")}` });
      break;
    }
    if (basename(path) !== `${String(i + 1).padStart(4, "0")}.yaml` || v.version !== i + 1) {
      problems.push({ rule: "release/chain", file, message: `${file} is not version ${i + 1} of the record: the chain is out of order` });
      break;
    }
    if (v.app !== app) problems.push({ rule: "release/chain", file, message: `${file} is a record of ${v.app}, not of ${app}` });
    const expected = before ? sha256(before.text) : null;
    if (v.previous !== expected) problems.push({ rule: "release/chain", file, message: `${file} does not follow the version before it: a version was edited or replaced` });
    if (approvers.problems.length > 0) problems.push({ rule: "release/signer", file, message: `the approvers file is not trusted, so no record version counts: ${approvers.problems[0]}` });
    else {
      const signer = approvers.people.find((p) => p.id === v.signedBy);
      if (!signer || !signer.roles.includes("owner")) problems.push({ rule: "release/signer", file, message: `${file} is signed by ${v.signedBy}, who is not an owner in the current approvers file` });
      else if (!verify(signedPart(v), v.signature, NAMESPACES.release, signer.key)) problems.push({ rule: "release/signer", file, message: `${file}: the signature of ${v.signedBy} does not hold, so the version was edited after it was signed` });
    }
    const monotonic = monotonicProblem(before?.v.release, v.release);
    if (monotonic) problems.push({ rule: "release/monotonic", file, message: `${file}: ${monotonic}` });
    versions.push(v);
    before = { v, text };
  }
  return { app, versions, problems, ...(problems.length === 0 && before ? { head: before.v, headHash: sha256(before.text) } : {}) };
}

/** The head of a record whose chain holds, or nothing. */
export function recordHead(root: string, app: string): ReleaseVersion | undefined {
  return loadRecord(root, app).head;
}

/**
 * What the record says against the packs' settings: each target's fields are identity settings of its pack, match their
 * patterns, and per-environment ids differ between environments. A machine, person or secret field is settings/out-of-scope.
 */
export function recordValueProblems(ws: Workspace, v: Pick<ReleaseVersion, "targets" | "release">, file = "the record"): RecordProblem[] {
  const out: RecordProblem[] = [];
  for (const [target, fields] of Object.entries(v.targets ?? {})) {
    const pack = ws.packs.get(target);
    if (!pack) {
      out.push({ rule: "release/target", file, message: `${file} has values for ${target}, which has no pack` });
      continue;
    }
    const defs = settingsOf(pack);
    for (const [field, value] of Object.entries(fields ?? {})) {
      const def = defs.find((d) => d.field === field);
      if (!def) out.push({ rule: "settings/unknown", file, message: `${target}.${field}: the pack ${target} declares no setting ${field}` });
      else if (def.scope !== "identity") out.push({ rule: "settings/out-of-scope", file, message: `${target}.${field} is a ${def.scope} value, and the release record holds only identity values` });
      else {
        const values = typeof value === "string" ? { "": value } : (value as Obj);
        if (def.perEnvironment && typeof value === "string") out.push({ rule: "release/field", file, message: `${target}.${field} has one value per environment (${field}@debug, ${field}@release)` });
        for (const [env, one] of Object.entries(values)) {
          if (def.pattern && !new RegExp(`^(?:${def.pattern})$`).test(String(one))) out.push({ rule: "release/field", file, message: `${target}.${field}${env ? `@${env}` : ""} is "${one}", which does not match ${def.pattern}` });
          if (def.type === "enum" && def.values && !def.values.includes(String(one))) out.push({ rule: "release/field", file, message: `${target}.${field}${env ? `@${env}` : ""} is "${one}", not one of ${def.values.join(", ")}` });
        }
        if (def.unique && typeof value === "object" && new Set(Object.values(value as Obj)).size < Object.keys(value as Obj).length) out.push({ rule: "release/field", file, message: `${target}.${field} is the same in two environments; each environment has its own, so a debug build never replaces the released app` });
      }
    }
  }
  return out;
}

/**
 * Writes the next version of an app's record, signed with the key given, which must be an owner's in the trusted approvers
 * file. `change` gives the new whole state from the head's. Refuses values the packs refuse.
 */
export function signRecord(ws: Workspace, app: string, change: (head: Pick<ReleaseVersion, "release" | "targets">) => Pick<ReleaseVersion, "release" | "targets">, key: string): { path: string; version: number; head: ReleaseVersion } {
  const root = ws.root;
  const record = loadRecord(root, app);
  if (record.problems.length > 0) throw new Error(`the release record of ${app} does not hold, so nobody can add to it: ${record.problems.map((p) => p.message).join("; ")}`);
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can sign the release record while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person || !person.roles.includes("owner")) throw new Error(`only an owner signs a version of the release record (0140 q3), and ${person ? `${person.id} is not one` : "your key is not in the approvers file"}`);
  const head = record.head;
  const next = change({ ...(head?.release ? { release: head.release } : {}), targets: JSON.parse(JSON.stringify(head?.targets ?? {})) as Record<string, Obj> });
  const problems = recordValueProblems(ws, next, "the new version");
  const monotonic = monotonicProblem(head?.release, next.release);
  if (monotonic) problems.push({ rule: "release/monotonic", file: "the new version", message: monotonic });
  if (problems.length > 0) throw new Error(problems.map((p) => `${p.rule}: ${p.message}`).join("; "));
  const files = listFiles(releaseDir(root, app), ".yaml");
  const previous = files.length > 0 ? sha256(readFileSync(files.at(-1)!, "utf8")) : null;
  const unsigned = { version: record.versions.length + 1, previous, app, ...(next.release ? { release: next.release } : {}), targets: next.targets, signedBy: person.id };
  const signature = sign(signedPart(unsigned), NAMESPACES.release, key);
  const v: ReleaseVersion = { ...unsigned, signature };
  const path = join(releaseDir(root, app), `${String(v.version).padStart(4, "0")}.yaml`);
  writeText(path, `# The release record of ${app}, version ${v.version}, signed by ${person.id}. Written by sherpa target link or sherpa release cut; never edited by hand.\n${stringify(v, { lineWidth: 0 })}`);
  return { path, version: v.version, head: v };
}

/** The value of an identity field at the head, for one environment. */
export function identityValue(head: ReleaseVersion | undefined, target: string, field: string, env?: Environment): string | undefined {
  const value = head?.targets?.[target]?.[field];
  if (typeof value === "string") return value;
  if (value && typeof value === "object" && env) return (value as Obj)[env] as string | undefined;
  return undefined;
}
