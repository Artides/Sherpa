import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
import { parseCatalog, placeholders } from "../assets/csv.js";
import { tokenIndex } from "../assets/tokens.js";
import { Cel, type Scope } from "../cel/cel.js";
import type { Diagnostic, Severity } from "../diagnostics.js";
import { runScenarios } from "../interpreter/run.js";
import { qualify } from "../interpreter/run.js";
import { asArray, sha256, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { irHash, linkFile, providedKind } from "./link.js";
import { eventOf, fieldScope, isIgnored, screenScope, splitRef, statesOf, subjectName, walkNodes } from "./scopes.js";
import { checkProvenance } from "./provenance.js";
import { parseType, type TypeExpr } from "./types.js";
import { checkVersion } from "./version.js";
import { defaultProblems } from "../interpreter/defaults.js";
import { deliveryChoiceProblems } from "../app.js";

type Path = (string | number)[];

/** Names of platform APIs that no L0 element may contain. Each pack adds its own through `names`. */
const PLATFORM_NAMES = [
  "SwiftUI", "UIKit", "UIView\\w*", "NSObject", "UserDefaults", "CoreData", "SwiftData", "URLSession", "Combine", "NavigationStack",
  "Jetpack", "Compose", "Activity", "Fragment", "ViewModel", "SharedPreferences", "DataStore", "Room", "Retrofit", "LiveData", "Kotlin", "Swift",
  "iOS", "Android", "Xcode", "Gradle",
];

const DEFAULT_CONTEXT_TOKENS = 40000;

const ELEMENT_KIND: Record<string, string> = {
  types: "type", fields: "field", stateMachines: "stateMachine", stateMachine: "stateMachine", states: "state", transitions: "transition",
  useCases: "useCase", steps: "step", screens: "screen", nodes: "node", children: "node", routes: "route", entries: "entry", exits: "exit",
  operations: "operation", wiring: "wiring",
};

class Check {
  readonly out: Diagnostic[] = [];
  readonly cel: Cel;
  /** The elements of required IRs this file refers to, by alias. */
  readonly used = new Map<string, Set<string>>();

  constructor(
    readonly ws: Workspace,
    readonly file: IrFile,
  ) {
    this.cel = new Cel(ws.resolver(file));
  }

  get data(): Obj {
    return this.file.data;
  }

  add(path: Path, rule: string, message: string, severity: Severity = "error"): void {
    this.out.push(this.file.source.finding(path, rule, message, severity));
  }

  use(alias: string | undefined, name: string): void {
    if (!alias) return;
    let set = this.used.get(alias);
    if (!set) this.used.set(alias, (set = new Set()));
    set.add(name);
  }

  /** A type reference names types that exist. */
  type(path: Path, ref: unknown): void {
    if (typeof ref !== "string") return;
    const parsed = parseType(ref);
    if (!parsed) return this.add(path, "type/syntax", `${ref} is not a type`);
    const visit = (type: TypeExpr): void => {
      if (type.kind === "list") visit(type.item);
      else if (type.kind === "map") {
        visit(type.key);
        visit(type.value);
      } else if (type.kind === "named") {
        this.use(type.alias, type.name);
        if (!this.ws.resolver(this.file)(type)) this.add(path, "type/unknown", `there is no type ${ref}`);
      }
    };
    visit(parsed);
  }

  /** A CEL expression type-checks and, when a type is expected, has it. */
  expr(path: Path, expr: unknown, scope: Scope, expected?: string): void {
    if (typeof expr !== "string") return;
    const problem = expected ? this.cel.expects(expr, scope, expected) : (() => {
      const result = this.cel.check(expr, scope);
      return result.ok ? undefined : result.message;
    })();
    if (problem) this.add(path, "cel/type", `${expr}: ${problem}`);
  }

  /** Named expressions give exactly the names declared, each of its type. */
  args(path: Path, map: unknown, scope: Scope, declared: unknown, what: string): void {
    const given = (map ?? {}) as Obj;
    const fields = asArray<Obj>(declared);
    for (const field of fields) {
      if (!(field["id"] in given)) this.add(path, "args/missing", `${what} lacks ${field["id"]}`);
      else this.expr([...path, field["id"]], given[field["id"]], scope, field["type"]);
    }
    for (const name of Object.keys(given)) {
      if (!fields.some((f) => f["id"] === name)) this.add([...path, name], "args/unknown", `${what} has no ${name}`);
    }
  }

  fields(path: Path, fields: unknown): void {
    asArray<Obj>(fields).forEach((field, i) => this.type([...path, i, "type"], field["type"]));
  }

  constraints(path: Path, list: unknown, scope: Scope): void {
    asArray<Obj>(list).forEach((c, i) => this.expr([...path, i, "expr"], c["expr"], scope, "bool"));
  }
}

function ids(list: unknown): string[] {
  return asArray<Obj>(list).map((e) => e["id"] as string);
}

// ---------------------------------------------------------------------------------------------
// State machines

function checkMachine(c: Check, machine: Obj, path: Path, options: { pure: boolean; scope?: Scope }): void {
  const states = ids(machine["states"]);
  const events = ids(machine["events"]);
  const transitions = asArray<Obj>(machine["transitions"]);
  const terminal = new Set(asArray<Obj>(machine["states"]).filter((s) => s["terminal"] === true).map((s) => s["id"] as string));

  if (!states.includes(machine["initial"])) c.add([...path, "initial"], "machine/unknown-state", `the initial state ${machine["initial"]} is not a state`);

  transitions.forEach((t, i) => {
    const at = [...path, "transitions", i];
    for (const from of statesOf(t)) {
      if (!states.includes(from)) c.add([...at, "from"], "machine/unknown-state", `${t["id"]} leaves ${from}, which is not a state`);
      if (terminal.has(from)) c.add([...at, "from"], "machine/terminal", `${t["id"]} leaves the terminal state ${from}`);
    }
    if (!states.includes(t["to"])) c.add([...at, "to"], "machine/unknown-state", `${t["id"]} goes to ${t["to"]}, which is not a state`);
    if (!events.includes(t["event"])) c.add([...at, "event"], "machine/unknown-event", `${t["id"]} is for ${t["event"]}, which is not an event`);
    if (options.pure && (t["assign"] || t["effects"])) c.add(at, "machine/pure", `${t["id"]} assigns or has effects; only the machine of a screen may`);
  });
  asArray<Obj>(machine["states"]).forEach((s, i) => {
    if (options.pure && s["entry"]) c.add([...path, "states", i, "entry"], "machine/pure", `${s["id"]} has entry effects; only the machine of a screen may`);
  });
  asArray<Obj>(machine["ignored"]).forEach((ignored, i) => {
    asArray<string>(ignored["states"]).forEach((s, j) => {
      if (!states.includes(s)) c.add([...path, "ignored", i, "states", j], "machine/unknown-state", `${s} is not a state`);
    });
    asArray<string>(ignored["events"]).forEach((e, j) => {
      if (!events.includes(e)) c.add([...path, "ignored", i, "events", j], "machine/unknown-event", `${e} is not an event`);
    });
  });

  // Totality: every pair of non-terminal state and event is handled or explicitly ignored, never both.
  for (const state of states) {
    if (terminal.has(state)) continue;
    for (const event of events) {
      const group = transitions.filter((t) => t["event"] === event && statesOf(t).includes(state));
      const ignored = isIgnored(machine, state, event);
      if (group.length === 0 && !ignored) {
        c.add(path, "machine/total", `${machine["id"] ?? "the machine"} neither handles nor ignores ${event} in the state ${state}`);
      } else if (group.length > 0 && ignored) {
        c.add(path, "machine/total", `${machine["id"] ?? "the machine"} both handles and ignores ${event} in the state ${state}`);
      }
      group.forEach((t, i) => {
        const last = i === group.length - 1;
        const at = [...path, "transitions", transitions.indexOf(t)];
        if (last && t["guard"] !== undefined) c.add(at, "machine/guard-group", `${t["id"]} is the last transition for ${event} in ${state} and has a guard: when it does not hold nothing is defined`);
        if (!last && t["guard"] === undefined) c.add(at, "machine/guard-group", `${t["id"]} has no guard, so the transitions after it for ${event} in ${state} never apply`);
      });
    }
  }

  // Every state can be reached from the initial one.
  const reached = new Set<string>([machine["initial"]]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const t of transitions) {
      if (statesOf(t).some((s) => reached.has(s)) && !reached.has(t["to"])) {
        reached.add(t["to"]);
        grew = true;
      }
    }
  }
  states.forEach((s, i) => {
    if (!reached.has(s)) c.add([...path, "states", i], "machine/unreachable", `no transition leads to the state ${s}`);
  });
  events.forEach((e, i) => {
    if (!transitions.some((t) => t["event"] === e)) c.add([...path, "events", i], "machine/unused-event", `no transition is for the event ${e}`);
  });
  asArray<Obj>(machine["events"]).forEach((event, i) => c.fields([...path, "events", i, "params"], event["params"]));
}

