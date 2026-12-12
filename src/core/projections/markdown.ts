import { irHash } from "../ir/link.js";
import { walkNodes } from "../ir/scopes.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile } from "../workspace.js";
import { ladderCount, projectFile } from "./graph.js";
import { toMermaid } from "./mermaid.js";

function cell(value: unknown): string {
  return String(value ?? "").replace(/\|/g, "\\|").replace(/\n/g, " ");
}

function code(value: unknown): string {
  return value === undefined || value === "" ? "" : `\`${String(value)}\``;
}

function table(headers: string[], rows: unknown[][]): string {
  if (rows.length === 0) return "";
  return [`| ${headers.join(" | ")} |`, `| ${headers.map(() => "---").join(" | ")} |`, ...rows.map((r) => `| ${r.map(cell).join(" | ")} |`)].join("\n") + "\n";
}

function origin(element: Obj): string {
  const o = element["origin"] as Obj | undefined;
  if (!o) return "";
  return o["type"] === "inference" ? `inference from ${asArray(o["premises"]).join(", ")}` : `${o["type"]} ${o["ref"]}`;
}

function section(title: string, body: string): string {
  return body.trim() === "" ? "" : `## ${title}\n\n${body.trim()}\n\n`;
}

function elements(list: unknown, extra: [string, (e: Obj) => unknown][] = []): string {
  return table(
    ["ID", "Title", "Description", ...extra.map((e) => e[0]), "Origin"],
    asArray<Obj>(list).map((e) => [code(e["id"]), e["title"], e["description"], ...extra.map((x) => x[1](e)), origin(e)]),
  );
}

function fields(list: unknown): string {
  return asArray<Obj>(list).map((f) => `${f["id"]}: ${f["type"]}`).join(", ");
}

/** A CEL map as `name = expr` pairs. */
function celMap(map: unknown): string {
  return Object.entries((map ?? {}) as Obj).map(([k, v]) => `${k} = ${code(v)}`).join("; ");
}

/** An effect in full: what it runs or follows, with what, and where its results go. The view loses nothing a reader needs (0059 §17). */
function effect(e: Obj): string {
  if (!("run" in e)) return `navigate ${e["navigate"]}`;
  const parts = [`run ${e["run"]}`];
  if (e["with"]) parts.push(`with ${celMap(e["with"])}`);
  if (e["onSuccess"]) parts.push(`on success send ${e["onSuccess"]}`);
  if (e["onFailure"]) parts.push(`on failure send ${e["onFailure"]}`);
  return parts.join(", ");
}

function machine(m: Obj): string {
  let out = table(
    ["State", "Title", "On entry", "Description"],
    asArray<Obj>(m["states"]).map((s) => [code(s["id"]) + (s["terminal"] ? " (terminal)" : ""), s["title"], asArray<Obj>(s["entry"]).map(effect).join("; "), s["description"]]),
  );
  out += "\n" + table(["Event", "Parameters", "Description"], asArray<Obj>(m["events"]).map((e) => [code(e["id"]), fields(e["params"]), e["description"]]));
  out +=
    "\n" +
    table(
      ["Transition", "From", "Event", "Guard", "To", "Assigns", "Effects"],
      asArray<Obj>(m["transitions"]).map((t) => [
        code(t["id"]),
        asArray(Array.isArray(t["from"]) ? t["from"] : [t["from"]]).join(", "),
        t["event"],
        code(t["guard"]),
        t["to"],
        celMap(t["assign"]),
        asArray<Obj>(t["effects"]).map(effect).join("; "),
      ]),
    );
  out += "\n" + table(["Ignored in", "Events", "Why"], asArray<Obj>(m["ignored"]).map((i) => [asArray(i["states"]).join(", "), asArray(i["events"]).join(", "), i["rationale"]]));
  return out;
}

/** The preconditions and postconditions of an operation or a use case. */
function conditions(e: Obj): string {
  return table(
    ["Condition", "When", "Expression", "Description", "Origin"],
    [...asArray<Obj>(e["preconditions"]).map((c) => [code(c["id"]), "before", code(c["expr"]), c["description"], origin(c)]), ...asArray<Obj>(e["postconditions"]).map((c) => [code(c["id"]), "after", code(c["expr"]), c["description"], origin(c)])],
  );
}

