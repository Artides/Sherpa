import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parse } from "yaml";
import type { Diagnostic } from "./diagnostics.js";
import { parseCatalog } from "./assets/csv.js";
import { closureOf, namesOf, pascal } from "./generate/view.js";
import { asArray, sha256, type Obj, compareText } from "./util.js";
import type { IrFile, Pack, Workspace } from "./workspace.js";

/**
 * The app's facts on one target (M16, 0143): one neutral object, made from the composition and the ports it wires, from which
 * every project template, the behavior packet and G4's comparison read. A permission, a usage text or a privacy declaration
 * is never written twice: the pack lowers each capability and data use through its `deliver` tables.
 */

/** The delivery forms the engine knows: an app to publish (M16), or a library for an app someone already has (M17). */
export type Delivery = "app" | "library";
export const DELIVERIES: readonly Delivery[] = ["app", "library"];

/** Where a target's delivery comes from: the config, the brief the developer approved at G1, or the default, an app. */
export interface DeliveryChoice {
  form: Delivery;
  source: "config" | "brief" | "default";
  /** What the brief says, when it says anything for this target. */
  brief?: Delivery;
  /** What the config says, when it says anything for this target. */
  config?: Delivery;
  /** The brief the composition comes from, by its log. */
  briefId?: string;
}

/** The brief a composition comes from: the brief of its decision log (the composition's origin is a decision of that log). */
export function briefOf(ws: Workspace, composition: IrFile): string | undefined {
  const log = composition.data["log"] as string | undefined;
  if (!log) return undefined;
  const logPath = join(ws.root, ".sherpa", "decisions", `${log}.yaml`);
  const fromLog = existsSync(logPath) ? ((parse(readFileSync(logPath, "utf8")) ?? {}) as Obj)["brief"] : undefined;
  const id = typeof fromLog === "string" ? fromLog : log;
  return existsSync(join(ws.root, ".sherpa", "briefs", `${id}.brief.yaml`)) ? id : undefined;
}

/** The brief's delivery entries, by target, or nothing when it has no delivery section (it then means an app everywhere). */
export function briefDelivery(root: string, briefId: string | undefined): Record<string, Delivery> | undefined {
  if (!briefId) return undefined;
  const path = join(root, ".sherpa", "briefs", `${briefId}.brief.yaml`);
  if (!existsSync(path)) return undefined;
  const entries = asArray<Obj>(((parse(readFileSync(path, "utf8")) ?? {}) as Obj)["delivery"]);
  if (entries.length === 0) return undefined;
  return Object.fromEntries(entries.map((e) => [String(e["target"]), e["form"] as Delivery]));
}

/**
 * How a target delivers a composition, and why (M17, study §3.1): the config's `delivery.<target>` when it says, else the brief's
 * entry, else an app. The config is unsigned and cannot override what G1 approved: a value that differs is delivery/mismatch.
 */
export function deliveryChoice(ws: Workspace, composition: IrFile, target: string): DeliveryChoice {
  const briefId = briefOf(ws, composition);
  const brief = briefDelivery(ws.root, briefId)?.[target];
  const config = ((ws.config?.["delivery"] ?? {}) as Record<string, Delivery>)[target];
  const form = config ?? brief ?? "app";
  return { form, source: config ? "config" : brief ? "brief" : "default", ...(brief ? { brief } : {}), ...(config ? { config } : {}), ...(briefId ? { briefId } : {}) };
}

/**
 * The one seam every delivery step asks (study §3.9 item 2): which form a target delivers a composition as. The form chosen
 * (deliveryChoice) when the target's pack offers it (`deliver.<form>`); nothing when the composition names no such target, or the
 * pack delivers no project (a pack of 0.2, a stub, or one without the form chosen: delivery/unsupported).
 */
export function deliveryOf(ws: Workspace, composition: IrFile | undefined, target: string): Delivery | undefined {
  if (!composition || composition.kind !== "composition") return undefined;
  if (!asArray<string>(composition.data["app"]?.["targets"]).includes(target)) return undefined;
  const pack = ws.packs.get(target);
  const form = deliveryChoice(ws, composition, target).form;
  return (pack?.manifest["deliver"] as Obj | undefined)?.[form] ? form : undefined;
}