// ---------------------------------------------------------------------------------------------
// Kinds

function checkTypes(c: Check): void {
  asArray<Obj>(c.data["types"]).forEach((type, i) => {
    const at: Path = ["types", i];
    c.fields([...at, "fields"], type["fields"]);
    if (type["kind"] === "entity" && !ids(type["fields"]).includes(type["identity"])) {
      c.add([...at, "identity"], "ref/unresolved", `the identity ${type["identity"]} is not a field of ${type["id"]}`);
    }
    c.constraints([...at, "invariants"], type["invariants"], { [subjectName(type["id"])]: type["id"] });
  });
  asArray<Obj>(c.data["errors"]).forEach((error, i) => c.fields(["errors", i, "fields"], error["fields"]));
}

function checkDomain(c: Check): void {
  checkTypes(c);
  asArray<Obj>(c.data["events"]).forEach((event, i) => c.fields(["events", i, "fields"], event["fields"]));
  asArray<Obj>(c.data["stateMachines"]).forEach((machine, i) => {
    const at: Path = ["stateMachines", i];
    const subject = machine["subject"] as Obj;
    const type = asArray<Obj>(c.data["types"]).find((t) => t["id"] === subject["type"]);
    const field = asArray<Obj>(type?.["fields"]).find((f) => f["id"] === subject["field"]);
    const values = asArray<Obj>(c.data["types"]).find((t) => t["id"] === field?.["type"] && t["kind"] === "enum");
    if (!type || !field) c.add([...at, "subject"], "ref/unresolved", `${subject["type"]}.${subject["field"]} does not exist`);
    else if (!values) c.add([...at, "subject"], "machine/subject", `${subject["type"]}.${subject["field"]} is not of an enum type`);
    else if (ids(values["values"]).slice().sort().join() !== ids(machine["states"]).slice().sort().join()) {
      c.add([...at, "states"], "machine/subject", `the states of ${machine["id"]} are not the values of ${values["id"]}`);
    }
    checkMachine(c, machine, at, { pure: true });
    const scope = { [subjectName(subject["type"])]: subject["type"] };
    asArray<Obj>(machine["transitions"]).forEach((t, j) => c.expr([...at, "transitions", j, "guard"], t["guard"], scope, "bool"));
  });
}

function checkPort(c: Check): void {
  checkTypes(c);
  const errors = ids(c.data["errors"]);
  asArray<Obj>(c.data["operations"]).forEach((op, i) => {
    const at: Path = ["operations", i];
    c.fields([...at, "input"], op["input"]);
    c.type([...at, "output"], op["output"]);
    asArray<string>(op["errors"]).forEach((e, j) => {
      if (!errors.includes(e)) c.add([...at, "errors", j], "ref/unresolved", `${e} is not an error of the port`);
    });
    const onTimeout = op["timing"]?.["onTimeout"];
    if (onTimeout !== undefined && !asArray(op["errors"]).includes(onTimeout)) c.add([...at, "timing", "onTimeout"], "ref/unresolved", `${onTimeout} is not an error of ${op["id"]}`);
    const scope = fieldScope(op["input"]);
    c.constraints([...at, "preconditions"], op["preconditions"], scope);
    c.constraints([...at, "postconditions"], op["postconditions"], { ...scope, result: op["output"] });
  });
  asArray<Obj>(c.data["events"]).forEach((event, i) => c.fields(["events", i, "fields"], event["fields"]));

  const machine = c.data["stateMachine"] as Obj;
  checkMachine(c, machine, ["stateMachine"], { pure: true });
  const callable = [...ids(c.data["operations"]), ...ids(c.data["events"])];
  ids(machine["events"]).forEach((e, i) => {
    if (!callable.includes(e)) c.add(["stateMachine", "events", i], "port/machine-events", `${e} is neither an operation nor an event of the port`);
  });
  for (const id of callable) {
    if (!ids(machine["events"]).includes(id)) c.add(["stateMachine", "events"], "port/machine-events", `the state machine does not say when ${id} may happen`);
  }

  // An optional port (a hook with a contract, M14, 0102) may have no module on a target: its generated default stands in there.
  const optional = c.data["optional"] === true;
  for (const target of asArray<string>(c.ws.config?.["targets"])) {
    if (!optional && !c.data["implementations"]?.[target]) c.add(["implementations"], "port/implementation", `the port has no implementation for the target ${target}`);
  }
  if (!asArray<Obj>(c.data["ladder"]).some((l) => l["rung"] === "L4")) {
    c.add(["ladder"], "ladder/justification", "a port sits on L4 and its ladder entry must say why each higher rung failed");
  }
  if (optional) {
    asArray<Obj>(c.data["operations"]).forEach((op, i) => {
      const fails = op["default"]?.["fails"];
      if (fails !== undefined && !asArray(op["errors"]).includes(fails)) c.add(["operations", i, "default", "fails"], "port/optional-default", `the default of ${op["id"]} fails with ${fails}, which the operation does not declare`);
    });
    if (!c.out.some((d) => d.severity === "error")) {
      for (const p of defaultProblems(c.ws, c.file)) {
        const i = asArray<Obj>(c.data["operations"]).findIndex((o) => o["id"] === p.operation);
        c.add(i >= 0 ? ["operations", i] : ["optional"], "port/optional-default", p.message);
      }
    }
  }
  // D-15 (b): an optional port is high risk only for a sensitive class; any other port is high risk.
  const reasons = asArray<string>(c.data["risk"]?.["reasons"]);
  const sensitive = reasons.filter((r) => sensitiveRisk(c.ws).includes(r));
  if (c.data["approval"]?.["request"] && c.data["risk"]?.["level"] !== "high" && (!optional || sensitive.length > 0)) {
    c.add(["risk"], "risk/port", optional ? `an optional port classified ${sensitive.join(", ")} is high risk` : "a port is high risk");
  }
}

/** The risk classes that make an optional port high risk (D-15 b): personal data, concurrency, security, and the project's high classes other than being a port. */
function sensitiveRisk(ws: Workspace): string[] {
  const project = asArray<string>((ws.config?.["risk"] as Obj | undefined)?.["high"]).filter((r) => !["native-port", "l4-port"].includes(r));
  return [...new Set(["personal-data", "concurrency", "security", ...project])];
}

