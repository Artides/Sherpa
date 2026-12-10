import { statesOf } from "../ir/scopes.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";

export type DiagramKind = "classes" | "statechart" | "navigation" | "flow" | "contract" | "wiring" | "dependencies";

export interface GraphNode {
  id: string;
  label: string;
  kind: string;
  /** Ports of a node: the fields of a type, the operations of a port. */
  ports?: string[];
  badges?: string[];
}

export interface GraphEdge {
  from: string;
  to: string;
  label: string;
  kind: string;
  badges?: string[];
}

/** A projection of an IR: a typed graph that a person can read as a diagram. */
export interface Graph {
  id: string;
  title: string;
  diagram: DiagramKind;
  nodes: GraphNode[];
  edges: GraphEdge[];
}

const START = "__start";

function badgesOf(element: Obj): string[] {
  const annotations = (element["annotations"] ?? {}) as Obj;
  return [
    ...Object.keys((annotations["profiles"] ?? {}) as Obj),
    ...Object.keys((annotations["marks"] ?? {}) as Obj).map((t) => `mark:${t}`),
    ...asArray<Obj>(annotations["assets"]).map((a) => `asset:${a["asset"]}`),
  ];
}

function withBadges<T extends object>(item: T, element: Obj): T {
  const badges = badgesOf(element);
  return badges.length > 0 ? { ...item, badges } : item;
}

function statechart(id: string, title: string, machine: Obj): Graph {
  const nodes: GraphNode[] = [{ id: START, label: "start", kind: "start" }];
  for (const state of asArray<Obj>(machine["states"])) {
    nodes.push(withBadges({ id: state["id"], label: state["title"], kind: state["terminal"] ? "terminal" : "state" }, state));
  }
  const edges: GraphEdge[] = [{ from: START, to: machine["initial"], label: "initial", kind: "initial" }];
  for (const t of asArray<Obj>(machine["transitions"])) {
    for (const from of statesOf(t)) {
      const label = t["guard"] !== undefined ? `${t["event"]} [${t["guard"]}]` : t["event"];
      edges.push(withBadges({ from, to: t["to"], label, kind: "transition" }, t));
    }
  }
  return { id, title, diagram: "statechart", nodes, edges };
}

function domainGraphs(file: IrFile): Graph[] {
  const d = file.data;
  const types = asArray<Obj>(d["types"]);
  const nodes: GraphNode[] = [{ id: file.id, label: d["title"], kind: "domain" }];
  const edges: GraphEdge[] = [];
  for (const type of types) {
    const ports = type["kind"] === "enum" ? asArray<Obj>(type["values"]).map((v) => v["id"] as string) : asArray<Obj>(type["fields"]).map((f) => `${f["id"]}: ${f["type"]}`);
    nodes.push(withBadges({ id: type["id"], label: type["title"], kind: type["kind"], ports }, type));
    edges.push({ from: file.id, to: type["id"], label: "defines", kind: "defines" });
    for (const field of asArray<Obj>(type["fields"])) {
      const target = types.find((t) => new RegExp(`(^|<|, )${t["id"]}(>|,|$)`).test(field["type"]));
      if (target) edges.push({ from: type["id"], to: target["id"], label: field["id"], kind: "field" });
    }
  }
  for (const error of asArray<Obj>(d["errors"])) {
    nodes.push({ id: error["id"], label: error["title"], kind: "error", ports: asArray<Obj>(error["fields"]).map((f) => `${f["id"]}: ${f["type"]}`) });
    edges.push({ from: file.id, to: error["id"], label: "defines", kind: "defines" });
  }
  for (const event of asArray<Obj>(d["events"])) {
    nodes.push({ id: event["id"], label: event["title"], kind: "event" });
    edges.push({ from: file.id, to: event["id"], label: "defines", kind: "defines" });
  }
  return [
    { id: `${file.id}/classes`, title: `${d["title"]}: types`, diagram: "classes", nodes, edges },
    ...asArray<Obj>(d["stateMachines"]).map((m) => statechart(`${file.id}/machine/${m["id"]}`, m["title"], m)),
  ];
}