/**
 * The checks of the choice itself, at ir check, generate and G4: delivery/mismatch when the config says another form than the
 * brief, delivery/unsupported when the pack of a target does not offer the form chosen.
 */
export function deliveryChoiceProblems(ws: Workspace): Diagnostic[] {
  const out: Diagnostic[] = [];
  const at = { line: 0, character: 0 };
  const add = (file: string, ruleId: string, message: string) => out.push({ file, range: { start: at, end: at }, severity: "error", ruleId, message });
  for (const file of ws.files.filter((f) => f.kind === "composition")) {
    for (const target of asArray<string>(file.data["app"]?.["targets"])) {
      const choice = deliveryChoice(ws, file, target);
      if (choice.brief && choice.config && choice.brief !== choice.config) add(".sherpa/config.yaml", "delivery/mismatch", `delivery.${target} is ${choice.config}, and the brief ${choice.briefId} approved at G1 says ${choice.brief}: the config cannot change what G1 approved; a new choice is a new version of the brief, through G1`);
      const pack = ws.packs.get(target);
      const deliver = pack?.manifest["deliver"] as Obj | undefined;
      // The default asks nothing of a pack: a stub pack with no app form delivers nothing, as before M17.
      if (pack && deliver && choice.source !== "default" && !deliver[choice.form]) add(file.path, "delivery/unsupported", `${file.id} is delivered on ${target} as ${choice.form === "app" ? "an app" : "a library"} (${choice.source}), and the pack ${target} does not offer that form (deliver.${choice.form})`);
    }
  }
  return out;
}

export interface AppCapability {
  capability: string;
  required: boolean;
  /** By language. */
  purposes: Record<string, string>;
  /** The source language's text. */
  purpose: string;
  ports: string[];
  /** What the pack says it declares on this target, by kind. */
  declares: Record<string, string[]>;
  entitlement?: string;
  /** No pack entry: G2's app/lowering. */
  unlowered?: boolean;
}

export interface AppData {
  kind: string;
  leaves: boolean;
  linked: boolean;
  tracking: boolean;
  ports: string[];
  category?: string;
  unlowered?: boolean;
}

export interface AppPort {
  as: string;
  ir: string;
  Port: string;
  Module: string;
  slug: string;
  package: string;
  /** The module people own on this target, or nothing when an optional port's default stands in. */
  module?: string;
  /** The last part of the module's path: its package or Gradle project name. */
  moduleName?: string;
  /** The generated Default{Port} stands in (0102). */
  usesDefault: boolean;
  /** The factory the module exports (0144). */
  factory: string;
}

export interface AppIconRole {
  role: string;
  asset: string;
  path: string;
  hash: string;
}

export interface AppFacts {
  app: string;
  version: string;
  target: string;
  /** The display name, as the composition says it. */
  name: string;
  /** In code: NotesApp, the module; Notes, the product. */
  Module: string;
  Product: string;
  slug: string;
  sourceLanguage: string;
  languages: string[];
  ports: AppPort[];
  capabilities: AppCapability[];
  data: AppData[];
  /** Every value the product must declare, by kind: the union of the capabilities' and the data uses' lowering. */
  declares: Record<string, string[]>;
  entitlements: string[];
  icon: AppIconRole[];
  placeholderIcon: boolean;
  launch?: { background: string; color?: string; mark?: AppIconRole };
  /** The required-reason codes the wired ports' marks give, by reason id. */
  reasons: Record<string, string[]>;
  tracking: boolean;
}

function tableOf(pack: Pack | undefined, key: "capabilities" | "data"): Record<string, Obj> {
  return (((pack?.manifest["deliver"] as Obj | undefined)?.[key] ?? {}) as Record<string, Obj>);
}

