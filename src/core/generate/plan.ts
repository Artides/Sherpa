import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { stringify } from "yaml";
import { Paths } from "../store.js";
import { asArray, hashOf, sha256, type Obj } from "../util.js";
import { prompt } from "../prompts.js";
import { rulesFor, type IrFile, type Pack, type Workspace } from "../workspace.js";
import { codeRules } from "./static.js";
import { render } from "./template.js";
import { closureOf, irView, moduleOf, namesOf, usesWire } from "./view.js";
import { viewVectors } from "../interpreter/views.js";

export type Writer = "template" | "data" | "model";

/** One file of generated code: what it is made from, where it goes and who writes it. */
export interface Unit {
  /** `notes.feature/useCase/createNote`; a unit of the whole project has no IR. */
  id: string;
  kind: string;
  ir?: string;
  version?: string;
  element?: string;
  /** Under the root of the pack. */
  path: string;
  writer: Writer;
  test: boolean;
  /** What the unit depends on, hashed. The same key means the same bytes. */
  key: string;
  /** For a model unit: the half of what it depends on that says what the file is about: slice, stub, path, wire. */
  inputs?: string;
  /** For a model unit: the half that says how it is written: the implementer key and the pack's version. */
  process?: string;
  header: string;
  /** For a template or data unit: the file. For a model unit: the stub, which compiles and does nothing. */
  content: string;
  /** For a model unit: the part of the IR the implementer is given. */
  slice?: Obj;
  /** For a model unit: the IDs that must each mark a place in the code. */
  trace?: string[];
  /** For a model unit of an IR that uses a timestamp, a duration or bytes: how the pack writes them. */
  wire?: string;
  /** For the view of a screen with neutral hooks (M14): how the pack calls them. */
  hooks?: string;
}

export interface Plan {
  target: string;
  pack: Pack;
  /** From the repository root. */
  root: string;
  files: IrFile[];
  units: Unit[];
  /** Frozen compositions that are not generated yet, and why. */
  waiting: { ir: string; why: string }[];
}

export const NOT_GENERATED = "sherpa: not generated";

function fill(pattern: string, values: Record<string, string>): string {
  return pattern.replace(/\{(\w+)\}/g, (whole, name: string) => values[name] ?? whole);
}

function packText(pack: Pack, path: string): string {
  const full = join(pack.dir, path);
  if (!existsSync(full)) throw new Error(`the pack ${pack.target} has no file ${path}`);
  return readFileSync(full, "utf8");
}

/** The frozen IR files a target is generated from, each after the ones it requires. */
/**
 * Why an app cannot be put together yet: a composition is built on exact frozen versions of what is below it,
 * and the code of each of those is generated from the frozen working file. When the two are not the same version,
 * the composition waits until it requires the new one.
 */
export function waitingOf(ws: Workspace, file: IrFile): string | undefined {
  if (file.kind !== "composition") return undefined;
  const visit = (of: IrFile): string | undefined => {
    for (const r of asArray<Obj>(of.data["requires"])) {
      const working = ws.file(r["ir"]);
      const wanted = r["snapshot"]?.["version"] as string | undefined;
      if (!working) return `${r["ir"]} is not in the project`;
      if (working.data["status"] !== "frozen") return `${working.id} ${working.version} is not frozen; code comes from frozen IR files only`;
      if (wanted !== working.version) return `it is built on ${working.id} ${wanted ?? "of no version"} and ${working.version} is the frozen one: open a new version of ${file.id} that requires it`;
      const deeper = visit(working);
      if (deeper) return deeper;
    }
    return undefined;
  };
  return visit(file);
}

export function generable(ws: Workspace, pack: Pack): IrFile[] {
  const kinds = new Set(asArray<Obj>(pack.manifest["units"]).map((u) => u["kind"]));
  const frozen = ws.files.filter((f) => f.data["status"] === "frozen" && kinds.has(f.kind) && waitingOf(ws, f) === undefined);
  const done: IrFile[] = [];
  const visit = (file: IrFile): void => {
    if (done.includes(file)) return;
    for (const r of asArray<Obj>(file.data["requires"])) {
      const provider = frozen.find((f) => f.id === r["ir"]);
      if (provider) visit(provider);
    }
    done.push(file);
  };
  for (const file of [...frozen].sort((a, b) => a.id.localeCompare(b.id))) visit(file);
  return done;
}

