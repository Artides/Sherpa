import type { Graph, GraphEdge, GraphNode } from "./graph.js";

function safe(id: string): string {
  return id.replace(/[^A-Za-z0-9_]/g, "_");
}

function quote(text: string): string {
  return text.replace(/"/g, "'").replace(/[<>]/g, (c) => (c === "<" ? "‹" : "›"));
}

function label(item: GraphNode | GraphEdge): string {
  const badges = item.badges && item.badges.length > 0 ? ` «${item.badges.join(", ")}»` : "";
  return quote(`${item.label}${badges}`);
}

function stateDiagram(graph: Graph): string {
  const lines = ["stateDiagram-v2"];
  for (const node of graph.nodes) {
    if (node.kind === "start") continue;
    lines.push(`  ${safe(node.id)}: ${label(node).replace(/:/g, " -")}`);
  }
  for (const edge of graph.edges) {
    const from = edge.kind === "initial" ? "[*]" : safe(edge.from);
    lines.push(`  ${from} --> ${safe(edge.to)}: ${label(edge).replace(/:/g, " -")}`);
  }
  for (const node of graph.nodes) if (node.kind === "terminal") lines.push(`  ${safe(node.id)} --> [*]: final`);
  return lines.join("\n");
}

function classDiagram(graph: Graph): string {
  const lines = ["classDiagram"];
  for (const node of graph.nodes) {
    lines.push(`  class ${safe(node.id)}["${label(node)}"] {`);
    lines.push(`    <<${node.kind}>>`);
    for (const port of node.ports ?? []) lines.push(`    ${quote(port).replace(/[{}]/g, "")}`);
    lines.push("  }");
  }
  for (const edge of graph.edges) lines.push(`  ${safe(edge.from)} --> ${safe(edge.to)} : ${label(edge)}`);
  return lines.join("\n");
}

const SHAPES: Record<string, [string, string]> = {
  start: ["((", "))"],
  end: ["((", "))"],
  entry: ["([", "])"],
  exit: ["([", "])"],
  error: ["{{", "}}"],
  check: ["{", "}"],
  port: ["[[", "]]"],
};

function flowchart(graph: Graph): string {
  const lines = [graph.diagram === "flow" ? "flowchart TD" : "flowchart LR"];
  for (const node of graph.nodes) {
    const [open, close] = SHAPES[node.kind] ?? ["[", "]"];
    lines.push(`  ${safe(node.id)}${open}"${label(node)}"${close}`);
  }
  for (const edge of graph.edges) lines.push(`  ${safe(edge.from)} -->|"${label(edge)}"| ${safe(edge.to)}`);
  return lines.join("\n");
}

/** The Mermaid text of a projection. */
export function toMermaid(graph: Graph): string {
  switch (graph.diagram) {
    case "statechart":
      return stateDiagram(graph);
    case "classes":
    case "contract":
      return classDiagram(graph);
    default:
      return flowchart(graph);
  }
}
