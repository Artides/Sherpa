import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { stringify } from "yaml";
import { Paths } from "../store.js";
import { asArray, compareText, hashOf, sha256, type Obj } from "../util.js";
import { prompt } from "../prompts.js";
import { rulesFor, type IrFile, type Pack, type Workspace } from "../workspace.js";
import { codeRules } from "./static.js";
import { render } from "./template.js";
import { closureOf, irView, moduleOf, namesOf, usesWire, viewTestsOn } from "./view.js";
import { viewVectors } from "../interpreter/views.js";
import { appFacts, deliveryOf, type AppFacts } from "../app.js";
import { recordHead, identityValue } from "../release.js";
import { apiJson, libraryName, librarySurface, surfaceFiles } from "../library.js";
import { resolveSetting, settingsOf } from "../settings.js";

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
  /** For a data unit: what it holds (vectors, asset, privacy, release…). A `release` unit is outside the G3 hash (0142). */
  data?: string;
  /** For a binary data unit (an asset): its bytes. `content` is then empty. */
  bytes?: Buffer;
  /** For a unit of the project: the kinds of IR whose G3 hash holds it. Absent: every kind (0145). */
  gates?: string[];
  /** A unit of the delivered project (deliver.<form>.units), made from a composition (M16). */
  project?: boolean;
  /** A test that runs hosted in the app (0109): in the app project's test host, outside the package's tests. */
  hosted?: boolean;
  /** For a model unit: how the pack writes a unit of its kind (`skills/<kind>.md`), when the pack has such a guide. */
  guide?: string;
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
  for (const file of [...frozen].sort((a, b) => compareText(a.id, b.id))) visit(file);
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
    case "app.language":
      // One unit per language of the app (M16): the texts the platform shows for it, such as the purposes of its capabilities.
      return asArray<Obj>(view["app"]?.["languageViews"]).map((l) => ({ element: l["language"], scope: l }));
    case "app.icon":
      // One unit per icon role of the app that has an asset (M16).
      return asArray<Obj>(view["app"]?.["icon"]).map((r) => ({ element: r["role"], scope: r }));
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
  const delivered = file.kind === "composition" ? deliveryOf(ws, file, pack.target) : undefined;
  if (delivered) Object.assign(view, appScope(ws, pack, file));
  // A library (M17): the app's facts and the surface, the consumer app's port, and the library's own settings.
  // Only the library's own units see it, so a module's units have the same keys in either form.
  const libraryExtra = delivered === "library" ? libraryScope(ws, pack, file, view) : undefined;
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
  const projectView: Obj = libraryExtra ? { ...view, ...libraryExtra } : view;
  // How the pack writes the wire types: given to the implementer, and part of what its units depend on, only where they are used.
  const wireGuide = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", "wire.md");
  const wire = view["usesWire"] === true && existsSync(wireGuide) ? readFileSync(wireGuide, "utf8") : undefined;
  // How the pack calls a neutral hook (M14, 0101): given to the view of a screen that has one, and only there.
  const hooksGuidePath = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", "hooks.md");
  const hooksGuide = view["hasHooks"] === true && existsSync(hooksGuidePath) ? readFileSync(hooksGuidePath, "utf8") : undefined;
  // How the pack writes a unit of one kind (0109): given to the model units of that kind, and part of what they depend on.
  const kindGuide = (kind: string): string | undefined => {
    const path = join(pack.dir, (pack.manifest["skills"] as string | undefined) ?? "skills", `${kind}.md`);
    return existsSync(path) ? readFileSync(path, "utf8") : undefined;
  };

  // What only a release unit reads (0142): the record's head. Every other unit is made without it, so a release or a team
  // change makes no other unit stale, on this target or another.
  const without = (v: Obj): Obj => (({ release: _r, identity: _i, ...rest }: Obj) => rest)(v);
  const withoutRecord = without(view);
  const projectWithoutRecord = without(projectView);
  const add = (def: Obj, element: string | undefined, scope: Obj, body: { template?: string; data?: string; bytes?: Buffer }, slice?: Obj, trace?: string[]): void => {
    const seen = def["project"] ? (def["data"] === "release" ? projectView : projectWithoutRecord) : def["data"] === "release" ? view : withoutRecord;
    const path = fill(def["path"], { ...names, ...(view["app"] ? { Product: view["app"]["Product"] as string } : {}), ...(projectView["library"] ? { Library: projectView["library"]["name"] as string } : {}), Id: element ? element[0]!.toUpperCase() + element.slice(1) : "", id: element ?? "", language: element ?? "", qualifier: (scope["qualifier"] as string | undefined) ?? "", role: element ?? "" });
    const id = [file.id, def["id"], ...(element ? [element] : [])].join("/");
    const writer = (def["writer"] ?? "template") as Writer;
    const source = body.template !== undefined ? packText(pack, body.template) : "";
    if (body.bytes !== undefined) {
      // A binary copy of an asset: no header, its key its bytes (M16).
      const key = sha256(body.bytes);
      units.push({ id: [file.id, def["id"], ...(element ? [element] : [])].join("/"), kind: def["id"], ir: file.id, version: file.version, ...(element ? { element } : {}), path, writer: "data", test: false, key, header: "", content: "", bytes: body.bytes, data: "asset", project: true });
      return;
    }
    const hooks = writer === "model" && slice?.["hooks"] !== undefined ? hooksGuide : undefined;
    const guide = writer === "model" ? kindGuide(def["id"] as string) : undefined;
    // The key keeps the value it had before its two halves were recorded, so the cache and the reuse of 0039 stay valid.
    const halves = writer === "model" ? { inputs: hashOf({ slice, stub: source, path, ...(wire ? { wire } : {}), ...(hooks ? { hooks } : {}), ...(guide ? { guide } : {}) }), process: hashOf({ implementer, pack: version }) } : undefined;
    const key =
      writer === "data"
        ? sha256(body.data!)
        : writer === "model"
          ? hashOf({ slice, stub: source, pack: version, path, implementer, ...(wire ? { wire } : {}), ...(hooks ? { hooks } : {}), ...(guide ? { guide } : {}) })
          : hashOf({ template: source, scope: plainScope({ ...seen, ...scope }), pack: version, path });
    // A data unit's key is its content; a template unit's key must not carry the vectors of another IR.
    const stamp = `ir ${file.id}@${file.version} unit ${def["id"]}${element ? `/${element}` : ""} input ${key.slice(7, 19)} pack ${pack.target}@${version}`;
    const header = (pack.manifest["header"] as string).replace("{stamp}", stamp);
    const content = writer === "data" ? body.data! : render(source, { ...seen, ...scope, header, headerText: header.replace(/^\W+/, "") }, body.template);
    units.push({ id, kind: def["id"], ir: file.id, version: file.version, ...(element ? { element } : {}), path, writer, test: def["test"] === true, key, ...(halves ?? {}), header, content, ...(slice ? { slice } : {}), ...(trace ? { trace } : {}), ...(writer === "model" && wire ? { wire } : {}), ...(hooks ? { hooks } : {}), ...(guide ? { guide } : {}), ...(writer === "data" && def["data"] ? { data: def["data"] as string } : {}), ...(def["project"] ? { project: true } : {}), ...(def["hosted"] === true ? { hosted: true } : {}) });
  };
  /** A data unit the engine computes and a pack template spells (privacy, release): its key is its bytes, as any data unit's. */
  const addRendered = (def: Obj, element: string | undefined, scope: Obj): void => {
    const text = render(packText(pack, def["template"]), { ...(def["data"] === "release" ? projectView : projectWithoutRecord), ...scope }, def["template"]);
    add({ ...def, writer: "data" }, element, scope, { data: text });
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
  // The delivered project (M16): the units of the pack's delivery form, made from the composition. Template and data only.
  const form = deliveryOf(ws, file, pack.target);
  if (form) {
    for (const raw of asArray<Obj>((pack.manifest["deliver"] as Obj)[form]?.["units"])) {
      const def: Obj = { ...raw, kind: "composition", project: true };
      if (def["writer"] === "model") throw new Error(`the pack ${pack.target} makes the project unit ${def["id"]} with a model; a project is written by programs only`);
      if (def["when"] !== undefined && projectView[def["when"]] !== true) continue;
      for (const item of elementsOf(def, projectView)) {
        if (def["writer"] === "data" && def["data"] === "asset") {
          const role = (def["asset"] as string | undefined) ?? item.element;
          const found = asArray<Obj>(view["app"]["icon"]).concat(view["app"]["launch"]?.["mark"] ? [view["app"]["launch"]["mark"]] : []).find((r) => r["role"] === role);
          if (!found) continue;
          add(def, item.element, item.scope, { bytes: readFileSync(join(ws.root, found["path"])) });
        } else if (def["writer"] === "data" && def["data"] === "api") add(def, item.element, item.scope, { data: apiJson(librarySurface(ws, file, pack.target)) });
        else if (def["writer"] === "data") addRendered(def, item.element, item.scope);
        else add(def, item.element, item.scope, { template: def["template"] });
      }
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
      // A hosted test is in the app project's test host, not among the package's tests (0109).
      hasTests: mine.some((u) => u.test && !u.hosted),
      // The data files beside the tests, by name.
      testData: mine.filter((u) => u.test && !u.hosted && u.writer === "data").map((u) => u.path.split("/").at(-1)!),
      // Always said: inside a list a template that finds no value looks at what surrounds the item.
      usesWire: usesWire(ws, file),
    };
  });
  const wire = modules.some((m) => m.usesWire);
  const delivers = files.some((f) => deliveryOf(ws, f, target) === "app");
  for (const def of asArray<Obj>(pack.manifest["units"]).filter((u) => u["from"] === "workspace")) {
    if (def["when"] !== undefined && !((def["when"] === "usesWire" && wire) || (def["when"] === "deliversApp" && delivers) || (def["when"] === "viewTests" && viewTestsOn(ws, target)))) continue;
    const source = packText(pack, def["template"]);
    const scope = { packageName: "SherpaGenerated", sourceLanguage, modules, dependencies: pack.manifest["dependencies"], platform: pack.manifest["platform"], ...(wire ? { usesWire: true } : {}) };
    const key = hashOf({ template: source, scope, pack: pack.manifest["version"] });
    const header = (pack.manifest["header"] as string).replace("{stamp}", `unit ${def["id"]} input ${key.slice(7, 19)} pack ${target}@${pack.manifest["version"]}`);
    units.unshift({ id: `workspace/${def["id"]}`, kind: def["id"], path: def["path"], writer: "template", test: false, key, header, content: render(source, { ...scope, header, headerText: header.replace(/^\W+/, "") }, def["template"]), ...(def["gates"] ? { gates: asArray<string>(def["gates"]) } : {}) });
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

/**
 * The units an IR's G3 approval is bound to (0145): its own, and the units of the project whose `gates` name its kind (all of
 * them when a unit names none). A `release` unit is in no hash: who the app belongs to and which release it is are approved at
 * G5, and a team change or a release cut reopens no G3 (0142).
 */
export function gateUnits(plan: Plan, file: IrFile): Unit[] {
  return [...plan.units.filter((u) => !u.ir && (!u.gates || u.gates.includes(file.kind))), ...plan.units.filter((u) => u.ir === file.id)].filter((u) => u.data !== "release");
}

/** The placeholder identity of an app with no release record (study §3.3): nobody's team is guessed. */
export function placeholderIdentity(facts: Pick<AppFacts, "slug">): { appId: { debug: string; release: string }; version: string; build: number } {
  const id = `local.sherpa.${facts.slug.replace(/[^a-z0-9]/g, "")}`;
  return { appId: { debug: `${id}.debug`, release: id }, version: "0.0.0", build: 0 };
}

/** What the units of an app see (M16): its facts, the release record's head or the placeholder, and the project's settings. */
function appScope(ws: Workspace, pack: Pack, file: IrFile): Obj {
  const facts = appFacts(ws, file, pack.target);
  const head = recordHead(ws.root, file.id);
  const placeholder = placeholderIdentity(facts);
  const identity: Obj = {};
  const project: Obj = {};
  // The pack's own settings only: a library form's (M17) are seen by the library's units, so no app unit's key moves.
  const packSettings = settingsOf(pack).filter((d) => !d.form);
  for (const def of packSettings) {
    if (def.scope === "identity") {
      const value = def.perEnvironment ? { debug: identityValue(head, pack.target, def.field, "debug") ?? "", release: identityValue(head, pack.target, def.field, "release") ?? "" } : (identityValue(head, pack.target, def.field) ?? def.default ?? "");
      identity[def.field] = value;
    }
    if (def.scope === "project") project[def.field] = resolveSetting(ws, pack, def).value ?? def.default ?? "";
  }
  const linked = head !== undefined;
  const appId = (identity["appId"] as Obj | undefined) ?? {};
  const release = {
    version: head?.release?.version ?? placeholder.version,
    build: head?.release?.build ?? placeholder.build,
    appId: { debug: appId["debug"] || placeholder.appId.debug, release: appId["release"] || placeholder.appId.release },
    linked,
    placeholder: !linked,
    record: head ? head.version : 0,
  };
  // A format that only adds a suffix to the debug identity (Android's applicationIdSuffix) reads it here.
  const debugId = release.appId.debug as string;
  const releaseId = release.appId.release as string;
  (release as Obj)["debugSuffix"] = debugId.startsWith(`${releaseId}.`) ? debugId.slice(releaseId.length) : "";
  const languageViews = facts.languages.map((language) => ({
    language,
    isSource: language === facts.sourceLanguage,
    qualifier: language === facts.sourceLanguage ? "" : `-${language}`,
    name: facts.name,
    purposes: facts.capabilities.flatMap((c) => Object.entries(c.declares).flatMap(([kind, keys]) => (kind === "usage" ? keys.map((key) => ({ key, text: quoteText(c.purposes[language] ?? c.purpose) })) : []))),
  }));
  const usage = facts.capabilities.flatMap((c) => asArray<string>(c.declares["usage"]).map((key) => ({ key, text: xmlText(c.purpose), capability: c.capability })));
  const permissions = asArray<string>(facts.declares["permission"]).map((name) => ({ name }));
  const background = asArray<string>(facts.declares["background"]).map((mode) => ({ mode }));
  const privacyData = facts.data.filter((d) => d.leaves).map((d) => ({ ...d, category: d.category ?? "" }));
  const reasons = Object.entries(facts.reasons).map(([id, codes]) => ({ id, type: (((pack.manifest["deliver"] as Obj | undefined)?.["reasons"] as Obj | undefined)?.[id]?.["type"] as string | undefined) ?? id, codes: codes.map((code) => ({ code })) }));
  // Stable identifiers a project format needs, from the composition and a name (an Xcode object id): the same on every run.
  const idOf = (name: string): string => createHash("sha256").update(`${file.id}/${name}`).digest("hex").slice(0, 24).toUpperCase();
  const idNames = asArray<string>(((pack.manifest["deliver"] as Obj | undefined)?.["app"] as Obj | undefined)?.["ids"]);
  const ids = Object.fromEntries(idNames.map((n) => [n, idOf(n)]));
  const root = pack.manifest["root"] as string;
  const ports = facts.ports.map((p) => ({
    ...p,
    ids: Object.fromEntries(idNames.map((n) => [n, idOf(`${p.as}/${n}`)])),
    // The module people own, from the generated root: a project under it adds one ../ per folder it is in.
    ...(p.module ? { fromRoot: relative(root, p.module) } : {}),
  }));
  const owned = ports.filter((p) => p.module);
  const viewHosts = viewHostsOf(ws, pack, file, idOf);
  // An enum setting as flags a template can test: is.<field>.<value> (a template compares nothing).
  const is: Obj = {};
  const identityIs: Obj = {};
  for (const def of packSettings.filter((d) => d.type === "enum")) {
    const value = def.scope === "identity" ? identity[def.field] : project[def.field];
    if (typeof value === "string" && value) (def.scope === "identity" ? identityIs : is)[def.field] = { [value]: true };
  }
  (release as Obj)["is"] = identityIs;
  // The launch colour as the components a format wants: #RRGGBB or #RRGGBBAA, in hex.
  const hex = /^#([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})?$/.exec(facts.launch?.color ?? "");
  const launchColor = hex ? { red: hex[1]!.toUpperCase(), green: hex[2]!.toUpperCase(), blue: hex[3]!.toUpperCase(), alpha: (parseInt(hex[4] ?? "FF", 16) / 255).toFixed(3), argb: `#${(hex[4] ?? "FF").toUpperCase()}${hex[1]}${hex[2]}${hex[3]}`.toUpperCase() } : undefined;
  return {
    is,
    app: { ...facts, ports, owned, ids, ...(viewHosts.length > 0 ? { viewHosts } : {}), ...(launchColor ? { launchColor } : {}), languageViews, usage, permissions, background, privacyData, reasons, hasReasons: reasons.length > 0, hasPrivacyData: privacyData.length > 0, entitlementList: facts.entitlements.map((e) => ({ key: e })) },
    release,
    identity,
    settings: project,
    deliversApp: true,
    ...(facts.icon.some((r) => r.role === "flat") ? { hasIcon: true } : {}),
    ...(facts.launch?.mark ? { hasLaunchMark: true } : {}),
    ...(facts.entitlements.length > 0 ? { hasEntitlements: true } : {}),
    ...(facts.capabilities.length > 0 ? { hasCapabilities: true } : {}),
  };
}

/**
 * What the units of a library see (M17), beside the app's facts: the surface, every module the library ships (generated and owned)
 * with what it needs, the port the consumer app overrides with a stub of its own, and the form chosen (`is.libraryForm.<form>`).
 */
function libraryScope(ws: Workspace, pack: Pack, file: IrFile, view: Obj): Obj {
  const app = view["app"] as Obj;
  const surface = librarySurface(ws, file, pack.target);
  const library = (pack.manifest["deliver"] as Obj)["library"] as Obj;
  const forms = Object.keys((library["forms"] ?? {}) as Obj);
  const own = Object.fromEntries(settingsOf(pack).filter((d) => d.form === "library" && d.scope === "project").map((d) => [d.field, resolveSetting(ws, pack, d).value ?? d.default ?? ""]));
  const form = (own["libraryForm"] as string | undefined) || forms[0] || "";
  const inSurface = new Set(surfaceFiles(ws, file).map((f) => f.id));
  const all = [...closureOf(ws, file), file];
  const below = (f: IrFile): IrFile[] => (f.kind === "composition" ? closureOf(ws, f) : asArray<Obj>(f.data["requires"]).flatMap((r) => all.filter((x) => x.id === r["ir"])));
  const modules = all.map((f) => ({ ...namesOf(f.id), ir: f.id, kind: f.kind, exposed: inSurface.has(f.id), deps: below(f).map((d) => moduleOf(d.id)), hasResources: f.kind === "feature" && f.data["strings"] !== undefined, usesWire: usesWire(ws, f) }));
  const ports: Obj[] = asArray<Obj>(app["ports"]).map((p) => {
    const portFile = ws.file(p["ir"] as string)!;
    const view = irView(ws, pack, portFile);
    return { ...p, operations: view["operations"], errors: view["errors"], requires: view["requires"], portDeps: [portFile, ...closureOf(ws, portFile)].map((f) => moduleOf(f.id)) };
  });
  const owned = ports.filter((p) => p["module"]);
  // The library's name in code: the app's product name, unless a module has it already.
  const name = libraryName(ws, file, pack.target);
  const facts = appFacts(ws, file, pack.target);
  // What the consuming app declares, by key: the source language's text (an xcconfig fragment cannot localize), and every language's.
  const usage = facts.capabilities.flatMap((c) => Object.entries(c.declares).flatMap(([kind, keys]) => (kind === "usage" ? keys.map((key) => ({ key, text: xcconfigText(c.purpose), capability: c.capability })) : [])));
  const purposes = facts.capabilities.flatMap((c) => Object.entries(c.declares).flatMap(([kind, keys]) => keys.flatMap((key) => facts.languages.map((language) => ({ capability: c.capability, kind, key, language, text: (c.purposes[language] ?? c.purpose).replace(/\|/g, "\\|") })))));
  const identity: Obj = { ...((view["identity"] as Obj | undefined) ?? {}) };
  const head = recordHead(ws.root, file.id);
  for (const def of settingsOf(pack).filter((d) => d.form === "library" && d.scope === "identity")) identity[def.field] = identityValue(head, pack.target, def.field) ?? def.default ?? "";
  // Maven-style coordinates as their two parts; a library with no record yet has a local placeholder, as an app does.
  const [group, artifact] = String(identity["coordinates"] ?? "").includes(":") ? String(identity["coordinates"]).split(":") : ["local.sherpa", `${facts.slug}-library`];
  identity["group"] = group;
  identity["artifact"] = artifact;
  return {
    identity,
    library: {
      ...surface,
      name,
      usage,
      purposes,
      form,
      forms,
      modules,
      exposedModules: modules.filter((m) => m.exposed),
      hiddenModules: modules.filter((m) => !m.exposed),
      ports,
      owned,
      // The consumer overrides the first port a module people own implements: it shows that any port can be replaced.
      override: owned[0] ?? ports[0],
      overrides: (owned[0] ?? ports[0]) ? [owned[0] ?? ports[0]] : [],
      usesWire: modules.some((m) => m.usesWire),
      // For binary forms: every module the library ships, each its own framework.
      binaries: [...(modules.some((m) => m.usesWire) ? ["SherpaRuntime"] : []), ...modules.map((m) => m.Module), ...owned.map((o) => o["moduleName"] as string), name],
    },
    is: { ...((view["is"] as Obj | undefined) ?? {}), libraryForm: { [form]: true } },
    librarySettings: own,
    deliversApp: false,
    deliversLibrary: true,
    ...(app["hasPrivacyData"] || app["hasReasons"] ? { hasPrivacy: true } : {}),
  };
}

/** A value in an xcconfig file: `//` would start a comment there. */
function xcconfigText(text: string): string {
  return text.replace(/\n/g, " ").replace(/\/\//g, "/$()/");
}

/** Whether a pack runs its view tests hosted in the app (0109): `viewTests.host: app`. */
export function viewTestsHosted(pack: Pack): boolean {
  return (pack.manifest["viewTests"] as Obj | undefined)?.["host"] === "app";
}

/** What only a pack's test host may contain (0109): never the app target, its sources or its release product. */
export function hostOnlyOf(pack: Pack): string[] {
  return asArray<string>((pack.manifest["viewTests"] as Obj | undefined)?.["hostOnly"]);
}

/**
 * The test hosts an app project carries (0109): one per feature of the composition, when the pack runs its view tests
 * hosted and the project turns them on for the target. Each links the feature and the ports it requires.
 */
function viewHostsOf(ws: Workspace, pack: Pack, file: IrFile, idOf: (name: string) => string): Obj[] {
  if (!viewTestsHosted(pack) || !viewTestsOn(ws, pack.target)) return [];
  const hostIds = asArray<string>(((pack.manifest["deliver"] as Obj | undefined)?.["app"] as Obj | undefined)?.["hostIds"]);
  const slug = file.id.replace(/[^a-z0-9]/gi, "").toLowerCase();
  return closureOf(ws, file)
    .filter((f) => f.kind === "feature")
    .map((feature) => {
      const { Module } = namesOf(feature.id);
      const linked = [feature.id, ...asArray<Obj>(feature.data["requires"]).filter((r) => ws.providerOf(feature, r)?.kind === "port").map((r) => r["ir"] as string)];
      return {
        Module,
        ir: feature.id,
        bundleId: `local.sherpa.${slug}.${Module.toLowerCase()}.viewtests`,
        ids: Object.fromEntries(hostIds.map((n) => [n, idOf(`view/${feature.id}/${n}`)])),
        products: linked.map((id) => ({ Module: moduleOf(id), ids: { bf: idOf(`view/${feature.id}/${id}/bf`), dep: idOf(`view/${feature.id}/${id}/dep`) } })),
      };
    });
}

/** The composition whose app hosts a feature's view tests on a target (0109): the first frozen one that delivers an app with it. */
export function viewHostOf(ws: Workspace, feature: IrFile, target: string): IrFile | undefined {
  return ws.files
    .filter((f) => f.kind === "composition" && f.data["status"] === "frozen" && deliveryOf(ws, f, target) === "app" && waitingOf(ws, f) === undefined)
    .sort((a, b) => compareText(a.id, b.id))
    .find((c) => closureOf(ws, c).some((f) => f.id === feature.id));
}

function quoteText(text: string): string {
  return text.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n");
}

function xmlText(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}