function vectorsOf(ws: Workspace, file: IrFile): string {
  const path = join(new Paths(ws.root).tests(file.id, file.version), "vectors.json");
  if (!existsSync(path)) throw new Error(`${file.id} ${file.version} is frozen and has no vectors at ${path}`);
  const text = readFileSync(path, "utf8");
  const walks = walksOf(ws, file);
  if (walks.length === 0) return text;
  // The walks' records join the written scenarios' in the vectors the tests read, each under its walk's ID.
  const vectors = JSON.parse(text) as Obj;
  return `${JSON.stringify({ ...vectors, scenarios: [...asArray(vectors["scenarios"]), ...walks.map((w) => ({ id: w["id"], records: w["records"] }))] }, null, 2)}\n`;
}

/** The stored walks of a frozen feature, or none: read as they are, never computed here (oracle.ts checks them). */
export function walksOf(ws: Workspace, file: IrFile): Obj[] {
  return asArray<Obj>(walksFileOf(ws, file)?.["walks"]);
}

export function walksFileOf(ws: Workspace, file: IrFile): Obj | undefined {
  if (file.kind !== "feature") return undefined;
  const path = join(new Paths(ws.root).tests(file.id, file.version), "walks.json");
  if (!existsSync(path)) return undefined;
  try {
    return JSON.parse(readFileSync(path, "utf8")) as Obj;
  } catch {
    return undefined;
  }
}

/** The elements one unit definition makes units from, and what a model must trace in each. */
function elementsOf(def: Obj, view: Obj): { element?: string; scope: Obj; slice?: Obj; trace?: string[] }[] {
  const ids = (list: unknown): string[] => asArray<Obj>(list).map((x) => x["id"] as string);
  // A slice is what the IR file says, untouched: never the element as the templates see it.
  const raw = (section: string, element: Obj): Obj => asArray<Obj>(view["$data"][section]).find((x) => x["id"] === element["id"])!;
  const signature = (useCase: Obj): Obj => ({ id: useCase["id"], description: useCase["description"], input: asArray<Obj>(useCase["input"]).map((i) => ({ id: i["id"], type: i["type"] })), output: useCase["output"], errors: useCase["errors"] });
  switch (def["from"] as string) {
    case "ir":
      return [{ scope: { machines: view["stateMachines"] ?? [], checked: asArray<Obj>(view["types"]).filter((t) => asArray(t["invariants"]).length > 0) } }];
    case "type":
      return asArray<Obj>(view["types"]).map((t) => ({ element: t["id"], scope: t }));
    case "error":
      return asArray<Obj>(view["errors"]).map((e) => ({ element: e["id"], scope: { ...e, isError: true, fields: e["fields"] ?? [] } }));
    case "type.invariants":
      return asArray<Obj>(view["types"])
        .filter((t) => asArray(t["invariants"]).length > 0)
        .map((t) => ({ element: t["id"], scope: t, slice: { type: raw("types", t) }, trace: ids(t["invariants"]) }));
    case "stateMachine":
      return asArray<Obj>(view["stateMachines"]).map((m) => ({
        element: m["id"],
        scope: m,
        slice: { stateMachine: raw("stateMachines", m), subject: asArray<Obj>(view["$data"]["types"]).find((t) => t["id"] === m["subject"]?.["type"]) },
        trace: ids(m["transitions"]),
      }));
    case "useCase":
      return asArray<Obj>(view["useCases"]).map((u) => ({ element: u["id"], scope: u, slice: { useCase: raw("useCases", u), errors: view["$data"]["errors"], requires: view["$requires"] }, trace: ids(u["steps"]) }));
    case "screen":
      return asArray<Obj>(view["screens"]).map((s) => {
        const raw = asArray<Obj>(view["$screens"]).find((x) => x["id"] === s["id"])!;
        const routes = asArray<Obj>(view["$routes"]).filter((r) => r["from"] === s["id"]);
        if (def["id"] === "screenView") {
          // The neutral hooks attached to this screen (M14), only when it has some: a screen without keeps its key.
          const hooks = asArray<Obj>(view["$data"]["hooks"]).filter((h) => h["at"]?.["screen"] === s["id"]);
          return { element: s["id"], scope: s, slice: { screen: { ...raw, viewState: { ...raw["viewState"], transitions: undefined, ignored: undefined } }, strings: view["$strings"], ...(hooks.length > 0 ? { hooks } : {}) }, trace: [...asArray<Obj>(s["nodes"]).map((n) => n["id"] as string), ...hooks.map((h) => h["id"] as string)] };
        }
        return { element: s["id"], scope: s, slice: { screen: raw, routes, useCases: asArray<Obj>(view["useCases"]).map(signature), errors: ids(view["errors"]) }, trace: ids(raw["viewState"]["transitions"]) };
      });
    case "strings.language":
      return asArray<Obj>(view["strings"]?.["languages"]).map((l) => ({ element: l["language"], scope: l }));
    case "composition.feature":
      // One unit per feature of the app: the feature as its own templates see it, reached through the root.
      return asArray<Obj>(view["$features"]).map((f) => ({ element: f["alias"], scope: f }));
    default:
      throw new Error(`a unit is made from ${def["from"]}, which the engine does not know`);
  }
}