function checkComposition(c: Check): void {
  const aliasKind = (alias: string) => c.ws.provider(c.file, alias)?.kind;
  const features = asArray<Obj>(c.data["features"]);
  features.forEach((feature, i) => {
    if (aliasKind(feature["feature"]) !== "feature") c.add(["features", i, "feature"], "ref/unresolved", `${feature["feature"]} is not the alias of a required feature`);
  });
  const featureAliases = features.map((f) => f["feature"] as string);

  const endpoint = (path: Path, ref: string, kind: "entry" | "exit"): Obj | undefined => {
    const { alias, name } = splitRef(ref);
    const provider = alias ? c.ws.provider(c.file, alias) : undefined;
    c.use(alias, name);
    const list = asArray<Obj>(provider?.data["navigation"]?.[kind === "entry" ? "entries" : "exits"]);
    const found = list.find((e) => e["id"] === name);
    if (!found || !alias || !featureAliases.includes(alias)) c.add(path, "ref/unresolved", `${ref} is not an ${kind} of a feature of this app`);
    return found;
  };

  const entry = c.data["entry"] as Obj;
  const target = endpoint(["entry", "to"], entry["to"], "entry");
  if (target) c.args(["entry", "with"], entry["with"], {}, qualifyFields(c, splitRef(entry["to"]).alias, target["params"]), `the entry ${entry["to"]}`);

  asArray<Obj>(c.data["navigation"]).forEach((link, i) => {
    const from = endpoint(["navigation", i, "from"], link["from"], "exit");
    const to = endpoint(["navigation", i, "to"], link["to"], "entry");
    if (from && to) {
      c.args(["navigation", i, "with"], link["with"], fieldScope(qualifyFields(c, splitRef(link["from"]).alias, from["params"])), qualifyFields(c, splitRef(link["to"]).alias, to["params"]), `the entry ${link["to"]}`);
    }
  });

  const wiring = asArray<Obj>(c.data["wiring"]);
  wiring.forEach((wire, i) => {
    if (aliasKind(wire["port"]) !== "port") c.add(["wiring", i, "port"], "ref/unresolved", `${wire["port"]} is not the alias of a required port`);
    asArray<string>(wire["consumers"]).forEach((consumer, j) => {
      if (!featureAliases.includes(consumer)) c.add(["wiring", i, "consumers", j], "ref/unresolved", `${consumer} is not a feature of this app`);
    });
  });
  // Nothing is wired implicitly: every port a feature requires is given to it here.
  for (const alias of featureAliases) {
    const feature = c.ws.provider(c.file, alias);
    for (const requirement of asArray<Obj>(feature?.data["requires"])) {
      if (c.ws.file(requirement["ir"])?.kind !== "port") continue;
      const wired = wiring.some((w) => c.ws.requirement(c.file, w["port"])?.["ir"] === requirement["ir"] && asArray(w["consumers"]).includes(alias));
      if (!wired) c.add(["wiring"], "composition/unwired", `the feature ${alias} requires the port ${requirement["ir"]} and nothing wires it`);
    }
  }
  const targets = asArray<string>(c.ws.config?.["targets"]);
  asArray<string>(c.data["app"]?.["targets"]).forEach((t, i) => {
    if (c.ws.config && !targets.includes(t)) c.add(["app", "targets", i], "ref/unresolved", `${t} is not a target of the configuration`);
  });
}

/** Fields of a provider with their types named as this file names them. */
function qualifyFields(c: Check, alias: string | undefined, fields: unknown): Obj[] {
  return asArray<Obj>(fields).map((f) => ({ ...f, type: qualify(c.ws, c.file, alias, f["type"]) }));
}

