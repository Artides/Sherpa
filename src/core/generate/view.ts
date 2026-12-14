import { readFileSync } from "node:fs";
import { join } from "node:path";
import { parseCatalog, placeholders } from "../assets/csv.js";
import { parseType, type TypeExpr } from "../ir/types.js";
import { walkNodes } from "../ir/scopes.js";
import { defaultValue } from "../interpreter/defaults.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Pack, Workspace } from "../workspace.js";

export function pascal(text: string): string {
  return text
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean)
    .map((part) => part[0]!.toUpperCase() + part.slice(1))
    .join("");
}

/** The name of the code module of an IR: `notes.note-store` gives `NotesNoteStore`. */
export function moduleOf(irId: string): string {
  return pascal(irId);
}

/** The names of an IR in code, in the spellings packs use: `notes.note-store` gives NotesNoteStore, notes-note-store, notes.notestore, notes/notestore. */
export function namesOf(irId: string): { Module: string; Port: string; slug: string; package: string; packagePath: string } {
  const parts = irId.split(".").map((part) => part.replace(/[^A-Za-z0-9]+/g, "").toLowerCase());
  return { Module: moduleOf(irId), Port: portName(irId), slug: irId.replace(/[^A-Za-z0-9]+/g, "-").toLowerCase(), package: parts.join("."), packagePath: parts.join("/") };
}

/** The name of a port in code: the last part of the IR's ID, `notes.note-store` gives `NoteStore`. */
export function portName(irId: string): string {
  return pascal(irId.split(".").at(-1)!);
}

/** A string between double quotes in Swift, Kotlin, a .strings file or JSON: the escapes they share. */
export function quoted(text: string): string {
  return text.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n").replace(/\t/g, "\\t");
}

/** How a pack spells the types of the IR. */
export function nativeType(pack: Pack, type: TypeExpr): string {
  const spell = pack.manifest["types"] as Record<string, string>;
  const need = (key: string): string => {
    const found = spell[key];
    if (found === undefined) throw new Error(`the pack ${pack.target} does not say how to write the type ${key}`);
    return found;
  };
  switch (type.kind) {
    case "prim":
      return need(type.name);
    case "unit":
      return need("unit");
    case "list":
      return need("list").replace("{0}", nativeType(pack, type.item));
    case "map":
      return need("map").replace("{0}", nativeType(pack, type.key)).replace("{1}", nativeType(pack, type.value));
    case "named":
      return type.name;
  }
}

/**
 * A copy of IR data for templates. Every element with an `id` also gets `Id` (capitalised) and `name`
 * (the ID, escaped when the target reserves the word); every declared type also gets its native spelling.
 */
export function decorate(pack: Pack, value: unknown): any {
  const reserved = new Set(asArray<string>(pack.manifest["reserved"]));
  const escape = (pack.manifest["escape"] as string | undefined) ?? "{0}";
  const visit = (v: unknown): unknown => {
    if (Array.isArray(v)) return v.map(visit);
    if (v === null || typeof v !== "object") return v;
    const out: Obj = {};
    for (const [key, item] of Object.entries(v)) out[key] = visit(item);
    if (typeof out["id"] === "string") {
      out["Id"] = (out["id"][0] as string).toUpperCase() + out["id"].slice(1);
      out["camel"] = (out["id"][0] as string).toLowerCase() + out["id"].slice(1);
      out["name"] = reserved.has(out["camel"]) ? escape.replace("{0}", out["camel"]) : out["camel"];
      if (typeof out["kind"] === "string") out[`is${pascal(out["kind"])}`] = true;
      if (typeof out["output"] === "string") out["returnsValue"] = out["output"] !== "unit";
      for (const key of ["type", "output"]) {
        const parsed = typeof out[key] === "string" ? parseType(out[key]) : undefined;
        if (parsed) out[`${key}Native`] = nativeType(pack, parsed);
      }
    }
    return out;
  };
  return visit(value);
}

