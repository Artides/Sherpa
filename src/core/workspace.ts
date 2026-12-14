import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import type { Diagnostic } from "./diagnostics.js";
import { SourceDocument } from "./ir/document.js";
import type { TypeDef, TypeResolver } from "./ir/types.js";
import { ENGINE_ROOT, IR_KINDS, validateAgainst, validateIr, type IrKind } from "./ir/validate.js";
import { irHash } from "./ir/link.js";
import { asArray, compareVersions, satisfies, type Obj } from "./util.js";

export interface IrFile {
  source: SourceDocument;
  data: Obj;
  kind: IrKind;
  id: string;
  version: string;
  /** Path relative to the root of the repository. */
  path: string;
}

export interface Profile {
  id: string;
  version: string;
  manifest: Obj;
  dir: string;
  annotationSchema: object;
}

export interface Pack {
  target: string;
  manifest: Obj;
  dir: string;
}

export interface Rule {
  id: string;
  side: "spec" | "code";
  topic: string;
  mandatory: boolean;
  scope?: { irs?: string[]; targets?: string[] };
  statement: string;
  file: string;
}

function yamlFiles(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => name.endsWith(".yaml"))
    .sort()
    .map((name) => join(dir, name));
}

function folders(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => statSync(join(dir, name)).isDirectory())
    .sort();
}

/** Everything the engine knows about a project, rebuilt from the files on disk. */
export class Workspace {
  readonly files: IrFile[] = [];
  /** The frozen copies of every IR, by ID: what a frozen dependent was checked against. */
  readonly frozen = new Map<string, IrFile[]>();
  readonly profiles = new Map<string, Profile>();
  readonly packs = new Map<string, Pack>();
  readonly rules: Rule[] = [];
  /** What the files themselves say is wrong: YAML, schemas. */
  readonly diagnostics: Diagnostic[] = [];
  config: Obj | undefined;

  private constructor(readonly root: string) {}

  get dir(): string {
    return join(this.root, ".sherpa");
  }

  rel(path: string): string {
    return relative(this.root, path);
  }

  static load(root: string): Workspace {
    const ws = new Workspace(root);
    ws.loadConfig();
    ws.loadIr();
    ws.loadProfiles();
    ws.loadPacks();
    ws.loadRules();
    return ws;
  }

  private read(path: string): SourceDocument {
    return new SourceDocument(this.rel(path), readFileSync(path, "utf8"));
  }

  private loadConfig(): void {
    const path = join(this.dir, "config.yaml");
    if (!existsSync(path)) return;
    const source = this.read(path);
    const found = validateAgainst(source, "config.schema.json");
    this.diagnostics.push(...found);
    if (found.length > 0) return;
    this.config = source.data;
    const models = Object.keys(source.data["models"] as Obj);
    for (const [role, settings] of Object.entries(source.data["roles"] as Obj)) {
      if (!models.includes((settings as Obj)["model"])) {
        this.diagnostics.push(
          source.finding(["roles", role, "model"], "config/unknown-model", `the role ${role} names the model ${(settings as Obj)["model"]}, which is not one of the pinned models`),
        );
        this.config = undefined;
      }
    }
  }

  private loadIr(): void {
    for (const path of yamlFiles(join(this.dir, "ir"))) {
      const source = this.read(path);
      const found = validateIr(source);
      this.diagnostics.push(...found);
      const { kind, id, version } = source.data;
      if (found.length > 0 || !(IR_KINDS as readonly string[]).includes(kind)) continue;
      this.files.push({ source, data: source.data, kind, id, version, path: source.file });
    }
    for (const id of folders(join(this.dir, "ir", "frozen"))) {
      for (const path of yamlFiles(join(this.dir, "ir", "frozen", id))) {
        const source = this.read(path);
        const found = validateIr(source);
        this.diagnostics.push(...found);
        if (found.length > 0) continue;
        const { kind, version } = source.data;
        const record = source.data["frozen"] as Obj | undefined;
        if (source.data["id"] !== id || source.data["status"] !== "frozen" || !record || record["hash"] !== irHash(source.data)) {
          this.diagnostics.push(source.finding([], "freeze/tampered", `${source.file} is not the frozen copy of ${id} ${version} that was written at freeze`));
          continue;
        }
        this.frozen.set(id, [...(this.frozen.get(id) ?? []), { source, data: source.data, kind, id, version, path: source.file }]);
      }
    }
    const seen = new Map<string, IrFile>();
    for (const file of this.files) {
      const other = seen.get(file.id);
      if (other) this.diagnostics.push(file.source.finding(["id"], "ids/file", `the ID ${file.id} is also the ID of ${other.path}`));
      else seen.set(file.id, file);
    }
  }

  private loadProfiles(): void {
    // A profile of the project wins over the one of the same ID shipped with the engine.
    for (const base of [join(ENGINE_ROOT, "profiles"), join(this.dir, "profiles")]) {
      for (const name of folders(base)) {
        const dir = join(base, name);
        const manifestPath = join(dir, "profile.yaml");
        if (!existsSync(manifestPath)) continue;
        const source = new SourceDocument(base.startsWith(this.root) ? this.rel(manifestPath) : manifestPath, readFileSync(manifestPath, "utf8"));
        const found = validateAgainst(source, "profile.schema.json");
        this.diagnostics.push(...found);
        if (found.length > 0) continue;
        const annotationSchema = JSON.parse(readFileSync(join(dir, source.data["annotation"]), "utf8")) as object;
        this.profiles.set(source.data["id"], { id: source.data["id"], version: source.data["version"], manifest: source.data, dir, annotationSchema });
      }
    }
  }