function featureGraphs(file: IrFile): Graph[] {
  const d = file.data;
  const navigation = d["navigation"] as Obj;
  const nav: Graph = { id: `${file.id}/navigation`, title: `${d["title"]}: navigation`, diagram: "navigation", nodes: [], edges: [] };
  for (const screen of asArray<Obj>(d["screens"])) nav.nodes.push(withBadges({ id: screen["id"], label: screen["title"], kind: "screen" }, screen));
  for (const entry of asArray<Obj>(navigation["entries"])) {
    nav.nodes.push({ id: `entry:${entry["id"]}`, label: entry["title"], kind: "entry" });
    nav.edges.push({ from: `entry:${entry["id"]}`, to: entry["screen"], label: "opens", kind: "entry" });
  }
  for (const route of asArray<Obj>(navigation["routes"])) {
    nav.edges.push(withBadges({ from: route["from"], to: route["to"], label: `${route["id"]} (${route["kind"]})`, kind: route["kind"] }, route));
  }
  for (const exit of asArray<Obj>(navigation["exits"])) {
    nav.nodes.push({ id: `exit:${exit["id"]}`, label: exit["title"], kind: "exit" });
    nav.edges.push({ from: exit["from"], to: `exit:${exit["id"]}`, label: "leaves", kind: "exit" });
  }

  const flows = asArray<Obj>(d["useCases"]).map((useCase): Graph => {
    const g: Graph = { id: `${file.id}/flow/${useCase["id"]}`, title: `${useCase["title"]}: flow`, diagram: "flow", nodes: [{ id: START, label: "start", kind: "start" }], edges: [] };
    const steps = asArray<Obj>(useCase["steps"]);
    const fail = (from: string, error: string, label: string) => {
      const id = `error:${error}`;
      if (!g.nodes.some((n) => n.id === id)) g.nodes.push({ id, label: error, kind: "error" });
      g.edges.push({ from, to: id, label, kind: "failure" });
    };
    steps.forEach((step, i) => {
      const kind = ["check", "let", "call", "apply", "return"].find((k) => step[k] !== undefined) ?? "step";
      g.nodes.push(withBadges({ id: step["id"], label: step["title"], kind }, step));
      g.edges.push({ from: i === 0 ? START : steps[i - 1]!["id"], to: step["id"], label: i === 0 ? "begins" : "then", kind: "next" });
      if (step["check"]) fail(step["id"], step["check"]["else"], "otherwise");
      if (step["apply"]) fail(step["id"], step["apply"]["else"], "ignored");
      for (const [portError, featureError] of Object.entries((step["call"]?.["errors"] ?? {}) as Obj)) fail(step["id"], featureError as string, portError);
      if (step["return"] !== undefined) {
        g.nodes.push({ id: "__end", label: "result", kind: "end" });
        g.edges.push({ from: step["id"], to: "__end", label: "returns", kind: "result" });
      }
    });
    return g;
  });

  const charts = asArray<Obj>(d["screens"]).map((s) => statechart(`${file.id}/screen/${s["id"]}`, `${s["title"]}: view-state`, s["viewState"]));
  return [nav, ...charts, ...flows];
}

function portGraphs(file: IrFile): Graph[] {
  const d = file.data;
  const card: Graph = { id: `${file.id}/contract`, title: `${d["title"]}: contract`, diagram: "contract", nodes: [{ id: file.id, label: d["title"], kind: "port", badges: ["L4"] }], edges: [] };
  for (const op of asArray<Obj>(d["operations"])) {
    const signature = `${op["id"]}(${asArray<Obj>(op["input"]).map((f) => `${f["id"]}: ${f["type"]}`).join(", ")}) ${op["output"]}`;
    card.nodes.push(withBadges({ id: op["id"], label: op["title"], kind: "operation", ports: [signature] }, op));
    card.edges.push({ from: file.id, to: op["id"], label: "operation", kind: "operation" });
    for (const error of asArray<string>(op["errors"])) card.edges.push({ from: op["id"], to: `error:${error}`, label: "may fail with", kind: "failure" });
  }
  for (const error of asArray<Obj>(d["errors"])) {
    card.nodes.push({ id: `error:${error["id"]}`, label: error["title"], kind: "error" });
    card.edges.push({ from: file.id, to: `error:${error["id"]}`, label: "error", kind: "defines" });
  }
  for (const event of asArray<Obj>(d["events"])) {
    card.nodes.push({ id: `event:${event["id"]}`, label: event["title"], kind: "event" });
    card.edges.push({ from: file.id, to: `event:${event["id"]}`, label: "event", kind: "defines" });
  }
  return [card, statechart(`${file.id}/machine`, `${d["title"]}: states`, d["stateMachine"])];
}