function tokensOf(ws: Workspace): Obj {
  const profile = ws.profiles.get("motion");
  const input = asArray<Obj>(profile?.manifest["inputs"]).find((i) => i["id"] === "tokens");
  if (!input) return { transitions: [] };
  const tree = JSON.parse(readFileSync(join(ws.root, input["path"]), "utf8")) as Obj;
  const transitions: Obj[] = [];
  const walk = (node: Obj, path: string[], type?: string): void => {
    const here = (node["$type"] as string | undefined) ?? type;
    if ("$value" in node) {
      if (here !== "transition") return;
      const v = node["$value"] as Obj;
      const ms = (d: Obj | undefined): number => (d ? (d["unit"] === "s" ? d["value"] * 1000 : d["value"]) : 0);
      const [x1, y1, x2, y2] = v["timingFunction"] as number[];
      transitions.push({ token: path.join("."), id: path.at(-1), Id: pascal(path.at(-1)!), description: node["$description"] ?? "", durationMs: ms(v["duration"]), delayMs: ms(v["delay"]), durationSeconds: ms(v["duration"]) / 1000, delaySeconds: ms(v["delay"]) / 1000, x1, y1, x2, y2 });
      return;
    }
    for (const [key, child] of Object.entries(node)) if (!key.startsWith("$") && child && typeof child === "object") walk(child as Obj, [...path, key], here);
  };
  walk(tree, []);
  return { transitions };
}

/** What every template of an IR sees: the IR itself, decorated, and what the engine worked out around it. */
/** Whether a target's packs write view tests: `viewTests` is true for every target, or the list of those that have them (0105). */
export function viewTestsOn(ws: Workspace, target: string): boolean {
  const on = ws.config?.["viewTests"];
  return on === true || (Array.isArray(on) && on.includes(target));
}

export function irView(ws: Workspace, pack: Pack, file: IrFile): Obj {
  const data = decorate(pack, file.data) as Obj;
  const requires = asArray<Obj>(file.data["requires"]).map((r) => {
    const provider = ws.providerOf(file, r)!;
    return { as: r["as"], ir: provider.id, kind: provider.kind, ...namesOf(provider.id), isPort: provider.kind === "port", version: provider.version };
  });
  const view: Obj = {
    ...data,
    ir: { id: file.id, version: file.version, kind: file.kind, ...namesOf(file.id) },
    target: pack.target,
    platform: pack.manifest["platform"],
    requires,
    ports: requires.filter((r) => r.isPort),
  };
  if (file.kind === "feature") featureView(ws, pack, file, view);
  if (file.kind === "composition") compositionView(ws, pack, file, view);
  // Said only when it is so: the runtime with the wire types is part of a project only when something uses them.
  if (usesWire(ws, file)) view["usesWire"] = true;
  // M14 (0100–0102), each said only when it is so, so that a project that uses none keeps every key it had.
  if (file.kind === "feature" && viewTestsOn(ws, pack.target)) view["viewTests"] = true;
  if (file.kind === "feature" && asArray(file.data["hooks"]).length > 0) {
    view["hasHooks"] = true;
    view["hooks"] = asArray<Obj>(view["hooks"]).map((h) => ({ ...h, screen: h["at"]["screen"], node: h["at"]["node"] ?? "", on: h["at"]["on"] ?? "", onNode: h["at"]["node"] !== undefined }));
  }
  if (file.kind === "port" && file.data["optional"] === true) {
    view["operations"] = asArray<Obj>(view["operations"]).map((op, i) => {
      const raw = asArray<Obj>(file.data["operations"])[i]!;
      const fails = raw["default"]?.["fails"] as string | undefined;
      const value = raw["default"]?.["returns"] !== undefined ? defaultValue(ws, file, raw) : undefined;
      return { ...op, defaultFails: fails ?? "", DefaultFails: fails ? fails[0]!.toUpperCase() + fails.slice(1) : "", defaultFailsCamel: fails ? fails[0]!.toLowerCase() + fails.slice(1) : "", failsByDefault: fails !== undefined, defaultJson: value !== undefined ? quoted(JSON.stringify(value)) : "" };
    });
  }
  return view;
}