/** A scenario in full: where it starts, what the ports answer, and each step. */
function scenario(sc: Obj): string {
  const start = (sc["start"] ?? {}) as Obj;
  const at = start["entry"] ? `entry ${start["entry"]}` : `screen ${start["screen"]}`;
  let out = `### Scenario ${code(sc["id"])}\n\nStarts at ${at}${start["with"] ? ` with ${celMap(start["with"])}` : ""}.\n\n`;
  out += table(
    ["Port call", "Answers", "Expected arguments"],
    asArray<Obj>(sc["ports"]).map((p) => [p["operation"], p["fails"] !== undefined ? `fails ${p["fails"]}` : p["returns"] !== undefined ? `returns ${code(p["returns"])}` : "", asArray(p["expect"]).map(code).join(", ")]),
  );
  out += "\n" + table(
    ["Step", "Does"],
    asArray<Obj>(sc["steps"]).map((st, i) => {
      if (st["send"] !== undefined) return [i + 1, `send ${st["send"]}${st["with"] ? ` with ${celMap(st["with"])}` : ""}`];
      const e = (st["expect"] ?? {}) as Obj;
      const parts = [e["screen"] ? `screen ${e["screen"]}` : "", e["state"] ? `state ${e["state"]}` : "", asArray(e["visible"]).length ? `visible ${asArray(e["visible"]).join(", ")}` : "", asArray(e["hidden"]).length ? `hidden ${asArray(e["hidden"]).join(", ")}` : "", asArray(e["where"]).length ? `where ${asArray(e["where"]).map(code).join(", ")}` : ""];
      return [i + 1, `expect ${parts.filter(Boolean).join("; ")}`];
    }),
  );
  return out;
}

/** The ladder annotations of the file's elements: profiles, marks and asset bindings. */
function annotations(d: Obj): string {
  const rows: unknown[][] = [];
  const visit = (v: unknown) => {
    if (Array.isArray(v)) return v.forEach(visit);
    if (!v || typeof v !== "object") return;
    const o = v as Obj;
    const a = o["annotations"] as Obj | undefined;
    if (a && o["id"]) rows.push([code(o["id"]), a["profiles"] ? code(JSON.stringify(a["profiles"])) : "", a["marks"] ? code(JSON.stringify(a["marks"])) : "", asArray<Obj>(a["assets"]).map((x) => code(JSON.stringify(x))).join(", ")]);
    for (const [k, x] of Object.entries(o)) if (k !== "requires" && k !== "annotations") visit(x);
  };
  visit(d);
  return table(["Element", "Profiles", "Marks", "Assets"], rows);
}

/** What else a view node says: its list, its error, its lines, its severity, what assistive technology is told. */
function nodeAlso(node: Obj): string {
  const out: string[] = [];
  const items = node["items"] as Obj | undefined;
  if (items) out.push(`one per ${items["as"]} in ${code(items["in"])}, keyed by ${code(items["key"])}`);
  const error = node["error"] as Obj | undefined;
  if (error) out.push(`error text ${code(error["text"])} when ${code(error["when"])}`);
  if (node["lines"] !== undefined) out.push(`lines ${node["lines"]}`);
  if (node["severity"] !== undefined) out.push(`severity ${node["severity"]}`);
  const a11y = node["accessibility"] as Obj | undefined;
  if (a11y) {
    const said = [a11y["label"] !== undefined ? `label ${code(a11y["label"])}` : "", a11y["labelArgs"] ? `label args ${celMap(a11y["labelArgs"])}` : "", a11y["hint"] !== undefined ? `hint ${code(a11y["hint"])}` : "", a11y["announce"] ? "announced when shown" : ""].filter(Boolean);
    if (said.length > 0) out.push(`accessibility: ${said.join(", ")}`);
  }
  return out.join("; ");
}