/** The languages of the app: those of the catalogs of its features. Never written in the IR. */
export function appLanguages(ws: Workspace, composition: IrFile): { source: string; languages: string[] } {
  const languages = new Set<string>();
  let source: string | undefined;
  for (const f of closureOf(ws, composition).filter((f) => f.kind === "feature")) {
    const strings = f.data["strings"] as Obj | undefined;
    if (!strings) continue;
    source ??= strings["language"] as string;
    const asset = asArray<Obj>(f.data["assets"]).find((a) => a["id"] === strings["catalog"]);
    const path = asset ? join(ws.root, asset["path"]) : undefined;
    const catalog = path && existsSync(path) ? parseCatalog(readFileSync(path, "utf8")) : undefined;
    for (const l of catalog && typeof catalog !== "string" ? catalog.languages : [strings["language"] as string]) languages.add(l);
  }
  const src = source ?? "en";
  return { source: src, languages: [src, ...[...languages].filter((l) => l !== src).sort()] };
}

/** The ports a composition wires, as the IR files they are. */
export function wiredPorts(ws: Workspace, composition: IrFile): { as: string; file: IrFile }[] {
  return asArray<Obj>(composition.data["wiring"]).flatMap((w) => {
    const r = asArray<Obj>(composition.data["requires"]).find((x) => x["as"] === w["port"]);
    const file = r ? ws.providerOf(composition, r) : undefined;
    return file ? [{ as: w["port"] as string, file }] : [];
  });
}

/** The L2 asset a role names, found in the composition's assets. */
function assetOf(ws: Workspace, composition: IrFile, id: string | undefined, role: string): AppIconRole | undefined {
  if (!id) return undefined;
  const asset = asArray<Obj>(composition.data["assets"]).find((a) => a["id"] === id);
  if (!asset) return undefined;
  const full = join(ws.root, asset["path"]);
  return { role, asset: id, path: asset["path"], hash: existsSync(full) ? sha256(readFileSync(full)) : "" };
}

/** The value of a DTCG colour token in the composition's dtcg assets, as #RRGGBB, when it has one. */
function tokenColor(ws: Workspace, composition: IrFile, token: string): string | undefined {
  for (const asset of asArray<Obj>(composition.data["assets"]).filter((a) => a["format"] === "dtcg")) {
    const full = join(ws.root, asset["path"]);
    if (!existsSync(full)) continue;
    let node: unknown = JSON.parse(readFileSync(full, "utf8"));
    for (const part of token.split(".")) node = (node as Obj | undefined)?.[part];
    const value = (node as Obj | undefined)?.["$value"];
    if (typeof value === "string" && /^#[0-9A-Fa-f]{6}$/.test(value)) return value.toUpperCase();
  }
  return undefined;
}

/** The marks of a port's elements on one target: `annotations.marks.<target>.reasons.<id>` gives required-reason codes. */
export function portReasons(file: IrFile, target: string): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  const visit = (v: unknown): void => {
    if (Array.isArray(v)) return v.forEach(visit);
    if (!v || typeof v !== "object") return;
    const marks = ((v as Obj)["annotations"]?.["marks"] as Obj | undefined)?.[target] as Obj | undefined;
    for (const [id, codes] of Object.entries((marks?.["reasons"] ?? {}) as Record<string, string[]>)) out[id] = [...new Set([...(out[id] ?? []), ...codes])].sort();
    for (const item of Object.values(v as Obj)) visit(item);
  };
  visit(file.data);
  return out;
}