function unitsOfFile(ws: Workspace, pack: Pack, file: IrFile, implementer: string): Unit[] {
  const base = irView(ws, pack, file);
  const snapshots = asArray<Obj>(file.data["requires"]).map((r) => ({ as: r["as"], ir: r["ir"], elements: asArray<Obj>(r["snapshot"]?.["elements"]).map((e) => e["signature"] ?? e) }));
  const view: Obj = {
    ...base,
    $requires: snapshots,
    $data: file.data,
    $screens: file.data["screens"],
    $routes: file.data["navigation"]?.["routes"],
    $strings: asArray<Obj>(file.data["strings"]?.["keys"]).map((k) => ({ id: k["id"], args: k["args"] })),
  };
  if (file.kind === "composition") {
    view["$features"] = asArray<Obj>(base["features"]).map((f) => {
      const feature = ws.files.find((x) => x.id === f["ir"])!;
      // What the root is given in a test: the fake the scenario scripts where the feature uses the port, a fresh fake elsewhere.
      const rootArgs = asArray<Obj>(base["wiredPorts"]).map((w) => ({ as: w["as"], value: asArray<Obj>(f["ports"]).find((p) => p["wired"] === w["as"])?.["as"] ?? `Fake${w["Port"]}()` }));
      return { ...irView(ws, pack, feature), viaRoot: true, alias: f["alias"], Alias: f["Alias"], root: base["ir"], rootArgs, $vectors: vectorsOf(ws, feature) };
    });
  }
  const names = namesOf(file.id);
  const vectors = pack.manifest["units"].some((u: Obj) => u["kind"] === file.kind && ((u["writer"] === "data" && u["data"] !== "featureVectors") || u["id"] === "contract")) ? vectorsOf(ws, file) : "";
  if (file.kind === "port") view["contractCases"] = JSON.stringify((JSON.parse(vectors) as Obj)["cases"] ?? []);
  const version = pack.manifest["version"] as string;
  const units: Unit[] = [];
  // How the pack writes the wire types: given to the implementer, and part of what its units depend on, only where they are used.
  const wireGuide = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", "wire.md");
  const wire = view["usesWire"] === true && existsSync(wireGuide) ? readFileSync(wireGuide, "utf8") : undefined;
  // How the pack calls a neutral hook (M14, 0101): given to the view of a screen that has one, and only there.
  const hooksGuidePath = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", "hooks.md");
  const hooksGuide = view["hasHooks"] === true && existsSync(hooksGuidePath) ? readFileSync(hooksGuidePath, "utf8") : undefined;

  const add = (def: Obj, element: string | undefined, scope: Obj, body: { template?: string; data?: string }, slice?: Obj, trace?: string[]): void => {
    const path = fill(def["path"], { ...names, Id: element ? element[0]!.toUpperCase() + element.slice(1) : "", id: element ?? "", language: element ?? "", qualifier: (scope["qualifier"] as string | undefined) ?? "" });
    const id = [file.id, def["id"], ...(element ? [element] : [])].join("/");
    const writer = (def["writer"] ?? "template") as Writer;
    const source = body.template !== undefined ? packText(pack, body.template) : "";
    const hooks = writer === "model" && slice?.["hooks"] !== undefined ? hooksGuide : undefined;
    // The key keeps the value it had before its two halves were recorded, so the cache and the reuse of 0039 stay valid.
    const halves = writer === "model" ? { inputs: hashOf({ slice, stub: source, path, ...(wire ? { wire } : {}), ...(hooks ? { hooks } : {}) }), process: hashOf({ implementer, pack: version }) } : undefined;
    const key =
      writer === "data"
        ? sha256(body.data!)
        : writer === "model"
          ? hashOf({ slice, stub: source, pack: version, path, implementer, ...(wire ? { wire } : {}), ...(hooks ? { hooks } : {}) })
          : hashOf({ template: source, scope: plainScope({ ...view, ...scope }), pack: version, path });
    // A data unit's key is its content; a template unit's key must not carry the vectors of another IR.
    const stamp = `ir ${file.id}@${file.version} unit ${def["id"]}${element ? `/${element}` : ""} input ${key.slice(7, 19)} pack ${pack.target}@${version}`;
    const header = (pack.manifest["header"] as string).replace("{stamp}", stamp);
    const content = writer === "data" ? body.data! : render(source, { ...view, ...scope, header, headerText: header.replace(/^\W+/, "") }, body.template);
    units.push({ id, kind: def["id"], ir: file.id, version: file.version, ...(element ? { element } : {}), path, writer, test: def["test"] === true, key, ...(halves ?? {}), header, content, ...(slice ? { slice } : {}), ...(trace ? { trace } : {}), ...(writer === "model" && wire ? { wire } : {}), ...(hooks ? { hooks } : {}) });
  };

  for (const def of asArray<Obj>(pack.manifest["units"])) {
    if (def["kind"] !== file.kind) continue;
    if (def["when"] !== undefined && view[def["when"]] !== true) continue;
    for (const item of elementsOf(def, view)) {
      // The feature's own scenario tests get one test per walk too: a change in the engine, not in the pack's template.
      if (def["id"] === "scenarioTests") {
        const walks = walksOf(ws, file).map((w) => ({ id: w["id"], title: w["title"] }));
        if (walks.length > 0) item.scope = { ...item.scope, scenarios: [...asArray<Obj>(view["scenarios"]), ...walks] };
      }
      if (def["writer"] === "data") add(def, item.element, item.scope, { data: def["data"] === "contractCases" ? `${view["contractCases"]}\n` : def["data"] === "featureVectors" ? (item.scope["$vectors"] as string) : def["data"] === "views" ? `${JSON.stringify(viewVectors(ws, file), null, 2)}\n` : vectors });
      else add(def, item.element, item.scope, { template: def["writer"] === "model" ? def["stub"] : def["template"] }, item.slice, item.trace);
    }
  }
  for (const [rule, lowering] of Object.entries((pack.manifest["lowering"] ?? {}) as Record<string, Obj>)) {
    const profile = rule.split(".")[0]!;
    if (!lowering["path"] || !asArray<Obj>(file.data["profiles"]).some((p) => p["id"] === profile)) continue;
    add({ id: `lowering-${rule.replace(".", "-")}`, path: lowering["path"], writer: "template" }, undefined, {}, { template: lowering["template"] });
  }
  return units;
}