const WIRE_TYPES = new Set(["timestamp", "duration", "bytes"]);

/** Whether a file, or a file it needs, declares something of the type timestamp, duration or bytes. */
export function usesWire(ws: Workspace, file: IrFile): boolean {
  const inType = (t: TypeExpr | undefined): boolean =>
    !t ? false : t.kind === "prim" ? WIRE_TYPES.has(t.name) : t.kind === "list" ? inType(t.item) : t.kind === "map" ? inType(t.key) || inType(t.value) : false;
  const visit = (v: unknown): boolean => {
    if (Array.isArray(v)) return v.some(visit);
    if (v === null || typeof v !== "object") return false;
    const o = v as Obj;
    if (typeof o["id"] === "string" && ["type", "output"].some((key) => typeof o[key] === "string" && inType(parseType(o[key])))) return true;
    return Object.values(o).some(visit);
  };
  return [file, ...closureOf(ws, file)].some((f) => visit(f.data));
}

/** Every IR a file needs, directly or not, providers first. */
export function closureOf(ws: Workspace, file: IrFile): IrFile[] {
  const done: IrFile[] = [];
  const visit = (f: IrFile): void => {
    for (const r of asArray<Obj>(f.data["requires"])) {
      const provider = ws.providerOf(f, r);
      if (provider && !done.includes(provider)) {
        visit(provider);
        done.push(provider);
      }
    }
  };
  visit(file);
  return done;
}

/**
 * What the templates of a composition see: its features with the ports each receives, and where the app starts.
 * This version wires one instance of a port for the life of the app and starts at the first entry of a feature.
 */
function compositionView(ws: Workspace, pack: Pack, file: IrFile, view: Obj): void {
  const required = (alias: string): IrFile | undefined => ws.providerOf(file, asArray<Obj>(file.data["requires"]).find((r) => r["as"] === alias) ?? {});
  if (asArray(file.data["navigation"]).length > 0) throw new Error(`${file.id} links features to each other (navigation), which the generator does not do yet`);
  const wiring = asArray<Obj>(file.data["wiring"]);
  view["wiredPorts"] = wiring.map((w) => {
    if ((w["scope"] ?? "app") !== "app") throw new Error(`${file.id} wires ${w["port"]} per feature (scope: ${w["scope"]}), which the generator does not do yet`);
    const port = required(w["port"])!;
    return { as: w["port"], ...namesOf(port.id) };
  });
  view["features"] = asArray<Obj>(file.data["features"]).map((f) => {
    const feature = required(f["feature"])!;
    const ports = asArray<Obj>(feature.data["requires"]).flatMap((r) => {
      const provider = ws.providerOf(feature, r);
      if (provider?.kind !== "port") return [];
      const wired = wiring.find((w) => asArray<string>(w["consumers"]).includes(f["feature"]) && required(w["port"])?.id === provider.id);
      if (!wired) throw new Error(`${file.id} wires nothing to the port ${r["as"]} of ${feature.id}`);
      return [{ as: r["as"], wired: wired["port"], ...namesOf(provider.id) }];
    });
    return { alias: f["feature"], Alias: pascal(f["feature"]), description: f["description"] ?? "", ir: feature.id, ...namesOf(feature.id), ports };
  });
  const [alias, entry] = String(file.data["entry"]?.["to"] ?? "").split(".");
  const feature = required(alias ?? "");
  const first = asArray<Obj>(feature?.data["navigation"]?.["entries"])[0]?.["id"];
  if (!feature || first !== entry) throw new Error(`${file.id} starts at ${file.data["entry"]?.["to"]}; the generator starts an app only at the first entry of a feature (${first ?? "none"})`);
  view["start"] = asArray<Obj>(view["features"]).find((f) => f["alias"] === alias);
  // The module of a composition sees every module below it.
  view["requires"] = closureOf(ws, file).map((f) => ({ ir: f.id, kind: f.kind, ...namesOf(f.id), isPort: f.kind === "port", version: f.version }));
}