function compositionGraphs(file: IrFile): Graph[] {
  const d = file.data;
  const g: Graph = { id: `${file.id}/wiring`, title: `${d["title"]}: wiring`, diagram: "wiring", nodes: [{ id: "app", label: d["app"]["name"], kind: "app" }], edges: [] };
  for (const feature of asArray<Obj>(d["features"])) g.nodes.push({ id: feature["feature"], label: feature["title"], kind: "feature" });
  const entry = d["entry"] as Obj;
  g.edges.push({ from: "app", to: String(entry["to"]).split(".")[0]!, label: `starts at ${entry["to"]}`, kind: "entry" });
  for (const feature of asArray<Obj>(d["features"])) {
    if (!g.edges.some((e) => e.to === feature["feature"])) g.edges.push({ from: "app", to: feature["feature"], label: "contains", kind: "contains" });
  }
  for (const wire of asArray<Obj>(d["wiring"])) {
    const id = `port:${wire["port"]}`;
    if (!g.nodes.some((n) => n.id === id)) g.nodes.push({ id, label: wire["title"], kind: "port", badges: ["L4"] });
    for (const consumer of asArray<string>(wire["consumers"])) g.edges.push({ from: id, to: consumer, label: `given to (${wire["scope"]})`, kind: "wiring" });
  }
  for (const link of asArray<Obj>(d["navigation"])) {
    g.edges.push({ from: String(link["from"]).split(".")[0]!, to: String(link["to"]).split(".")[0]!, label: `${link["from"]} to ${link["to"]}`, kind: "navigation" });
  }
  return [g];
}

/** The fixed projections of one IR file. */
export function projectFile(file: IrFile): Graph[] {
  switch (file.kind) {
    case "domain":
      return domainGraphs(file);
    case "feature":
      return featureGraphs(file);
    case "port":
      return portGraphs(file);
    case "composition":
      return compositionGraphs(file);
  }
}

/** The dependency graph of the project, from `requires`. */
export function projectDependencies(ws: Workspace): Graph {
  const g: Graph = { id: "dependencies", title: "Dependencies", diagram: "dependencies", nodes: [], edges: [] };
  for (const file of ws.files) {
    const ladder = asArray<Obj>(file.data["ladder"]).map((l) => l["rung"] as string);
    const badges = [...new Set([...(file.kind === "port" ? ["L4"] : []), ...asArray<Obj>(file.data["profiles"]).map((p) => p["id"] as string), ...ladder.filter((r) => r === "L2" || r === "L3")])];
    g.nodes.push({ id: file.id, label: `${file.data["title"]} (${file.kind} ${file.version})`, kind: file.kind, ...(badges.length > 0 ? { badges } : {}) });
    for (const requirement of asArray<Obj>(file.data["requires"])) {
      g.edges.push({ from: file.id, to: requirement["ir"], label: `requires ${requirement["version"]} as ${requirement["as"]}`, kind: "requires" });
    }
  }
  return g;
}

/** What makes a graph unreadable: a node no edge touches, an edge without a label, an edge to nowhere. */
export function graphProblems(graph: Graph): string[] {
  const problems: string[] = [];
  const ids = new Set(graph.nodes.map((n) => n.id));
  if (ids.size !== graph.nodes.length) problems.push(`${graph.id}: two nodes have the same ID`);
  for (const edge of graph.edges) {
    if (!ids.has(edge.from) || !ids.has(edge.to)) problems.push(`${graph.id}: the edge ${edge.from} -> ${edge.to} has an end that is not a node`);
    if (edge.label.trim() === "") problems.push(`${graph.id}: the edge ${edge.from} -> ${edge.to} has no label`);
  }
  for (const node of graph.nodes) {
    const touched = graph.edges.some((e) => e.from === node.id || e.to === node.id);
    if (!touched && graph.nodes.length > 1) problems.push(`${graph.id}: the node ${node.id} is an orphan`);
    if (node.label.trim() === "") problems.push(`${graph.id}: the node ${node.id} has no label`);
  }
  return problems;
}

/** How many elements of a file sit on each rung of the ladder. */
export function ladderCount(file: IrFile): Record<"L0" | "L1" | "L2" | "L3" | "L4", number> {
  const count = { L0: 0, L1: 0, L2: 0, L3: 0, L4: 0 };
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) return value.forEach(visit);
    if (value === null || typeof value !== "object") return;
    const record = value as Obj;
    if (typeof record["id"] === "string" && typeof record["title"] === "string") {
      const a = (record["annotations"] ?? {}) as Obj;
      if (a["marks"]) count.L3++;
      else if (a["assets"]) count.L2++;
      else if (a["profiles"]) count.L1++;
      else count.L0++;
    }
    for (const [key, item] of Object.entries(record)) if (key !== "requires" && key !== "annotations") visit(item);
  };
  if (file.kind === "port") count.L4 = 1 + asArray(file.data["operations"]).length;
  else visit({ ...file.data, id: undefined });
  return count;
}