/** A scope as a key sees it: without the texts that only say where the file came from. */
function plainScope(scope: Obj): unknown {
  const { header: _h, headerText: _t, ...rest } = scope;
  return JSON.parse(JSON.stringify(rest));
}

/** What a model unit depends on besides the IR: the model, its instructions and the rules it must follow. */
export function implementerKey(ws: Workspace, pack: Pack): string {
  const guide = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", "implementer.md");
  return hashOf({
    model: (ws.config?.["roles"] as Obj | undefined)?.["implementer"]?.["model"],
    prompt: `${prompt("implementer")}\n\n${prompt("ir-semantics")}`,
    guide: existsSync(guide) ? readFileSync(guide, "utf8") : "",
    rules: codeRules(pack),
    team: rulesFor(ws.rules, "code", "", pack.target).map((r) => [r.id, r.statement]),
  });
}

/** Everything a target is made of, from the frozen IR files and the pack. Nothing is written. */
export function planTarget(ws: Workspace, target: string): Plan {
  const pack = ws.packs.get(target);
  if (!pack) throw new Error(`there is no pack for the target ${target} in .sherpa/packs`);
  if (!pack.manifest["root"] || !pack.manifest["types"]) throw new Error(`the pack ${target} is a stub: it cannot generate code`);
  const files = generable(ws, pack);
  const implementer = implementerKey(ws, pack);
  const units = files.flatMap((file) => unitsOfFile(ws, pack, file, implementer));
  const sourceLanguage = (files.find((f) => f.data["strings"])?.data["strings"] as Obj | undefined)?.["language"] ?? "en";
  // A composition is built on everything below it; any other IR on what it names.
  const below = (file: IrFile): IrFile[] => {
    const ids = file.kind === "composition" ? closureOf(ws, file).map((f) => f.id) : asArray<Obj>(file.data["requires"]).map((r) => r["ir"] as string);
    return ids.flatMap((id) => files.filter((f) => f.id === id));
  };
  const modules = files.map((file) => {
    const mine = units.filter((u) => u.ir === file.id);
    return {
      ...namesOf(file.id),
      ir: file.id,
      kind: file.kind,
      isFeature: file.kind === "feature",
      isComposition: file.kind === "composition",
      deps: below(file).map((f) => moduleOf(f.id)),
      requires: below(file).map((f) => namesOf(f.id)),
      hasResources: mine.some((u) => u.path.includes("/Resources/")),
      hasTests: mine.some((u) => u.test),
      // The data files beside the tests, by name.
      testData: mine.filter((u) => u.test && u.writer === "data").map((u) => u.path.split("/").at(-1)!),
      // Always said: inside a list a template that finds no value looks at what surrounds the item.
      usesWire: usesWire(ws, file),
    };
  });
  const wire = modules.some((m) => m.usesWire);
  for (const def of asArray<Obj>(pack.manifest["units"]).filter((u) => u["from"] === "workspace")) {
    if (def["when"] !== undefined && !(def["when"] === "usesWire" && wire)) continue;
    const source = packText(pack, def["template"]);
    const scope = { packageName: "SherpaGenerated", sourceLanguage, modules, dependencies: pack.manifest["dependencies"], platform: pack.manifest["platform"], ...(wire ? { usesWire: true } : {}) };
    const key = hashOf({ template: source, scope, pack: pack.manifest["version"] });
    const header = (pack.manifest["header"] as string).replace("{stamp}", `unit ${def["id"]} input ${key.slice(7, 19)} pack ${target}@${pack.manifest["version"]}`);
    units.unshift({ id: `workspace/${def["id"]}`, kind: def["id"], path: def["path"], writer: "template", test: false, key, header, content: render(source, { ...scope, header, headerText: header.replace(/^\W+/, "") }, def["template"]) });
  }
  const paths = new Map<string, string>();
  for (const unit of units) {
    if (paths.has(unit.path)) throw new Error(`the units ${paths.get(unit.path)} and ${unit.id} both write ${unit.path}`);
    paths.set(unit.path, unit.id);
  }
  const waiting = ws.files.filter((f) => f.data["status"] === "frozen").flatMap((f) => {
    const why = waitingOf(ws, f);
    return why ? [{ ir: f.id, why }] : [];
  });
  return { target, pack, root: pack.manifest["root"], files, units, waiting };
}

/** The slice of a model unit as the implementer reads it. */
export function sliceText(unit: Unit): string {
  return stringify(unit.slice, { lineWidth: 0 });
}