function featureView(ws: Workspace, pack: Pack, file: IrFile, view: Obj): void {
  const screens = asArray<Obj>(view["screens"]);
  const routes = asArray<Obj>(view["navigation"]?.["routes"]);
  for (const screen of screens) {
    const raw = asArray<Obj>(file.data["screens"]).find((s) => s["id"] === screen["id"])!;
    const machine = screen["viewState"] as Obj;
    screen["fields"] = machine["fields"];
    screen["derived"] = machine["derived"] ?? [];
    screen["states"] = machine["states"];
    // An event knows its screen, for a target that names the event after it.
    screen["events"] = asArray<Obj>(machine["events"]).map((e) => ({ ...e, Owner: screen["Id"] }));
    screen["hasParams"] = asArray(screen["params"]).length > 0;
    screen["nodes"] = [...walkNodes(raw["view"]?.["nodes"], [])].map(({ node, lists }) => ({ id: node["id"], Id: pascal(node["id"]), kind: node["kind"], inList: lists.length > 0 }));
    screen["routes"] = routes.filter((r) => r["from"] === screen["id"]);
  }
  for (const route of routes) {
    const to = screens.find((s) => s["id"] === route["to"])!;
    route["isBack"] = route["kind"] === "back";
    route["toCamel"] = to["camel"];
    route["params"] = route["isBack"] ? [] : asArray<Obj>(to["params"]);
    route["hasParams"] = route["params"].length > 0;
    route["arrive"] = route["onArrive"]?.["event"] ?? "";
    route["Arrive"] = pascal(route["arrive"]);
    const token = route["annotations"]?.["profiles"]?.["motion"]?.["transition"] as string | undefined;
    route["motion"] = token ? token.split(".").at(-1)! : "";
  }
  view["routes"] = routes;
  view["entries"] = view["navigation"]?.["entries"] ?? [];
  view["motion"] = asArray<Obj>(file.data["profiles"]).some((p) => p["id"] === "motion") ? tokensOf(ws) : { transitions: [] };

  const strings = file.data["strings"] as Obj | undefined;
  const asset = asArray<Obj>(file.data["assets"]).find((a) => a["id"] === strings?.["catalog"]);
  const catalog = asset ? parseCatalog(readFileSync(join(ws.root, asset["path"]), "utf8")) : undefined;
  const pattern = (pack.manifest["placeholder"] as string | undefined) ?? "{name}";
  const keys: Obj[] = asArray<Obj>(view["strings"]?.["keys"]).map((key) => ({ ...key, args: asArray<string>(key["args"]).map((id) => ({ id })), hasArgs: asArray(key["args"]).length > 0 }));
  const languages =
    catalog && typeof catalog !== "string"
      ? catalog.languages.map((language) => ({
          language,
          isSource: language === strings?.["language"],
          // For a target that names its resource folders by language: nothing for the source language.
          qualifier: language === strings?.["language"] ? "" : `-${language}`,
          rows: keys.map((key) => {
            const text = catalog.texts.get(key["id"])?.[language] ?? "";
            const order = asArray<Obj>(key["args"]).map((a) => a["id"] as string);
            const native = placeholders(text).reduce((t, name) => t.replaceAll(`{${name}}`, pattern.replace("{n}", String(order.indexOf(name) + 1)).replace("{name}", name)), text);
            const xml = native.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\\/g, "\\\\").replace(/'/g, "\\'").replace(/"/g, '\\"').replace(/^([@?])/, "\\$1");
            return { key: key["id"], text: quoted(native), xmlText: xml };
          }),
        }))
      : [];
  view["strings"] = { ...(view["strings"] ?? {}), keys, languages, source: strings?.["language"] ?? "" };
}