function checkFeature(c: Check): void {
  const d = c.data;
  const errors = ids(d["errors"]);
  const useCases = asArray<Obj>(d["useCases"]);
  const screens = asArray<Obj>(d["screens"]);
  const routes = asArray<Obj>(d["navigation"]["routes"]);
  const keys = asArray<Obj>(d["strings"]["keys"]);

  const text = (path: Path, key: unknown, args?: unknown, scope?: Scope): void => {
    if (key === undefined) return;
    const found = keys.find((k) => k["id"] === key);
    if (!found) return c.add(path, "ref/unresolved", `there is no text ${String(key)}`);
    if (scope) {
      c.args([...path.slice(0, -1), path[path.length - 1] === "label" ? "labelArgs" : "args"], args, scope, asArray<string>(found["args"]).map((id) => ({ id, type: "string" })), `the text ${found["id"]}`);
    }
  };

  // Use cases
  useCases.forEach((useCase, i) => {
    const at: Path = ["useCases", i];
    c.fields([...at, "input"], useCase["input"]);
    c.type([...at, "output"], useCase["output"]);
    const declared = asArray<string>(useCase["errors"]);
    declared.forEach((e, j) => {
      if (!errors.includes(e)) c.add([...at, "errors", j], "ref/unresolved", `${e} is not an error of the feature`);
    });
    const inputScope = fieldScope(useCase["input"]);
    c.constraints([...at, "preconditions"], useCase["preconditions"], inputScope);
    c.constraints([...at, "postconditions"], useCase["postconditions"], { ...inputScope, result: useCase["output"] });

    const scope: Scope = { ...inputScope };
    const raised = new Set<string>();
    const ends = (path: Path, error: string) => {
      raised.add(error);
      if (!declared.includes(error)) c.add(path, "ref/unresolved", `${error} is not an error of ${useCase["id"]}`);
    };
    const steps = asArray<Obj>(useCase["steps"]);
    steps.forEach((step, j) => {
      const sp: Path = [...at, "steps", j];
      if (step["check"]) {
        const check = step["check"] as Obj;
        if (check["expr"] !== undefined) c.expr([...sp, "check", "expr"], check["expr"], scope, "bool");
        else {
          c.type([...sp, "check", "type"], check["type"]);
          c.expr([...sp, "check", "value"], check["value"], scope, check["type"]);
        }
        ends([...sp, "check", "else"], check["else"]);
      } else if (step["let"]) {
        const binding = step["let"] as Obj;
        c.type([...sp, "let", "type"], binding["type"]);
        c.expr([...sp, "let", "value"], binding["value"], scope, binding["type"]);
        scope[binding["name"]] = binding["type"];
      } else if (step["call"]) {
        const call = step["call"] as Obj;
        const { alias, name } = splitRef(call["operation"]);
        const port = alias ? c.ws.provider(c.file, alias) : undefined;
        const operation = port?.kind === "port" ? asArray<Obj>(port.data["operations"]).find((o) => o["id"] === name) : undefined;
        c.use(alias, name);
        if (!operation) {
          c.add([...sp, "call", "operation"], "ref/unresolved", `there is no operation ${call["operation"]}`);
        } else {
          c.args([...sp, "call", "with"], call["with"], scope, qualifyFields(c, alias, operation["input"]), `the operation ${call["operation"]}`);
          const mapping = (call["errors"] ?? {}) as Obj;
          for (const portError of asArray<string>(operation["errors"])) {
            c.use(alias, portError);
            if (!(portError in mapping)) c.add([...sp, "call", "errors"], "usecase/unmapped-error", `the error ${portError} of ${call["operation"]} is not mapped to an error of the feature`);
          }
          for (const [portError, featureError] of Object.entries(mapping)) {
            if (!asArray(operation["errors"]).includes(portError)) c.add([...sp, "call", "errors", portError], "ref/unresolved", `${call["operation"]} has no error ${portError}`);
            ends([...sp, "call", "errors", portError], featureError as string);
          }
          if (call["as"]) scope[call["as"]] = qualify(c.ws, c.file, alias, operation["output"]);
        }
      } else if (step["apply"]) {
        const apply = step["apply"] as Obj;
        const { alias, name } = splitRef(apply["machine"]);
        const owner = alias ? c.ws.provider(c.file, alias) : c.file;
        const machine = asArray<Obj>(owner?.data["stateMachines"]).find((m) => m["id"] === name);
        c.use(alias, name);
        if (!machine) {
          c.add([...sp, "apply", "machine"], "ref/unresolved", `there is no state machine ${apply["machine"]}`);
        } else {
          if (!eventOf(machine, apply["event"])) c.add([...sp, "apply", "event"], "ref/unresolved", `${apply["machine"]} has no event ${apply["event"]}`);
          const subject = qualify(c.ws, c.file, alias, machine["subject"]["type"]);
          c.type([...sp, "apply", "machine"], subject);
          c.expr([...sp, "apply", "to"], apply["to"], scope, subject);
          scope[apply["as"]] = subject;
        }
        ends([...sp, "apply", "else"], apply["else"]);
      } else if (step["return"] !== undefined) {
        c.expr([...sp, "return"], step["return"], scope, useCase["output"]);
        if (j !== steps.length - 1) c.add(sp, "usecase/return", `the steps after ${step["id"]} never run`);
      }
    });
    if (steps[steps.length - 1]?.["return"] === undefined) c.add([...at, "steps"], "usecase/return", `${useCase["id"]} does not end with a return`);
    declared.forEach((e, j) => {
      if (!raised.has(e)) c.add([...at, "errors", j], "usecase/unused-error", `${useCase["id"]} declares ${e} and no step ends with it`);
    });
  });

  // Errors
  asArray<Obj>(d["errors"]).forEach((error, i) => {
    c.fields(["errors", i, "fields"], error["fields"]);
    text(["errors", i, "outcome", "message"], error["outcome"]["message"]);
    if (!useCases.some((u) => asArray(u["errors"]).includes(error["id"]))) c.add(["errors", i], "error/unused", `no use case ends with ${error["id"]}`);
  });

  // Screens
  screens.forEach((screen, i) => {
    const at: Path = ["screens", i];
    const machine = screen["viewState"] as Obj;
    c.fields([...at, "params"], screen["params"]);
    const names = ["state", ...ids(screen["params"]), ...ids(machine["fields"]), ...ids(machine["derived"])];
    names.forEach((name, j) => {
      if (names.indexOf(name) !== j) c.add([...at, "viewState"], "ids/shadow", `${name} names two things an expression of ${screen["id"]} can read`);
    });
    const paramScope = fieldScope(screen["params"]);
    asArray<Obj>(machine["fields"]).forEach((field, j) => {
      c.type([...at, "viewState", "fields", j, "type"], field["type"]);
      c.expr([...at, "viewState", "fields", j, "initial"], field["initial"], paramScope, field["type"]);
    });
    asArray<Obj>(machine["derived"]).forEach((field, j) => {
      c.type([...at, "viewState", "derived", j, "type"], field["type"]);
      c.expr([...at, "viewState", "derived", j, "expr"], field["expr"], screenScope(screen, false), field["type"]);
    });
    checkMachine(c, machine, [...at, "viewState"], { pure: false });

    const scope = screenScope(screen);
    const effects = (path: Path, list: unknown, effectScope: Scope): void => {
      asArray<Obj>(list).forEach((effect, k) => {
        const ep = [...path, k];
        if ("run" in effect) {
          const useCase = useCases.find((u) => u["id"] === effect["run"]);
          if (!useCase) return c.add([...ep, "run"], "ref/unresolved", `there is no use case ${effect["run"]}`);
          c.args([...ep, "with"], effect["with"], effectScope, useCase["input"], `the use case ${useCase["id"]}`);
          const shape = (key: "onSuccess" | "onFailure", param: string, type: string) => {
            if (effect[key] === undefined) {
              if (key === "onFailure" && asArray(useCase["errors"]).length > 0) c.add(ep, "effect/unhandled", `${useCase["id"]} can fail and the effect names no event for its failure`);
              if (key === "onSuccess") c.add(ep, "effect/unhandled", `the effect names no event for the result of ${useCase["id"]}`);
              return;
            }
            const event = eventOf(machine, effect[key]);
            if (!event) return c.add([...ep, key], "ref/unresolved", `${screen["id"]} has no event ${effect[key]}`);
            const params = asArray<Obj>(event["params"]);
            if (params.length !== 1 || params[0]!["id"] !== param || params[0]!["type"] !== type) {
              c.add([...ep, key], "effect/event-shape", `the event ${event["id"]} must have the one parameter ${param} of type ${type}`);
            }
          };
          shape("onSuccess", "result", useCase["output"]);
          shape("onFailure", "error", "string");
        } else {
          const route = routes.find((r) => r["id"] === effect["navigate"]);
          if (!route) return c.add([...ep, "navigate"], "ref/unresolved", `there is no route ${effect["navigate"]}`);
          if (route["from"] !== screen["id"]) c.add([...ep, "navigate"], "route/from", `the route ${route["id"]} starts at ${route["from"]}, not at ${screen["id"]}`);
          const routeIndex = routes.indexOf(route);
          const to = screens.find((s) => s["id"] === route["to"]);
          if (route["kind"] === "push" && to) c.args(["navigation", "routes", routeIndex, "params"], route["params"], effectScope, to["params"], `the screen ${to["id"]}`);
          if (route["kind"] === "back" && route["onArrive"] && to) {
            const event = eventOf(to["viewState"], route["onArrive"]["event"]);
            if (event) c.args(["navigation", "routes", routeIndex, "onArrive", "with"], route["onArrive"]["with"], effectScope, event["params"], `the event ${event["id"]}`);
          }
        }
      });
    };
    asArray<Obj>(machine["states"]).forEach((state, j) => effects([...at, "viewState", "states", j, "entry"], state["entry"], scope));
    asArray<Obj>(machine["transitions"]).forEach((t, j) => {
      const tp = [...at, "viewState", "transitions", j];
      const event = eventOf(machine, t["event"]);
      const tScope = { ...scope, ...fieldScope(event?.["params"]) };
      c.expr([...tp, "guard"], t["guard"], tScope, "bool");
      for (const [name, expr] of Object.entries((t["assign"] ?? {}) as Obj)) {
        const field = asArray<Obj>(machine["fields"]).find((f) => f["id"] === name);
        if (!field) c.add([...tp, "assign", name], "ref/unresolved", `${name} is not a field of ${screen["id"]}`);
        else c.expr([...tp, "assign", name], expr, tScope, field["type"]);
      }
      effects([...tp, "effects"], t["effects"], tScope);
    });

    // View
    const view = screen["view"] as Obj;
    text([...at, "view", "title"], view["title"]);
    const nodeIds = new Set<string>();
    for (const { node, path, items } of walkNodes(view["nodes"], [...at, "view", "nodes"])) {
      if (nodeIds.has(node["id"])) c.add([...path, "id"], "ids/unique", `the node ${node["id"]} is twice in the view of ${screen["id"]}`);
      nodeIds.add(node["id"]);
      const nodeScope = { ...scope, ...items };
      text([...path, "text"], node["text"], node["args"], nodeScope);
      c.expr([...path, "visibleWhen"], node["visibleWhen"], nodeScope, "bool");
      c.expr([...path, "enabledWhen"], node["enabledWhen"], nodeScope, "bool");
      if (node["value"] !== undefined) c.expr([...path, "value"], node["value"], nodeScope, node["kind"] === "input" ? "string" : undefined);
      if (node["error"]) {
        c.expr([...path, "error", "when"], node["error"]["when"], nodeScope, "bool");
        text([...path, "error", "text"], node["error"]["text"]);
      }
      if (node["items"]) {
        const result = c.cel.check(node["items"]["in"], nodeScope);
        if (!result.ok) c.add([...path, "items", "in"], "cel/type", `${node["items"]["in"]}: ${result.message}`);
        else if (!result.type.startsWith("list<")) c.add([...path, "items", "in"], "cel/type", `${node["items"]["in"]} has type ${result.type}, expected a list`);
        c.expr([...path, "items", "key"], node["items"]["key"], { ...nodeScope, [node["items"]["as"]]: "unit" });
      }
      if (node["accessibility"]) {
        text([...path, "accessibility", "label"], node["accessibility"]["label"], node["accessibility"]["labelArgs"], nodeScope);
        text([...path, "accessibility", "hint"], node["accessibility"]["hint"]);
      }
      if (node["send"]) {
        const event = eventOf(machine, node["send"]["event"]);
        if (!event) c.add([...path, "send", "event"], "ref/unresolved", `${screen["id"]} has no event ${node["send"]["event"]}`);
        else {
          // An input sends its new text as `value`.
          const params = asArray<Obj>(event["params"]).filter((p) => !(node["kind"] === "input" && p["id"] === "value"));
          if (node["kind"] === "input" && !asArray<Obj>(event["params"]).some((p) => p["id"] === "value" && p["type"] === "string")) {
            c.add([...path, "send", "event"], "effect/event-shape", `the event ${event["id"]} of an input must have the parameter value of type string`);
          }
          c.args([...path, "send", "with"], node["send"]["with"], nodeScope, params, `the event ${event["id"]}`);
        }
      }
    }
  });

  // Navigation
  const screenIds = ids(screens);
  asArray<Obj>(d["navigation"]["entries"]).forEach((entry, i) => {
    const screen = screens.find((s) => s["id"] === entry["screen"]);
    if (!screen) return c.add(["navigation", "entries", i, "screen"], "ref/unresolved", `there is no screen ${entry["screen"]}`);
    c.fields(["navigation", "entries", i, "params"], entry["params"]);
    const same = JSON.stringify(asArray<Obj>(entry["params"]).map((p) => [p["id"], p["type"]])) === JSON.stringify(asArray<Obj>(screen["params"]).map((p) => [p["id"], p["type"]]));
    if (!same) c.add(["navigation", "entries", i], "route/params", `the entry ${entry["id"]} does not take the parameters of ${screen["id"]}`);
  });
  routes.forEach((route, i) => {
    const at: Path = ["navigation", "routes", i];
    for (const end of ["from", "to"] as const) {
      if (!screenIds.includes(route[end])) c.add([...at, end], "ref/unresolved", `there is no screen ${route[end]}`);
    }
    if (route["kind"] === "back" && route["params"]) c.add([...at, "params"], "route/params", "a route back opens no screen and takes no parameters");
    if (route["kind"] === "push" && route["onArrive"]) c.add([...at, "onArrive"], "route/params", "only a route back sends an event on arrival");
    const to = screens.find((s) => s["id"] === route["to"]);
    if (route["onArrive"] && to && !eventOf(to["viewState"], route["onArrive"]["event"])) {
      c.add([...at, "onArrive", "event"], "ref/unresolved", `${route["to"]} has no event ${route["onArrive"]["event"]}`);
    }
    const asked = screens.some((s) =>
      [...asArray<Obj>(s["viewState"]["transitions"]), ...asArray<Obj>(s["viewState"]["states"])].some((x) =>
        [...asArray<Obj>(x["effects"]), ...asArray<Obj>(x["entry"])].some((e) => e["navigate"] === route["id"]),
      ),
    );
    if (!asked) c.add(at, "route/unused", `no effect asks for the route ${route["id"]}`);
  });
  asArray<Obj>(d["navigation"]["exits"]).forEach((exit, i) => {
    if (!screenIds.includes(exit["from"])) c.add(["navigation", "exits", i, "from"], "ref/unresolved", `there is no screen ${exit["from"]}`);
    c.fields(["navigation", "exits", i, "params"], exit["params"]);
  });
  for (const screen of screens) {
    const reachable = asArray<Obj>(d["navigation"]["entries"]).some((e) => e["screen"] === screen["id"]) || routes.some((r) => r["to"] === screen["id"] && r["kind"] === "push");
    if (!reachable) c.add(["screens", screens.indexOf(screen)], "route/unreachable", `no entry and no route leads to the screen ${screen["id"]}`);
  }

  checkStrings(c);

  // Scenarios
  const coverable = [...ids(useCases), ...errors];
  const covered = new Set<string>();
  asArray<Obj>(d["scenarios"]).forEach((scenario, i) => {
    const at: Path = ["scenarios", i];
    // The engine names the random walks walk01, walk02…, beside the written scenarios in the same tests.
    if (/^walk\d+$/.test(String(scenario["id"]))) c.add([...at, "id"], "walks/reserved", `${scenario["id"]} is the name of a random walk; give the scenario another ID`);
    asArray<string>(scenario["covers"]).forEach((id, j) => {
      covered.add(id);
      if (!coverable.includes(id)) c.add([...at, "covers", j], "ref/unresolved", `${id} is neither a use case nor an error of the feature`);
    });
    const start = scenario["start"] as Obj;
    const entry = asArray<Obj>(d["navigation"]["entries"]).find((e) => e["id"] === start["entry"]);
    const startScreen = screens.find((s) => s["id"] === (entry ? entry["screen"] : start["screen"]));
    if (!startScreen) c.add([...at, "start"], "ref/unresolved", "the scenario starts at an entry or screen that does not exist");
    else c.args([...at, "start", "with"], start["with"], {}, startScreen["params"], `the screen ${startScreen["id"]}`);
    asArray<Obj>(scenario["ports"]).forEach((answer, j) => {
      const { alias, name } = splitRef(answer["operation"]);
      const port = alias ? c.ws.provider(c.file, alias) : undefined;
      const operation = asArray<Obj>(port?.data["operations"]).find((o) => o["id"] === name);
      if (!operation || !port) return c.add([...at, "ports", j, "operation"], "ref/unresolved", `there is no operation ${answer["operation"]}`);
      const portCheck = new Check(c.ws, port);
      const scope = fieldScope(operation["input"]);
      asArray<string>(answer["expect"]).forEach((expr, k) => {
        const result = portCheck.cel.expects(expr, scope, "bool");
        if (result) c.add([...at, "ports", j, "expect", k], "cel/type", `${expr}: ${result}`);
      });
      if (answer["returns"] !== undefined) {
        const result = portCheck.cel.expects(answer["returns"], {}, operation["output"]);
        if (result) c.add([...at, "ports", j, "returns"], "cel/type", `${answer["returns"]}: ${result}`);
      }
      if (answer["fails"] !== undefined && !asArray(operation["errors"]).includes(answer["fails"])) {
        c.add([...at, "ports", j, "fails"], "ref/unresolved", `${answer["operation"]} has no error ${answer["fails"]}`);
      }
    });
    asArray<Obj>(scenario["steps"]).forEach((step, j) => {
      const expect = step["expect"] as Obj | undefined;
      if (!expect) return;
      const screen = screens.find((s) => s["id"] === expect["screen"]);
      if (!screen) return c.add([...at, "steps", j, "expect", "screen"], "ref/unresolved", `there is no screen ${expect["screen"]}`);
      if (!ids(screen["viewState"]["states"]).includes(expect["state"])) c.add([...at, "steps", j, "expect", "state"], "ref/unresolved", `${expect["screen"]} has no state ${expect["state"]}`);
      asArray<string>(expect["where"]).forEach((expr, k) => c.expr([...at, "steps", j, "expect", "where", k], expr, screenScope(screen), "bool"));
      const nodes = [...walkNodes(screen["view"]["nodes"], [])].map((n) => n.node["id"] as string);
      for (const key of ["visible", "hidden"] as const) {
        asArray<string>(expect[key]).forEach((node, k) => {
          if (!nodes.includes(node)) c.add([...at, "steps", j, "expect", key, k], "ref/unresolved", `the view of ${expect["screen"]} has no node ${node}`);
        });
      }
    });
  });
  useCases.forEach((useCase, i) => {
    if (!covered.has(useCase["id"])) c.add(["useCases", i], "scenario/coverage", `no scenario covers the use case ${useCase["id"]}`);
  });
  asArray<Obj>(d["errors"]).forEach((error, i) => {
    if (!covered.has(error["id"])) c.add(["errors", i], "scenario/coverage", `no scenario covers the error ${error["id"]}`);
  });

  const topLevel = [...ids(useCases), ...screenIds, ...errors, ...ids(routes)];
  asArray<Obj>(d["nonFunctional"]).forEach((nfr, i) => {
    asArray<string>(nfr["criterion"]["appliesTo"]).forEach((id, j) => {
      if (!topLevel.includes(id)) c.add(["nonFunctional", i, "criterion", "appliesTo", j], "ref/unresolved", `there is no element ${id}`);
    });
  });
  asArray<Obj>(d["discretion"]).forEach((zone, i) => {
    asArray<string>(zone["scope"]).forEach((id, j) => {
      if (!topLevel.includes(id)) c.add(["discretion", i, "scope", j], "ref/unresolved", `there is no element ${id}`);
    });
  });

  // Neutral hooks (M14, 0101): attached to a screen of this feature, and to a node of that screen's view.
  asArray<Obj>(d["hooks"]).forEach((hook, i) => {
    const at = (hook["at"] ?? {}) as Obj;
    const screen = screens.find((s) => s["id"] === at["screen"]);
    if (!screen) return c.add(["hooks", i, "at", "screen"], "hook/at", `the hook ${hook["id"]} is attached to ${at["screen"]}, which is not a screen of the feature`);
    if (at["node"] === undefined) return;
    const nodes = [...walkNodes((screen["view"] as Obj | undefined)?.["nodes"], [])].map((n) => n.node["id"]);
    if (!nodes.includes(at["node"])) c.add(["hooks", i, "at", "node"], "hook/at", `the hook ${hook["id"]} is attached to the node ${at["node"]}, which is not in the view of ${screen["id"]}`);
  });
}