export function appFacts(ws: Workspace, composition: IrFile, target: string): AppFacts {
  const pack = ws.packs.get(target);
  const { source, languages } = appLanguages(ws, composition);
  const caps = tableOf(pack, "capabilities");
  const kinds = tableOf(pack, "data");
  const ports: AppPort[] = wiredPorts(ws, composition).map(({ as, file }) => {
    const module = ((file.data["implementations"] as Obj | undefined)?.[target] as Obj | undefined)?.["module"] as string | undefined;
    const names = namesOf(file.id);
    return { as, ir: file.id, Port: names.Port, Module: names.Module, slug: names.slug, package: names.package, ...(module ? { module, moduleName: module.split("/").at(-1)! } : {}), usesDefault: !module && file.data["optional"] === true, factory: `make${names.Port}` };
  });
  const capabilities = new Map<string, AppCapability>();
  const data = new Map<string, AppData>();
  const reasons: Record<string, string[]> = {};
  for (const { file } of wiredPorts(ws, composition)) {
    // An optional port with no module on this target declares nothing there (0102).
    const module = ((file.data["implementations"] as Obj | undefined)?.[target] as Obj | undefined)?.["module"];
    if (!module) continue;
    for (const use of asArray<Obj>(file.data["capabilities"])) {
      const id = use["capability"] as string;
      const entry = caps[id];
      const had = capabilities.get(id);
      const purposes = { ...(had?.purposes ?? {}), ...(use["purpose"] as Record<string, string>) };
      capabilities.set(id, {
        capability: id,
        required: (had?.required ?? false) || use["required"] === true,
        purposes,
        purpose: purposes[source] ?? Object.values(purposes)[0] ?? "",
        ports: [...(had?.ports ?? []), file.id],
        declares: (entry?.["declares"] ?? {}) as Record<string, string[]>,
        ...(entry?.["entitlement"] ? { entitlement: entry["entitlement"] as string } : {}),
        ...(entry ? {} : { unlowered: true }),
      });
    }
    for (const use of asArray<Obj>(file.data["data"])) {
      const id = use["kind"] as string;
      const entry = kinds[id];
      const had = data.get(id);
      data.set(id, {
        kind: id,
        leaves: (had?.leaves ?? false) || use["leaves"] === true,
        linked: (had?.linked ?? false) || use["linked"] === true,
        tracking: (had?.tracking ?? false) || use["tracking"] === true,
        ports: [...(had?.ports ?? []), file.id],
        ...(entry?.["category"] ? { category: entry["category"] as string } : {}),
        ...(entry ? {} : { unlowered: true }),
      });
    }
    for (const [id, codes] of Object.entries(portReasons(file, target))) reasons[id] = [...new Set([...(reasons[id] ?? []), ...codes])].sort();
  }
  const sorted = <T extends { capability?: string; kind?: string }>(m: Map<string, T>): T[] => [...m.values()].sort((a, b) => compareText(String(a.capability ?? a.kind), String(b.capability ?? b.kind)));
  const declares: Record<string, string[]> = {};
  for (const c of [...capabilities.values(), ...[...data.values()].map((d) => ({ declares: (kinds[d.kind]?.["declares"] ?? {}) as Record<string, string[]> }))]) {
    for (const [kind, values] of Object.entries(c.declares)) declares[kind] = [...new Set([...(declares[kind] ?? []), ...values])].sort();
  }
  const app = composition.data["app"] as Obj;
  const roles = asArray<string>((pack?.manifest["deliver"] as Obj | undefined)?.["icons"]);
  const icon = (["flat", "foreground", "monochrome"] as const).filter((r) => roles.length === 0 || roles.includes(r)).flatMap((r) => assetOf(ws, composition, app["icon"]?.[r], r) ?? []);
  const launch = app["launch"] as Obj | undefined;
  const Product = pascal(String(app["name"])) || "App";
  const color = launch ? tokenColor(ws, composition, launch["background"]) : undefined;
  const mark = launch ? assetOf(ws, composition, launch["mark"], "mark") : undefined;
  return {
    app: composition.id,
    version: composition.version,
    target,
    name: String(app["name"]),
    Module: namesOf(composition.id).Module,
    Product,
    slug: namesOf(composition.id).slug,
    sourceLanguage: source,
    languages,
    ports,
    capabilities: sorted(capabilities),
    data: sorted(data),
    declares,
    entitlements: [...new Set([...capabilities.values()].flatMap((c) => (c.entitlement ? [c.entitlement] : [])))].sort(),
    icon,
    placeholderIcon: !icon.some((r) => r.role === "flat"),
    ...(launch ? { launch: { background: launch["background"], ...(color ? { color } : {}), ...(mark ? { mark } : {}) } } : {}),
    reasons,
    tracking: [...data.values()].some((d) => d.tracking),
  };
}

/** Where a port's module is, absolute. */
export function moduleDir(ws: Workspace, module: string): string {
  return resolve(ws.root, module);
}