  private loadPacks(): void {
    const base = join(this.dir, "packs");
    for (const name of folders(base)) {
      const manifestPath = join(base, name, "pack.yaml");
      if (!existsSync(manifestPath)) continue;
      const source = this.read(manifestPath);
      const found = validateAgainst(source, "pack.schema.json");
      this.diagnostics.push(...found);
      if (found.length > 0) continue;
      this.packs.set(source.data["target"], { target: source.data["target"], manifest: source.data, dir: join(base, name) });
    }
  }

  private loadRules(): void {
    for (const path of yamlFiles(join(this.dir, "rules"))) {
      const source = this.read(path);
      const found = validateAgainst(source, "rules.schema.json");
      this.diagnostics.push(...found);
      if (found.length > 0) continue;
      asArray<Obj>(source.data["rules"]).forEach((rule, index) => {
        if (this.rules.some((r) => r.id === rule["id"])) {
          this.diagnostics.push(source.finding(["rules", index, "id"], "rules/duplicate", `the rule ${rule["id"]} is defined twice`));
          return;
        }
        this.rules.push({ ...(rule as Rule), file: source.file });
      });
    }
    this.diagnostics.push(...ruleConflicts(this.rules));
  }

  file(id: string): IrFile | undefined {
    return this.files.find((f) => f.id === id);
  }

  requirement(file: IrFile, alias: string): Obj | undefined {
    return asArray<Obj>(file.data["requires"]).find((r) => r["as"] === alias);
  }

  /** The IR file an alias of `requires` stands for. */
  provider(file: IrFile, alias: string): IrFile | undefined {
    const requirement = this.requirement(file, alias);
    return requirement ? this.providerOf(file, requirement) : undefined;
  }

  /**
   * The version of a required IR a file is checked against. A frozen file keeps the frozen version its
   * snapshot names. A draft takes the working file when its version is in range, else the newest frozen one in range.
   */
  providerOf(file: IrFile, requirement: Obj): IrFile | undefined {
    const working = this.file(requirement["ir"]);
    const copies = [...(this.frozen.get(requirement["ir"]) ?? [])].sort((a, b) => compareVersions(b.version, a.version));
    if (file.data["status"] === "frozen") return copies.find((c) => c.version === requirement["snapshot"]?.["version"]) ?? working;
    if (working && satisfies(working.version, requirement["version"])) return working;
    return copies.find((c) => satisfies(c.version, requirement["version"])) ?? working;
  }

  /** The newest frozen copy of an IR below a version, if any. */
  previousFrozen(id: string, version: string): IrFile | undefined {
    return [...(this.frozen.get(id) ?? [])].sort((a, b) => compareVersions(b.version, a.version)).find((c) => compareVersions(c.version, version) < 0);
  }

  /** The files that require the one given, directly. */
  dependents(id: string): IrFile[] {
    return this.files.filter((f) => asArray<Obj>(f.data["requires"]).some((r) => r["ir"] === id));
  }

  /** Resolves named types as one file sees them: its own, and `alias.Type` in a required file. */
  resolver(file: IrFile): TypeResolver {
    return (type) => {
      const owner = type.alias ? this.provider(file, type.alias) : file;
      if (!owner) return undefined;
      const def = asArray<Obj>(owner.data["types"]).find((t) => t["id"] === type.name);
      if (!def) return undefined;
      return { ...(def as TypeDef), resolve: this.resolver(owner) };
    };
  }
}

function overlaps(a: Rule, b: Rule): boolean {
  const meet = (x: string[] | undefined, y: string[] | undefined) => !x || !y || x.some((item) => y.includes(item));
  return meet(a.scope?.irs, b.scope?.irs) && meet(a.scope?.targets, b.scope?.targets);
}

function specificity(rule: Rule): number {
  return (rule.scope?.irs ? 1 : 0) + (rule.scope?.targets ? 1 : 0);
}

/**
 * Two rules of the same side and topic whose scopes overlap are in conflict.
 * A mandatory rule wins over one that is not; otherwise the more specific wins.
 * Two mandatory rules, or two equally specific ones, cannot be resolved and block every run.
 */
export function ruleConflicts(rules: readonly Rule[]): Diagnostic[] {
  const found: Diagnostic[] = [];
  for (let i = 0; i < rules.length; i++) {
    for (let j = i + 1; j < rules.length; j++) {
      const a = rules[i]!;
      const b = rules[j]!;
      if (a.side !== b.side || a.topic !== b.topic || !overlaps(a, b)) continue;
      const range = { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } };
      if (a.mandatory && b.mandatory) {
        found.push({ file: b.file, range, severity: "error", ruleId: "rules/mandatory-conflict", message: `the mandatory rules ${a.id} and ${b.id} both decide ${a.topic}; a person must fix the rules through G0` });
      } else if (a.mandatory === b.mandatory && specificity(a) === specificity(b)) {
        found.push({ file: b.file, range, severity: "error", ruleId: "rules/conflict", message: `the rules ${a.id} and ${b.id} both decide ${a.topic} and neither is more specific` });
      }
    }
  }
  return found;
}

/** The rules of one side that apply to an IR, with conflicts resolved. */
export function rulesFor(rules: readonly Rule[], side: "spec" | "code", irId: string, target?: string): Rule[] {
  const applicable = rules.filter(
    (r) => r.side === side && (!r.scope?.irs || r.scope.irs.includes(irId)) && (!r.scope?.targets || target === undefined || r.scope.targets.includes(target)),
  );
  return applicable.filter(
    (rule) =>
      !applicable.some(
        (other) =>
          other !== rule &&
          other.topic === rule.topic &&
          ((other.mandatory && !rule.mandatory) || (other.mandatory === rule.mandatory && specificity(other) > specificity(rule))),
      ),
  );
}