function checkStrings(c: Check): void {
  const strings = c.data["strings"] as Obj;
  const asset = asArray<Obj>(c.data["assets"]).find((a) => a["id"] === strings["catalog"]);
  if (!asset || asset["format"] !== "strings") return c.add(["strings", "catalog"], "ref/unresolved", `${strings["catalog"]} is not an asset of format strings`);
  const path = join(c.ws.root, asset["path"]);
  if (!existsSync(path)) return; // reported by the asset check
  const catalog = parseCatalog(readFileSync(path, "utf8"));
  if (typeof catalog === "string") return c.add(["strings", "catalog"], "strings/catalog", `${asset["path"]}: ${catalog}`);
  if (!catalog.languages.includes(strings["language"])) return c.add(["strings", "language"], "strings/catalog", `${asset["path"]} has no column for the source language ${strings["language"]}`);
  const keys = asArray<Obj>(strings["keys"]);
  keys.forEach((key, i) => {
    const texts = catalog.texts.get(key["id"]);
    if (!texts) return c.add(["strings", "keys", i], "strings/missing", `${asset["path"]} has no text for the key ${key["id"]}`);
    const declared = asArray<string>(key["args"]).slice().sort().join();
    for (const language of catalog.languages) {
      const value = texts[language] ?? "";
      if (value === "") {
        c.add(["strings", "keys", i], "strings/missing", `the key ${key["id"]} has no text in ${language}`, language === strings["language"] ? "error" : "warning");
      } else if (placeholders(value).join() !== declared) {
        c.add(["strings", "keys", i], "strings/placeholders", `the text of ${key["id"]} in ${language} does not have exactly the placeholders ${declared || "(none)"}`);
      }
    }
  });
  for (const key of catalog.texts.keys()) {
    if (!keys.some((k) => k["id"] === key)) c.add(["strings", "keys"], "strings/undeclared", `${asset["path"]} has the key ${key}, which the IR does not declare`, "warning");
  }
}