/** The Markdown view of an IR file, for people. Generated on every change and never edited. */
export function toMarkdown(file: IrFile): string {
  const d = file.data;
  let out = `<!-- Generated by sherpa from ${file.path} (${irHash(d)}). Do not edit: change the IR. -->\n\n`;
  out += `# ${d["title"]}\n\n${d["description"]}\n\n`;
  out += table(
    ["Kind", "ID", "Version", "Status", "Risk", "Origin"],
    [[d["kind"], code(d["id"]), d["version"], d["status"], `${d["risk"]["level"]}${asArray(d["risk"]["reasons"]).length ? ` (${asArray(d["risk"]["reasons"]).join(", ")})` : ""}`, origin(d)]],
  );
  out += "\n";

  out += section("Requires", table(["IR", "Version", "As", "Uses"], asArray<Obj>(d["requires"]).map((r) => [code(r["ir"]), r["version"], code(r["as"]), asArray(r["uses"]).join(", ")])));
  out += section("Provides", table(["Element", "Kind"], asArray<Obj>(d["provides"]).map((p) => [code(p["element"]), p["kind"]])));

  const count = ladderCount(file);
  out += section(
    "Ladder",
    table(["L0", "L1", "L2", "L3", "L4"], [[count.L0, count.L1, count.L2, count.L3, count.L4]]) +
      "\n" +
      table(["Element", "Rung", "Decision", "Why the higher rungs failed"], asArray<Obj>(d["ladder"]).map((l) => [code(l["element"]), l["rung"], l["decision"], asArray<Obj>(l["rejected"]).map((r) => `${r["rung"]}: ${r["reason"]}`).join(" ")])),
  );

  const graphs = projectFile(file);
  const diagram = (id: string) => {
    const g = graphs.find((x) => x.id === id);
    return g ? `\`\`\`mermaid\n${toMermaid(g)}\n\`\`\`\n\n` : "";
  };

  if (d["types"]) {
    let body = file.kind === "domain" ? diagram(`${file.id}/classes`) : "";
    for (const type of asArray<Obj>(d["types"])) {
      body += `### ${type["title"]} (${code(type["id"])}, ${type["kind"]})\n\n${type["description"]} Origin: ${origin(type)}.\n\n`;
      body += table(["Field", "Type", "Description", "Origin"], asArray<Obj>(type["fields"]).map((f) => [code(f["id"]) + (type["identity"] === f["id"] ? " (identity)" : ""), code(f["type"]), f["description"], origin(f)]));
      body += table(["Value", "Description"], asArray<Obj>(type["values"]).map((v) => [code(v["id"]), v["description"]]));
      const invariants = table(["Invariant", "Expression", "Description", "Origin"], asArray<Obj>(type["invariants"]).map((v) => [code(v["id"]), code(v["expr"]), v["description"], origin(v)]));
      body += invariants ? `\n${invariants}` : "";
      body += "\n";
    }
    out += section("Types", body);
  }

  for (const m of asArray<Obj>(d["stateMachines"])) {
    out += section(`State machine: ${m["title"]}`, `${m["description"]} Subject: ${code(`${m["subject"]["type"]}.${m["subject"]["field"]}`)}. Origin: ${origin(m)}.\n\n${diagram(`${file.id}/machine/${m["id"]}`)}${machine(m)}`);
  }

  if (file.kind === "port") {
    out += section("Contract", `Owner: ${d["owner"]}. Approval requested in ${d["approval"]["request"]}.\n\n${diagram(`${file.id}/contract`)}` + table(["Target", "Module"], Object.entries(d["implementations"] as Obj).map(([t, i]) => [t, code((i as Obj)["module"])])));
    let ops = "";
    for (const op of asArray<Obj>(d["operations"])) {
      ops += `### ${op["title"]} (${code(op["id"])})\n\n${op["description"]} Origin: ${origin(op)}.\n\n`;
      ops += table(["Input", "Output", "Errors", "Timing", "Threading"], [[fields(op["input"]), code(op["output"]), asArray(op["errors"]).join(", "), `${op["timing"]["mode"]}, ${op["timing"]["timeoutMs"]} ms`, op["threading"] ? `call ${op["threading"]["call"]}, completion ${op["threading"]["completion"]}` : ""]]);
      ops += "\n" + conditions(op);
      ops += "\n";
    }
    out += section("Operations", ops);
    out += section(`States: ${d["stateMachine"]["title"]}`, `${d["stateMachine"]["description"] ?? ""} Origin: ${origin(d["stateMachine"])}.\n\n${diagram(`${file.id}/machine`)}${machine(d["stateMachine"])}`);
  }

  if (file.kind !== "feature") out += section("Errors", elements(d["errors"], [["Fields", (e) => fields(e["fields"])]]));

  if (file.kind === "feature") {
    let body = "";
    for (const u of asArray<Obj>(d["useCases"])) {
      body += `### ${u["title"]} (${code(u["id"])})\n\n${u["description"]} Origin: ${origin(u)}.\n\n`;
      body += table(["Input", "Output", "Errors"], [[fields(u["input"]), code(u["output"]), asArray(u["errors"]).join(", ")]]);
      body += "\n" + diagram(`${file.id}/flow/${u["id"]}`);
      body += table(
        ["Step", "Does", "Description", "Origin"],
        asArray<Obj>(u["steps"]).map((s) => {
          const does = s["check"]
            ? `check ${s["check"]["expr"] !== undefined ? code(s["check"]["expr"]) : `${code(s["check"]["value"])} is a valid ${s["check"]["type"]}`} else ${s["check"]["else"]}`
            : s["let"]
              ? `let ${s["let"]["name"]}: ${s["let"]["type"]} = ${code(s["let"]["value"])}`
              : s["call"]
                ? `call ${s["call"]["operation"]}${s["call"]["with"] ? ` with ${celMap(s["call"]["with"])}` : ""}${s["call"]["as"] ? ` as ${s["call"]["as"]}` : ""}${Object.keys((s["call"]["errors"] ?? {}) as Obj).length > 0 ? `; its errors become ${Object.entries(s["call"]["errors"] as Obj).map(([from, to]) => `${from} → ${to}`).join(", ")}` : ""}`
                : s["apply"]
                  ? `apply ${s["apply"]["event"]} of ${s["apply"]["machine"]} to ${code(s["apply"]["to"])} as ${s["apply"]["as"]}, else ${s["apply"]["else"]}`
                  : `return ${code(s["return"])}`;
          return [code(s["id"]), does, s["description"], origin(s)];
        }),
      );
      body += "\n" + conditions(u);
      body += "\n";
    }
    out += section("Use cases", body);
    out += section("Errors", elements(d["errors"], [["Fields", (e) => fields(e["fields"])], ["Handling", (e) => e["handling"]], ["Outcome", (e) => `${e["outcome"]["surface"]}: text ${code(e["outcome"]["message"])}`]]));
    const nav = (d["navigation"] ?? {}) as Obj;
    out += section(
      "Navigation",
      diagram(`${file.id}/navigation`) +
        elements(nav["entries"], [["Screen", (e) => e["screen"]], ["Parameters", (e) => fields(e["params"])]]) +
        "\n" +
        elements(nav["routes"], [
          ["From", (r) => r["from"]],
          ["To", (r) => r["to"]],
          ["Kind", (r) => r["kind"]],
          ["Parameters", (r) => celMap(r["params"])],
          ["On arrival", (r) => (r["onArrive"] ? `send ${r["onArrive"]["event"]}${r["onArrive"]["with"] ? ` with ${celMap(r["onArrive"]["with"])}` : ""} to the screen shown again` : "")],
        ]) +
        "\n" +
        elements(nav["exits"], [["From", (x) => x["from"]], ["Parameters", (x) => fields(x["params"])]]),
    );
    for (const s of asArray<Obj>(d["screens"])) {
      let sb = `${s["description"]} Origin: ${origin(s)}. Parameters: ${fields(s["params"]) || "none"}.${s["view"]?.["title"] ? ` Title shown: ${code(s["view"]["title"])}.` : ""}\n\n`;
      sb += table(["Field", "Type", "Initial", "Description"], asArray<Obj>(s["viewState"]["fields"]).map((f) => [code(f["id"]), code(f["type"]), code(f["initial"]), f["description"]]));
      sb += "\n" + table(["Derived", "Type", "Expression", "Description"], asArray<Obj>(s["viewState"]["derived"]).map((f) => [code(f["id"]), code(f["type"]), code(f["expr"]), f["description"]]));
      sb += "\n" + diagram(`${file.id}/screen/${s["id"]}`) + machine(s["viewState"]);
      sb += "\n### View\n\n" + table(
        ["Node", "Kind", "Text", "Visible when", "Enabled when", "Sends", "Also", "Description"],
        [...walkNodes(s["view"]["nodes"], [])].map(({ node, path }) => [
          `${"· ".repeat((path.length - 1) / 2)}${code(node["id"])}`,
          node["kind"] + (node["role"] ? ` (${node["role"]})` : ""),
          [node["text"] !== undefined ? `text ${code(node["text"])}` : "", node["value"] !== undefined ? `value ${code(node["value"])}` : "", node["args"] ? `args ${celMap(node["args"])}` : ""].filter(Boolean).join(", "),
          code(node["visibleWhen"]),
          code(node["enabledWhen"]),
          node["send"] ? `${node["send"]["event"]}${node["send"]["with"] ? ` with ${celMap(node["send"]["with"])}` : ""}` : "",
          nodeAlso(node),
          node["description"],
        ]),
      );
      out += section(`Screen: ${s["title"]} (${code(s["id"])})`, sb);
    }
    out += section("Texts", `Source language ${code(d["strings"]["language"])}, catalog ${code(d["strings"]["catalog"])}.\n\n` + table(["Key", "Placeholders", "Where"], asArray<Obj>(d["strings"]["keys"]).map((k) => [code(k["id"]), asArray(k["args"]).join(", "), k["description"]])));
    out += section("Scenarios", elements(d["scenarios"], [["Covers", (s) => asArray(s["covers"]).join(", ")]]) + "\n" + asArray<Obj>(d["scenarios"]).map(scenario).join("\n"));
    out += section("Non-functional requirements", elements(d["nonFunctional"], [["Criterion", (n) => `${n["criterion"]["metric"]} ${n["criterion"]["operator"]} ${n["criterion"]["value"]} ${n["criterion"]["unit"]}`]]));
    out += section("Discretion", elements(d["discretion"], [["Scope", (z) => asArray(z["scope"]).join(", ")], ["Bounds", (z) => asArray(z["bounds"]).join("; ")]]));
  }

  if (file.kind === "composition") {
    out += section("App", `${d["app"]["name"]}, targets ${asArray(d["app"]["targets"]).join(", ")}. Starts at ${code(d["entry"]["to"])}.\n\n${diagram(`${file.id}/wiring`)}`);
    out += section("Features", elements(d["features"], [["Feature", (f) => f["feature"]]]));
    out += section("Wiring", elements(d["wiring"], [["Port", (w) => w["port"]], ["Consumers", (w) => asArray(w["consumers"]).join(", ")], ["Scope", (w) => w["scope"]]]));
    out += section("Navigation between features", elements(d["navigation"], [["From", (n) => n["from"]], ["To", (n) => n["to"]]]));
  }

  out += section("Profiles", table(["Profile", "Version"], asArray<Obj>(d["profiles"]).map((p) => [code(p["id"]), code(p["version"])])));
  out += section("Annotations", annotations(d));
  out += section("Assets", table(["ID", "Path", "Format", "Hash", "Origin"], asArray<Obj>(d["assets"]).map((a) => [code(a["id"]), code(a["path"]), `${a["format"]} ${a["formatVersion"]}`, code(a["hash"]), origin(a)])));
  out += section("Assumptions", table(["ID", "Statement", "Approval"], asArray<Obj>(d["assumptions"]).map((a) => [code(a["id"]), a["statement"], a["approval"] ?? "open"])));
  out += section("Citations", table(["ID", "URL", "Version", "Retrieved", "Excerpt"], asArray<Obj>(d["citations"]).map((c) => [code(c["id"]), c["url"], c["version"], c["retrieved"], c["excerpt"]])));
  return out.trimEnd() + "\n";
}