// ---------------------------------------------------------------------------------------------
// Rules for every kind

function checkAssets(c: Check): void {
  asArray<Obj>(c.data["assets"]).forEach((asset, i) => {
    const path = join(c.ws.root, asset["path"]);
    if (!existsSync(path)) return c.add(["assets", i, "path"], "asset/missing", `there is no file ${asset["path"]}`);
    const actual = sha256(readFileSync(path));
    if (actual !== asset["hash"]) {
      c.add(["assets", i, "hash"], "asset/hash", `${asset["path"]} has changed: its hash is ${actual}. A new version of the IR must record it; run "sherpa ir link"`);
    }
  });
}

function* annotated(value: unknown, path: Path): Generator<{ element: Obj; path: Path }> {
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) yield* annotated(value[i], [...path, i]);
  } else if (value !== null && typeof value === "object") {
    const record = value as Obj;
    if (record["annotations"]) yield { element: record, path };
    for (const [key, item] of Object.entries(record)) {
      if (key !== "annotations" && key !== "requires") yield* annotated(item, [...path, key]);
    }
  }
}

function kindAt(path: Path): string {
  for (let i = path.length - 1; i >= 0; i--) {
    const kind = typeof path[i] === "string" ? ELEMENT_KIND[path[i] as string] : undefined;
    if (kind) return kind;
  }
  return "file";
}

function checkLadder(c: Check): void {
  const ladder = asArray<Obj>(c.data["ladder"]);
  const declared = asArray<Obj>(c.data["profiles"]);
  const targets = asArray<string>(c.ws.config?.["targets"]);
  const justified = (id: string, rung: string) => ladder.some((l) => l["element"] === id && l["rung"] === rung);

  declared.forEach((use, i) => {
    const profile = c.ws.profiles.get(use["id"]);
    if (!profile) return c.add(["profiles", i], "ladder/unknown-profile", `there is no profile ${use["id"]}`);
    // An IR may use a profile only if every target's pack lowers all of it.
    for (const target of targets) {
      const pack = c.ws.packs.get(target);
      if (!pack) {
        c.add(["profiles", i], "ladder/lowering", `the profile ${use["id"]} cannot be used: the target ${target} has no pack`);
        continue;
      }
      for (const rule of asArray<Obj>(profile.manifest["lowering"])) {
        if (!pack.manifest["lowering"]?.[rule["id"]]) c.add(["profiles", i], "ladder/lowering", `the profile ${use["id"]} cannot be used: the pack of ${target} has no lowering rule ${rule["id"]}`);
      }
    }
  });

  for (const { element, path } of annotated(c.data, [])) {
    const annotations = element["annotations"] as Obj;
    const id = String(element["id"] ?? "");
    for (const [profileId, annotation] of Object.entries((annotations["profiles"] ?? {}) as Obj)) {
      const at = [...path, "annotations", "profiles", profileId];
      const profile = c.ws.profiles.get(profileId);
      if (!profile || !declared.some((p) => p["id"] === profileId)) {
        c.add(at, "ladder/unknown-profile", `${id} uses the profile ${profileId}, which the file does not declare in "profiles"`);
        continue;
      }
      if (!asArray(profile.manifest["appliesTo"]).includes(kindAt(path))) c.add(at, "ladder/applies-to", `the profile ${profileId} does not apply to a ${kindAt(path)}`);
      const validate = new Ajv2020({ allErrors: true, strict: true, strictTypes: false }).compile(profile.annotationSchema);
      if (!validate(annotation)) {
        c.add(at, "ladder/annotation", `the annotation of ${id} is not valid for ${profileId}: ${(validate.errors ?? []).map((e) => `${e.instancePath} ${e.message}`).join("; ")}`);
        continue;
      }
      const inputs: Obj = {};
      for (const input of asArray<Obj>(profile.manifest["inputs"])) {
        const file = join(c.ws.root, input["path"]);
        if (!existsSync(file)) {
          c.add(at, "ladder/input", `the profile ${profileId} reads ${input["path"]}, which does not exist`);
          continue;
        }
        const parsed: unknown = JSON.parse(readFileSync(file, "utf8"));
        inputs[input["id"]] = String(input["format"]).startsWith("dtcg") ? tokenIndex(parsed) : parsed;
      }
      const scope: Scope = { annotation: "unit", element: "unit" };
      const values: Obj = { annotation, element: { id } };
      for (const name of Object.keys(inputs)) {
        scope[name] = "unit";
        values[name] = inputs[name];
      }
      for (const constraint of asArray<Obj>(profile.manifest["constraints"])) {
        try {
          if (new Cel(() => undefined).evaluate(constraint["expr"], scope, values) !== true) c.add(at, "ladder/constraint", `${id} breaks the constraint ${constraint["id"]} of ${profileId}: ${constraint["description"]}`);
        } catch (error) {
          c.add(at, "ladder/constraint", `the constraint ${constraint["id"]} of ${profileId} cannot be evaluated: ${error instanceof Error ? error.message : String(error)}`);
        }
      }
      if (!justified(id, "L1")) c.add(at, "ladder/justification", `${id} sits on L1 and no ladder entry says why L0 failed`);
    }
    if (annotations["assets"] && !justified(id, "L2")) c.add([...path, "annotations", "assets"], "ladder/justification", `${id} sits on L2 and no ladder entry says why the higher rungs failed`);
    if (annotations["marks"]) {
      if (!justified(id, "L3")) c.add([...path, "annotations", "marks"], "ladder/justification", `${id} sits on L3 and no ladder entry says why the higher rungs failed`);
      for (const [target, mark] of Object.entries(annotations["marks"] as Obj)) {
        const pack = c.ws.packs.get(target);
        if (!pack) {
          c.add([...path, "annotations", "marks", target], "ladder/lowering", `the target ${target} has no pack to check this mark`);
          continue;
        }
        // A mark is lowered by its pack (M16, the lowering plan §5.2 waited for): it is valid against the pack's mark schema.
        const schemaPath = (pack.manifest["marks"] ?? (pack.manifest["deliver"] as Obj | undefined)?.["marks"]) as string | undefined;
        if (!schemaPath) {
          c.add([...path, "annotations", "marks", target], "ladder/mark", `the pack ${target} declares no mark schema, so a mark on ${target} cannot be lowered`);
          continue;
        }
        const full = join(pack.dir, schemaPath);
        if (!existsSync(full)) {
          c.add([...path, "annotations", "marks", target], "ladder/mark", `the pack ${target} names the mark schema ${schemaPath}, which it does not have`);
          continue;
        }
        const validate = new Ajv2020({ allErrors: true, strict: true, strictTypes: false }).compile(JSON.parse(readFileSync(full, "utf8")) as object);
        if (!validate(mark)) c.add([...path, "annotations", "marks", target], "ladder/mark", `the mark of ${id} on ${target} is not one the pack lowers: ${(validate.errors ?? []).map((e) => `${e.instancePath || "/"} ${e.message}`).join("; ")}`);
        else {
          const reasons = ((pack.manifest["deliver"] as Obj | undefined)?.["reasons"] ?? {}) as Record<string, Obj>;
          for (const [reason, codes] of Object.entries(((mark as Obj)["reasons"] ?? {}) as Record<string, string[]>)) {
            if (!reasons[reason]) c.add([...path, "annotations", "marks", target, "reasons", reason], "ladder/mark", `the pack ${target} knows no required-reason API ${reason}`);
            else for (const code of codes) if (!asArray<string>(reasons[reason]["codes"]).includes(code)) c.add([...path, "annotations", "marks", target, "reasons", reason], "ladder/mark", `${code} is not a reason the pack ${target} accepts for ${reason} (${asArray<string>(reasons[reason]["codes"]).join(", ")})`);
          }
        }
      }
    }
  }

  ladder.forEach((entry, i) => {
    const order = ["L0", "L1", "L2", "L3", "L4"];
    const needed = order.slice(0, order.indexOf(entry["rung"]));
    const given = asArray<Obj>(entry["rejected"]).map((r) => r["rung"] as string);
    for (const rung of needed) {
      if (!given.includes(rung)) c.add(["ladder", i, "rejected"], "ladder/justification", `the ladder entry of ${entry["element"]} does not say why ${rung} failed`);
    }
  });
}

/** The strings of the L0 part of a file: everything but marks, citations, native module paths and origins. */
function* l0Strings(value: unknown, path: Path): Generator<{ text: string; path: Path }> {
  if (typeof value === "string") yield { text: value, path };
  else if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) yield* l0Strings(value[i], [...path, i]);
  } else if (value !== null && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) {
      if (["marks", "citations", "implementations", "origin", "requires", "assets"].includes(key)) continue;
      // The targets of an app are named by their packs; the rest of what the app says is L0, its purposes included (M16).
      if (key === "targets" && path.length === 1 && path[0] === "app") continue;
      yield* l0Strings(item, [...path, key]);
    }
  }
}

/** The size and transparency of a PNG, from its header, or why it is not one. */
export function pngHeader(bytes: Buffer): { width: number; height: number; alpha: boolean } | string {
  const signature = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (bytes.length < 33 || signature.some((b, i) => bytes[i] !== b)) return "it is not a PNG";
  if (bytes.toString("latin1", 12, 16) !== "IHDR") return "it has no PNG header";
  const colour = bytes[25]!;
  // 4 and 6 carry an alpha channel; a palette or a grey image is transparent when it has a tRNS chunk.
  const alpha = colour === 4 || colour === 6 || bytes.includes(Buffer.from("tRNS", "latin1"));
  return { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20), alpha };
}

/**
 * The app's facts at G2 (M16, 0143). app/lowering: every capability and data kind a port declares has an entry in the pack of
 * each target it has a module on, and in each pack an app delivers on. app/purpose: a capability says why, in the source
 * language and, for an app, in every language of its catalogs. app/icon: a bound icon is a square PNG, large enough, and the
 * flat one opaque. app/launch: the launch background is a colour token the app's assets hold.
 */
function checkApp(c: Check): void {
  const lowered = (target: string, table: "capabilities" | "data", id: string): boolean | undefined => {
    const pack = c.ws.packs.get(target);
    if (!pack) return undefined;
    return Boolean(((pack.manifest["deliver"] as Obj | undefined)?.[table] as Obj | undefined)?.[id]);
  };
  if (c.file.kind === "port") {
    const targets = Object.keys((c.data["implementations"] ?? {}) as Obj);
    asArray<Obj>(c.data["capabilities"]).forEach((use, i) => {
      for (const target of targets) if (lowered(target, "capabilities", use["capability"]) === false) c.add(["capabilities", i, "capability"], "app/lowering", `the pack ${target} does not say what ${use["capability"]} declares (deliver.capabilities), so no app can ask for it there`);
      const purpose = (use["purpose"] ?? {}) as Obj;
      const source = Object.keys(purpose)[0];
      if (!source || Object.values(purpose).some((t) => typeof t !== "string" || t.trim() === "")) c.add(["capabilities", i, "purpose"], "app/purpose", `${use["capability"]} needs a purpose: why the app asks, as the person will read it`);
    });
    const seen = new Set<string>();
    asArray<Obj>(c.data["capabilities"]).forEach((use, i) => {
      if (seen.has(use["capability"])) c.add(["capabilities", i], "app/purpose", `${use["capability"]} is declared twice`);
      seen.add(use["capability"]);
    });
    asArray<Obj>(c.data["data"]).forEach((use, i) => {
      for (const target of targets) if (lowered(target, "data", use["kind"]) === false) c.add(["data", i, "kind"], "app/lowering", `the pack ${target} does not say how ${use["kind"]} is declared (deliver.data)`);
      if (use["tracking"] === true && use["linked"] !== true) c.add(["data", i], "app/lowering", `${use["kind"]} tracks the person but is not linked to them: data that tracks a person is linked to them`);
    });
    return;
  }
  if (c.file.kind !== "composition") return;
  const app = (c.data["app"] ?? {}) as Obj;
  const targets = asArray<string>(app["targets"]);
  // The languages of the app, from its features' catalogs.
  const languages = new Set<string>();
  for (const r of asArray<Obj>(c.data["requires"])) {
    const provider = c.ws.providerOf(c.file, r);
    if (provider?.kind !== "feature") continue;
    const strings = provider.data["strings"] as Obj | undefined;
    const asset = asArray<Obj>(provider.data["assets"]).find((a) => a["id"] === strings?.["catalog"]);
    const path = asset ? join(c.ws.root, asset["path"]) : undefined;
    const catalog = path && existsSync(path) ? parseCatalog(readFileSync(path, "utf8")) : undefined;
    if (catalog && typeof catalog !== "string") for (const l of catalog.languages) languages.add(l);
  }
  asArray<Obj>(c.data["wiring"]).forEach((w, i) => {
    const r = asArray<Obj>(c.data["requires"]).find((x) => x["as"] === w["port"]);
    const port = r ? c.ws.providerOf(c.file, r) : undefined;
    if (!port || port.kind !== "port") return;
    for (const use of asArray<Obj>(port.data["capabilities"])) {
      for (const target of targets) {
        const module = ((port.data["implementations"] as Obj | undefined)?.[target] as Obj | undefined)?.["module"];
        if (module && lowered(target, "capabilities", use["capability"]) === false) c.add(["wiring", i], "app/lowering", `${port.id} asks for ${use["capability"]}, and the pack ${target} does not say what it declares`);
      }
      const missing = [...languages].filter((l) => !String((use["purpose"] as Obj | undefined)?.[l] ?? "").trim());
      if (missing.length > 0) c.add(["wiring", i], "app/purpose", `${port.id} asks for ${use["capability"]} without saying why in ${missing.join(", ")}, a language of the app`);
    }
    for (const use of asArray<Obj>(port.data["data"])) {
      for (const target of targets) {
        const module = ((port.data["implementations"] as Obj | undefined)?.[target] as Obj | undefined)?.["module"];
        if (module && lowered(target, "data", use["kind"]) === false) c.add(["wiring", i], "app/lowering", `${port.id} handles ${use["kind"]}, and the pack ${target} does not say how it is declared`);
      }
    }
  });
  const assets = asArray<Obj>(c.data["assets"]);
  for (const [role, id] of Object.entries((app["icon"] ?? {}) as Record<string, string>)) {
    const asset = assets.find((a) => a["id"] === id);
    if (!asset) {
      c.add(["app", "icon", role], "app/icon", `the ${role} icon is ${id}, which is not an asset of the composition`);
      continue;
    }
    if (asset["format"] !== "png") {
      c.add(["app", "icon", role], "app/icon", `the ${role} icon ${id} is ${asset["format"]}, and an icon is a png`);
      continue;
    }
    const full = join(c.ws.root, asset["path"]);
    if (!existsSync(full)) continue;
    const header = pngHeader(readFileSync(full));
    if (typeof header === "string") c.add(["app", "icon", role], "app/icon", `${asset["path"]}: ${header}`);
    else {
      const least = role === "flat" ? 1024 : 432;
      if (header.width !== header.height) c.add(["app", "icon", role], "app/icon", `${asset["path"]} is ${header.width}×${header.height}; an icon is square`);
      else if (header.width < least) c.add(["app", "icon", role], "app/icon", `${asset["path"]} is ${header.width} pixels wide; the ${role} icon is at least ${least}`);
      if (role === "flat" && header.alpha) c.add(["app", "icon", role], "app/icon", `${asset["path"]} has an alpha channel; the flat icon is opaque, as the stores want it`);
    }
  }
  const launch = app["launch"] as Obj | undefined;
  if (launch) {
    const known = assets.filter((a) => a["format"] === "dtcg").some((a) => {
      const full = join(c.ws.root, a["path"]);
      if (!existsSync(full)) return false;
      let node: unknown = JSON.parse(readFileSync(full, "utf8"));
      for (const part of String(launch["background"]).split(".")) node = (node as Obj | undefined)?.[part];
      return typeof (node as Obj | undefined)?.["$value"] === "string";
    });
    if (!known) c.add(["app", "launch", "background"], "app/launch", `the launch background ${launch["background"]} is not a colour token of the composition's assets`);
    if (launch["mark"] && !assets.some((a) => a["id"] === launch["mark"] && a["format"] === "png")) c.add(["app", "launch", "mark"], "app/launch", `the launch mark ${launch["mark"]} is not a png asset of the composition`);
  }
}

function checkPlatformNames(c: Check): void {
  const names = [...PLATFORM_NAMES];
  for (const pack of c.ws.packs.values()) names.push(...asArray<string>(pack.manifest["names"]));
  const pattern = new RegExp(`(?<![A-Za-z0-9])(?:${names.join("|")})(?![A-Za-z0-9])`);
  for (const { text, path } of l0Strings(c.data, [])) {
    const hit = pattern.exec(text);
    if (hit) c.add(path, "l0/platform-name", `"${hit[0]}" is the name of a platform API; the core IR names no platform`);
  }
  // A hook is where one platform's code attaches, so its name is where a platform name would slip in: its ID is read
  // word by word, in any case (M14, 0101).
  asArray<Obj>(c.data["hooks"]).forEach((hook, i) => {
    const id = String(hook["id"] ?? "");
    const words = id.split(/(?<=[a-z0-9])(?=[A-Z])|[^A-Za-z0-9]+/).filter(Boolean);
    const spaced = words.map((w) => w[0]!.toUpperCase() + w.slice(1)).join(" ");
    const word = words.find((w) => HOOK_PLATFORM_WORDS.includes(w.toLowerCase()));
    const named = pattern.exec(spaced) ?? pattern.exec(words.map((w) => w[0]!.toUpperCase() + w.slice(1)).join(""));
    if (word || named) c.add(["hooks", i, "id"], "l0/platform-name", `the hook ${id} carries "${word ?? named![0]}", the name of a platform; a hook is named for what it refines, not where`);
  });
}

/** Platform words a hook's ID may not contain, compared word by word and ignoring case. */
const HOOK_PLATFORM_WORDS = ["swiftui", "uikit", "appkit", "ios", "ipados", "macos", "watchos", "xcode", "swift", "objc", "android", "androidx", "jetpack", "compose", "composable", "kotlin", "gradle", "activity", "fragment"];

function checkUses(c: Check): void {
  asArray<Obj>(c.data["requires"]).forEach((requirement, i) => {
    const uses = asArray<string>(requirement["uses"]);
    const used = c.used.get(requirement["as"]) ?? new Set<string>();
    const provider = c.ws.file(requirement["ir"]);
    for (const name of used) {
      if (provider && !providedKind(provider, name)) continue; // reported where it is used
      if (!uses.includes(name)) c.add(["requires", i, "uses"], "link/undeclared-use", `the file uses ${requirement["as"]}.${name} and does not list it in "uses"`);
    }
    uses.forEach((name, j) => {
      // An enum type is used through the fields of the types that are listed.
      if (!used.has(name) && c.file.kind !== "composition" && provider && providedKind(provider, name) !== "type") {
        c.add(["requires", i, "uses", j], "link/unused", `the file lists ${requirement["as"]}.${name} in "uses" and does not use it`);
      }
    });
  });
}

function checkSize(c: Check): void {
  const budget = (c.ws.config?.["limits"]?.["implementerContextTokens"] as number | undefined) ?? DEFAULT_CONTEXT_TOKENS;
  const tokens = Math.ceil(c.file.source.text.length / 4);
  if (tokens > budget) c.add([], "budget/size", `the IR with its snapshots is about ${tokens} tokens, over the implementer's budget of ${budget}: it must be split`);
}

function checkFrozen(c: Check): void {
  if (c.data["status"] !== "frozen") return;
  const record = c.data["frozen"] as Obj | undefined;
  if (!record) return c.add(["status"], "freeze/record", "the file says it is frozen and has no freeze record; only \"sherpa ir freeze\" freezes");
  if (record["hash"] !== irHash(c.data)) c.add([], "freeze/changed", `${c.file.id} ${c.file.version} is frozen and its content has changed; a change needs a new version ("sherpa ir bump")`);
}

/** Layer 1 of G2 for one file: everything a program can check. */
export function checkFile(ws: Workspace, file: IrFile): Diagnostic[] {
  const c = new Check(ws, file);
  c.out.push(...linkFile(ws, file));
  switch (file.kind) {
    case "domain":
      checkDomain(c);
      break;
    case "port":
      checkPort(c);
      break;
    case "feature":
      checkFeature(c);
      break;
    case "composition":
      checkComposition(c);
      break;
  }
  checkAssets(c);
  checkApp(c);
  checkLadder(c);
  checkPlatformNames(c);
  checkUses(c);
  checkSize(c);
  checkFrozen(c);
  c.out.push(...checkProvenance(ws, file));

  // Scenarios run on the reference semantics only when everything else holds.
  if (file.kind === "feature" && !c.out.some((d) => d.severity === "error")) {
    runScenarios(ws, file).forEach((result) => {
      if (result.ok) return;
      const index = asArray<Obj>(file.data["scenarios"]).findIndex((s) => s["id"] === result.id);
      const at: Path = result.failure!.step >= 0 ? ["scenarios", index, "steps", result.failure!.step] : ["scenarios", index];
      c.add(at, "scenario/fails", `the scenario ${result.id} fails: ${result.failure!.message}`);
    });
  }
  if (!c.out.some((d) => d.severity === "error")) c.out.push(...checkVersion(ws, file));
  return c.out;
}

/** Layer 1 of G2 for the whole project. */
export function checkWorkspace(ws: Workspace): Diagnostic[] {
  // How each target delivers each composition, against the brief and the packs (M17).
  return [...ws.diagnostics, ...ws.files.flatMap((file) => checkFile(ws, file)), ...deliveryChoiceProblems(ws)];
}
