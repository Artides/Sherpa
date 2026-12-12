import { Cel, CelError, type Scope } from "../cel/cel.js";
import { parseType } from "../ir/types.js";
import { eventOf, fieldScope, isIgnored, isTerminal, screenScope, splitRef, statesOf, subjectName, walkNodes } from "../ir/scopes.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";

/** What the core computed after one step of a scenario. Frozen with the IR as a test vector. */
export interface StepRecord {
  step: number;
  action: { kind: "start"; screen: string; params: Obj } | { kind: "send"; event: string; args: Obj } | { kind: "expect" };
  /** The screens open, the first at the bottom. */
  stack: string[];
  screen: string;
  state: string;
  viewState: Obj;
  derived: Obj;
  /** The IDs of the visible nodes of the screen on top, in document order. */
  visible: string[];
  /** The port calls made during the step. */
  calls: { operation: string; args: Obj; returns?: unknown; fails?: string }[];
}

export interface ScenarioResult {
  id: string;
  ok: boolean;
  /** Why the scenario fails, and at which step (-1: before or after the steps). */
  failure?: { step: number; message: string };
  records: StepRecord[];
}

class ScenarioFailure extends Error {}

interface Instance {
  screen: Obj;
  params: Obj;
  state: string;
  fields: Obj;
}

type Effect =
  | { kind: "run"; instance: Instance; useCase: string; args: Obj; onSuccess?: string; onFailure?: string }
  | { kind: "navigate"; instance: Instance; route: Obj; params: Obj; arrive?: { event: string; args: Obj } };

type Outcome = { ok: true; value: unknown } | { ok: false; error: string };

const MAX_DISPATCHES = 1000;

/**
 * A port call with no scripted answer, offered to whoever draws answers (the random walks): the port, the operation,
 * the arguments, and a check of a candidate result against the output type and the postconditions.
 */
export interface DrawCall {
  ref: string;
  port: IrFile;
  operation: Obj;
  args: Obj;
  valid: (result: unknown) => boolean;
}

/** Gives the answer to append to the scenario's script, or nothing when it has none. */
export type Draw = (call: DrawCall) => Obj | undefined;

/**
 * One element of the accessibility tree of a screen, as a view test reads it (M14): a visible node, or one instance of
 * a node under a list with the key of its item. `label` is what assistive technology says; `enabled` is said for
 * actions and inputs only.
 */
export interface ViewEntry {
  id: string;
  item?: string;
  kind: string;
  role?: string;
  label?: string;
  enabled?: boolean;
}

/** The text of a catalog key with its arguments filled in. */
export type TextOf = (key: string, args: Obj) => string;

/** Told of every record as it is made, with the accessibility tree of the screen on top at that moment. Records are not changed. */
export type RecordObserver = (record: StepRecord, tree: (text: TextOf) => ViewEntry[]) => void;

/** The reference semantics of a feature IR: runs one scenario and records every step. */
export class Interpreter {
  private readonly cel: Cel;
  private stack: Instance[] = [];
  private answers: Obj[] = [];
  private calls: StepRecord["calls"] = [];
  private dispatches = 0;

  constructor(
    private readonly ws: Workspace,
    private readonly file: IrFile,
    /** Only for the random walks: answers a call the scenario does not script. Written scenarios never have one. */
    private readonly draw?: Draw,
    /** Only for the view tests: sees each record and the tree of its screen. */
    private readonly observe?: RecordObserver,
  ) {
    this.cel = new Cel(ws.resolver(file));
  }

  private get feature(): Obj {
    return this.file.data;
  }

  private fail(message: string): never {
    throw new ScenarioFailure(message);
  }

  private eval(expr: string, scope: Scope, values: Obj, what: string): unknown {
    try {
      return this.cel.evaluate(expr, scope, values);
    } catch (error) {
      if (error instanceof CelError) this.fail(`${what}: ${expr}: ${error.message}`);
      throw error;
    }
  }

  private evalMap(map: unknown, scope: Scope, values: Obj, what: string): Obj {
    const out: Obj = {};
    for (const [name, expr] of Object.entries((map ?? {}) as Obj)) out[name] = this.eval(expr as string, scope, values, `${what}.${name}`);
    return out;
  }

  private mustConform(value: unknown, type: string, what: string): void {
    const problem = this.cel.conforms(value, type);
    if (problem) this.fail(`${what}: ${problem}`);
  }

  private screen(id: string): Obj {
    const screen = asArray<Obj>(this.feature["screens"]).find((s) => s["id"] === id);
    return screen ?? this.fail(`there is no screen ${id}`);
  }

  private values(instance: Instance, withDerived = true): Obj {
    const base: Obj = { state: instance.state, ...instance.params, ...instance.fields };
    if (!withDerived) return base;
    return { ...base, ...this.derived(instance) };
  }

  private derived(instance: Instance): Obj {
    const scope = screenScope(instance.screen, false);
    const base = this.values(instance, false);
    const out: Obj = {};
    for (const field of asArray<Obj>(instance.screen["viewState"]["derived"])) {
      const value = this.eval(field["expr"], scope, base, `derived field ${field["id"]}`);
      this.mustConform(value, field["type"], `derived field ${field["id"]}`);
      out[field["id"]] = value;
    }
    return out;
  }

  private open(screenId: string, params: Obj): void {
    const screen = this.screen(screenId);
    const declared = asArray<Obj>(screen["params"]);
    for (const param of declared) {
      if (!(param["id"] in params)) this.fail(`the screen ${screenId} is opened without the parameter ${param["id"]}`);
      this.mustConform(params[param["id"]], param["type"], `parameter ${param["id"]} of ${screenId}`);
    }
    for (const name of Object.keys(params)) {
      if (!declared.some((p) => p["id"] === name)) this.fail(`the screen ${screenId} has no parameter ${name}`);
    }
    const viewState = screen["viewState"] as Obj;
    const paramScope = fieldScope(declared);
    const fields: Obj = {};
    for (const field of asArray<Obj>(viewState["fields"])) {
      fields[field["id"]] = this.eval(field["initial"], paramScope, params, `initial value of ${field["id"]}`);
      this.mustConform(fields[field["id"]], field["type"], `initial value of ${field["id"]}`);
    }
    const instance: Instance = { screen, params, state: viewState["initial"], fields };
    this.stack.push(instance);
    this.perform(this.entryEffects(instance));
  }

  private entryEffects(instance: Instance): Effect[] {
    const state = asArray<Obj>(instance.screen["viewState"]["states"]).find((s) => s["id"] === instance.state);
    return this.resolveEffects(instance, state?.["entry"], screenScope(instance.screen), this.values(instance));
  }

  private resolveEffects(instance: Instance, effects: unknown, scope: Scope, values: Obj): Effect[] {
    return asArray<Obj>(effects).map((effect): Effect => {
      if ("run" in effect) {
        return {
          kind: "run",
          instance,
          useCase: effect["run"],
          args: this.evalMap(effect["with"], scope, values, `arguments of ${effect["run"]}`),
          ...(effect["onSuccess"] ? { onSuccess: effect["onSuccess"] } : {}),
          ...(effect["onFailure"] ? { onFailure: effect["onFailure"] } : {}),
        };
      }
      const route = asArray<Obj>(this.feature["navigation"]["routes"]).find((r) => r["id"] === effect["navigate"]);
      if (!route) this.fail(`there is no route ${effect["navigate"]}`);
      if (route["from"] !== instance.screen["id"]) this.fail(`the route ${route["id"]} does not start at ${instance.screen["id"]}`);
      const arrive = route["onArrive"] as Obj | undefined;
      return {
        kind: "navigate",
        instance,
        route,
        params: this.evalMap(route["params"], scope, values, `parameters of the route ${route["id"]}`),
        ...(arrive ? { arrive: { event: arrive["event"], args: this.evalMap(arrive["with"], scope, values, `arguments of ${arrive["event"]}`) } } : {}),
      };
    });
  }

  private perform(effects: Effect[]): void {
    for (const effect of effects) {
      if (effect.kind === "run") {
        const outcome = this.runUseCase(effect.useCase, effect.args);
        if (outcome.ok && effect.onSuccess) this.dispatch(effect.instance, effect.onSuccess, { result: outcome.value });
        if (!outcome.ok && effect.onFailure) this.dispatch(effect.instance, effect.onFailure, { error: outcome.error });
      } else if (effect.route["kind"] === "push") {
        this.open(effect.route["to"], effect.params);
      } else {
        if (this.stack[this.stack.length - 1] !== effect.instance) this.fail(`the route ${effect.route["id"]} goes back from a screen that is not on top`);
        this.stack.pop();
        const below = this.stack[this.stack.length - 1];
        if (!below) continue;
        if (below.screen["id"] !== effect.route["to"]) this.fail(`the route ${effect.route["id"]} goes back to ${effect.route["to"]}, but ${below.screen["id"]} is below`);
        if (effect.arrive) this.dispatch(below, effect.arrive.event, effect.arrive.args);
      }
    }
  }

  /** Sends an event to the machine of a screen. */
  private dispatch(instance: Instance, eventId: string, args: Obj): void {
    if (++this.dispatches > MAX_DISPATCHES) this.fail(`more than ${MAX_DISPATCHES} events in one scenario: the machines do not settle`);
    const machine = instance.screen["viewState"] as Obj;
    const event = eventOf(machine, eventId) ?? this.fail(`the screen ${instance.screen["id"]} has no event ${eventId}`);
    const params = asArray<Obj>(event["params"]);
    for (const param of params) {
      if (!(param["id"] in args)) this.fail(`the event ${eventId} is sent without the parameter ${param["id"]}`);
      this.mustConform(args[param["id"]], param["type"], `parameter ${param["id"]} of ${eventId}`);
    }
    for (const name of Object.keys(args)) {
      if (!params.some((p) => p["id"] === name)) this.fail(`the event ${eventId} has no parameter ${name}`);
    }
    if (isTerminal(machine, instance.state)) return;

    const scope = { ...screenScope(instance.screen), ...fieldScope(params) };
    const values = { ...this.values(instance), ...args };
    const candidates = asArray<Obj>(machine["transitions"]).filter((t) => t["event"] === eventId && statesOf(t).includes(instance.state));
    const transition = candidates.find((t) => t["guard"] === undefined || this.eval(t["guard"], scope, values, `guard of ${t["id"]}`) === true);
    if (!transition) {
      if (candidates.length === 0 && !isIgnored(machine, instance.state, eventId)) {
        this.fail(`the screen ${instance.screen["id"]} neither handles nor ignores ${eventId} in the state ${instance.state}`);
      }
      return;
    }

    const assigned = this.evalMap(transition["assign"], scope, values, `assignment of ${transition["id"]}`);
    const effects = this.resolveEffects(instance, transition["effects"], scope, values);
    for (const [name, value] of Object.entries(assigned)) {
      const field = asArray<Obj>(machine["fields"]).find((f) => f["id"] === name) ?? this.fail(`${transition["id"]} assigns ${name}, which is not a field`);
      this.mustConform(value, field["type"], `${transition["id"]} assigns ${name}`);
      instance.fields[name] = value;
    }
    const changed = transition["to"] !== instance.state;
    instance.state = transition["to"];
    if (changed) effects.push(...this.entryEffects(instance));
    this.perform(effects);
  }

  private operation(ref: string): { port: IrFile; operation: Obj } {
    const { alias, name } = splitRef(ref);
    const port = alias ? this.ws.provider(this.file, alias) : undefined;
    const operation = asArray<Obj>(port?.data["operations"]).find((o) => o["id"] === name);
    if (!port || !operation) this.fail(`there is no operation ${ref}`);
    return { port, operation };
  }

  private callPort(ref: string, args: Obj, errors: Obj): Outcome {
    const { port, operation } = this.operation(ref);
    const cel = new Cel(this.ws.resolver(port));
    const scope = fieldScope(operation["input"]);
    const check = (expr: string, s: Scope, v: Obj, what: string): unknown => {
      try {
        return cel.evaluate(expr, s, v);
      } catch (error) {
        if (error instanceof CelError) this.fail(`${what}: ${expr}: ${error.message}`);
        throw error;
      }
    };
    for (const input of asArray<Obj>(operation["input"])) {
      const problem = cel.conforms(args[input["id"]], input["type"]);
      if (problem) this.fail(`argument ${input["id"]} of ${ref}: ${problem}`);
    }
    for (const pre of asArray<Obj>(operation["preconditions"])) {
      if (check(pre["expr"], scope, args, `precondition ${pre["id"]} of ${ref}`) !== true) this.fail(`${ref} is called against its precondition ${pre["id"]}`);
    }
    let answer = this.answers.shift();
    if (!answer && this.draw) {
      const valid = (result: unknown): boolean => {
        if (cel.conforms(result, operation["output"])) return false;
        const postScope = { ...scope, result: operation["output"] };
        return asArray<Obj>(operation["postconditions"]).every((post) => {
          try {
            return cel.evaluate(post["expr"], postScope, { ...args, result }) === true;
          } catch {
            return false;
          }
        });
      };
      answer = this.draw({ ref, port, operation, args, valid });
    }
    if (!answer) this.fail(`${ref} is called and the scenario has no answer left`);
    if (answer["operation"] !== ref) this.fail(`${ref} is called, but the next answer of the scenario is for ${answer["operation"]}`);
    for (const expr of asArray<string>(answer["expect"])) {
      if (check(expr, scope, args, `expectation on ${ref}`) !== true) this.fail(`${ref} is called with arguments that do not satisfy ${expr}`);
    }
    if (answer["fails"] !== undefined) {
      const error = answer["fails"] as string;
      if (!asArray(operation["errors"]).includes(error)) this.fail(`${ref} cannot fail with ${error}`);
      const mapped = errors[error] ?? this.fail(`the call of ${ref} does not map the error ${error}`);
      this.calls.push({ operation: ref, args, fails: error });
      return { ok: false, error: mapped };
    }
    const result = check(answer["returns"], {}, {}, `answer of ${ref}`);
    const problem = cel.conforms(result, operation["output"]);
    if (problem) this.fail(`answer of ${ref}: ${problem}`);
    const postScope = { ...scope, result: operation["output"] };
    for (const post of asArray<Obj>(operation["postconditions"])) {
      if (check(post["expr"], postScope, { ...args, result }, `postcondition ${post["id"]} of ${ref}`) !== true) {
        this.fail(`the answer of ${ref} breaks its postcondition ${post["id"]}`);
      }
    }
    this.calls.push({ operation: ref, args, returns: result });
    return { ok: true, value: result };
  }

  /** Whether a value satisfies every invariant of its type. */
  private invariantsHold(value: unknown, typeRef: string): boolean {
    if (this.cel.conforms(value, typeRef)) return false;
    const type = parseType(typeRef);
    if (type?.kind !== "named") return true;
    const def = this.ws.resolver(this.file)(type);
    if (!def) this.fail(`unknown type ${typeRef}`);
    const cel = new Cel(def.resolve);
    const name = subjectName(def.id);
    return asArray<Obj>(def.invariants).every((invariant) => {
      try {
        return cel.evaluate(invariant["expr"], { [name]: def.id }, { [name]: value }) === true;
      } catch (error) {
        if (error instanceof CelError) this.fail(`invariant ${invariant["id"]} of ${def.id}: ${error.message}`);
        throw error;
      }
    });
  }

  private applyMachine(ref: string, eventId: string, entity: unknown, what: string): Outcome {
    const { alias, name } = splitRef(ref);
    const owner = alias ? this.ws.provider(this.file, alias) : this.file;
    const machine = asArray<Obj>(owner?.data["stateMachines"]).find((m) => m["id"] === name);
    if (!owner || !machine) this.fail(`there is no state machine ${ref}`);
    const subject = machine["subject"] as Obj;
    const problem = new Cel(this.ws.resolver(owner)).conforms(entity, subject["type"]);
    if (problem) this.fail(`${what}: ${problem}`);
    const state = (entity as Obj)[subject["field"]] as string;
    if (isTerminal(machine, state)) return { ok: false, error: "" };
    const cel = new Cel(this.ws.resolver(owner));
    const variable = subjectName(subject["type"]);
    const transition = asArray<Obj>(machine["transitions"])
      .filter((t) => t["event"] === eventId && statesOf(t).includes(state))
      .find((t) => t["guard"] === undefined || cel.evaluate(t["guard"], { [variable]: subject["type"] }, { [variable]: entity }) === true);
    if (!transition) return { ok: false, error: "" };
    return { ok: true, value: { ...(entity as Obj), [subject["field"]]: transition["to"] } };
  }

  private runUseCase(id: string, args: Obj): Outcome {
    const useCase = asArray<Obj>(this.feature["useCases"]).find((u) => u["id"] === id) ?? this.fail(`there is no use case ${id}`);
    const scope: Scope = fieldScope(useCase["input"]);
    const values: Obj = {};
    for (const input of asArray<Obj>(useCase["input"])) {
      if (!(input["id"] in args)) this.fail(`${id} is run without the input ${input["id"]}`);
      this.mustConform(args[input["id"]], input["type"], `input ${input["id"]} of ${id}`);
      values[input["id"]] = args[input["id"]];
    }
    const inputScope = { ...scope };
    const inputValues = { ...values };
    for (const pre of asArray<Obj>(useCase["preconditions"])) {
      if (this.eval(pre["expr"], scope, values, `precondition ${pre["id"]} of ${id}`) !== true) this.fail(`${id} is run against its precondition ${pre["id"]}`);
    }
    const declared = asArray<string>(useCase["errors"]);
    const end = (error: string, step: Obj): Outcome => {
      if (!declared.includes(error)) this.fail(`the step ${step["id"]} of ${id} ends with ${error}, which the use case does not declare`);
      return { ok: false, error };
    };
    for (const step of asArray<Obj>(useCase["steps"])) {
      const what = `step ${step["id"]} of ${id}`;
      if (step["check"]) {
        const check = step["check"] as Obj;
        const holds =
          check["expr"] !== undefined
            ? this.eval(check["expr"], scope, values, what) === true
            : this.invariantsHold(this.eval(check["value"], scope, values, what), check["type"]);
        if (!holds) return end(check["else"], step);
      } else if (step["let"]) {
        const binding = step["let"] as Obj;
        const value = this.eval(binding["value"], scope, values, what);
        this.mustConform(value, binding["type"], what);
        scope[binding["name"]] = binding["type"];
        values[binding["name"]] = value;
      } else if (step["call"]) {
        const call = step["call"] as Obj;
        const outcome = this.callPort(call["operation"], this.evalMap(call["with"], scope, values, what), (call["errors"] ?? {}) as Obj);
        if (!outcome.ok) return end(outcome.error, step);
        if (call["as"]) {
          scope[call["as"]] = this.portOutput(call["operation"]);
          values[call["as"]] = outcome.value;
        }
      } else if (step["apply"]) {
        const apply = step["apply"] as Obj;
        const entity = this.eval(apply["to"], scope, values, what);
        const outcome = this.applyMachine(apply["machine"], apply["event"], entity, what);
        if (!outcome.ok) return end(apply["else"], step);
        scope[apply["as"]] = this.machineSubject(apply["machine"]);
        values[apply["as"]] = outcome.value;
      } else if (step["return"] !== undefined) {
        const result = this.eval(step["return"], scope, values, what);
        this.mustConform(result, useCase["output"], `result of ${id}`);
        const postScope = { ...inputScope, result: useCase["output"] };
        for (const post of asArray<Obj>(useCase["postconditions"])) {
          if (this.eval(post["expr"], postScope, { ...inputValues, result }, `postcondition ${post["id"]} of ${id}`) !== true) {
            this.fail(`${id} ends against its postcondition ${post["id"]}`);
          }
        }
        return { ok: true, value: result };
      }
    }
    return this.fail(`${id} ends without a result`);
  }

  /** The type of an operation's output, as this feature names it. */
  private portOutput(ref: string): string {
    return qualify(this.ws, this.file, splitRef(ref).alias, this.operation(ref).operation["output"]);
  }

  private machineSubject(ref: string): string {
    const { alias, name } = splitRef(ref);
    const owner = alias ? this.ws.provider(this.file, alias) : this.file;
    const machine = asArray<Obj>(owner?.data["stateMachines"]).find((m) => m["id"] === name);
    return alias ? `${alias}.${machine?.["subject"]["type"]}` : machine?.["subject"]["type"];
  }

  /** The IDs of the visible nodes of a screen, in document order. */
  visibleNodes(instance: Instance): string[] {
    const scope = screenScope(instance.screen);
    const values = this.values(instance);
    const visible: string[] = [];
    const visit = (nodes: unknown, itemScope: Scope, itemValues: Obj[]): void => {
      for (const node of asArray<Obj>(nodes)) {
        // Under a list, a node is visible when it is for at least one item.
        const contexts = itemValues.filter(
          (item) => node["visibleWhen"] === undefined || this.eval(node["visibleWhen"], { ...scope, ...itemScope }, { ...values, ...item }, `visibleWhen of ${node["id"]}`) === true,
        );
        if (contexts.length === 0) continue;
        visible.push(node["id"]);
        if (!node["children"]) continue;
        if (node["kind"] === "list") {
          const items = node["items"] as Obj;
          const inner: Obj[] = [];
          for (const context of contexts) {
            const list = this.eval(items["in"], { ...scope, ...itemScope }, { ...values, ...context }, `items of ${node["id"]}`);
            for (const item of asArray(list)) inner.push({ ...context, [items["as"]]: item });
          }
          visit(node["children"], { ...itemScope, [items["as"]]: "dyn" }, inner);
        } else {
          visit(node["children"], itemScope, contexts);
        }
      }
    };
    visit(instance.screen["view"]["nodes"], {}, [{}]);
    return visible;
  }

  /** The accessibility tree of a screen: every visible node in reading order, one entry per item under a list. */
  accessibilityTree(instance: Instance, text: TextOf): ViewEntry[] {
    const scope = screenScope(instance.screen);
    const values = this.values(instance);
    const out: ViewEntry[] = [];
    const visit = (nodes: unknown, itemScope: Scope, context: Obj, item?: string): void => {
      for (const node of asArray<Obj>(nodes)) {
        const s = { ...scope, ...itemScope };
        const v = { ...values, ...context };
        if (node["visibleWhen"] !== undefined && this.eval(node["visibleWhen"], s, v, `visibleWhen of ${node["id"]}`) !== true) continue;
        const kind = node["kind"] as string;
        const entry: ViewEntry = { id: node["id"], ...(item !== undefined ? { item } : {}), kind, ...(node["role"] ? { role: node["role"] } : {}) };
        const a11y = node["accessibility"] as Obj | undefined;
        if (a11y?.["label"]) entry.label = text(a11y["label"], this.evalMap(a11y["labelArgs"], s, v, `label of ${node["id"]}`));
        else if (node["text"] && kind !== "list" && kind !== "group") entry.label = text(node["text"], this.evalMap(node["args"], s, v, `text of ${node["id"]}`));
        else if (kind === "text" && node["value"] !== undefined) {
          const value = this.eval(node["value"], s, v, `value of ${node["id"]}`);
          entry.label = typeof value === "string" ? value : JSON.stringify(value);
        }
        if (kind === "action" || kind === "input") entry.enabled = node["enabledWhen"] === undefined || this.eval(node["enabledWhen"], s, v, `enabledWhen of ${node["id"]}`) === true;
        out.push(entry);
        if (!node["children"]) continue;
        if (kind === "list") {
          const items = node["items"] as Obj;
          for (const each of asArray(this.eval(items["in"], s, v, `items of ${node["id"]}`))) {
            const inner = { ...context, [items["as"]]: each };
            const key = this.eval(items["key"], { ...s, [items["as"]]: "dyn" }, { ...v, [items["as"]]: each }, `key of ${node["id"]}`);
            visit(node["children"], { ...itemScope, [items["as"]]: "dyn" }, inner, typeof key === "string" ? key : JSON.stringify(key));
          }
        } else {
          visit(node["children"], itemScope, context, item);
        }
      }
    };
    visit(instance.screen["view"]["nodes"], {}, {});
    return out;
  }

  private record(step: number, action: StepRecord["action"]): StepRecord {
    const top = this.stack[this.stack.length - 1] ?? this.fail("no screen is open");
    const record: StepRecord = {
      step,
      action,
      stack: this.stack.map((i) => i.screen["id"]),
      screen: top.screen["id"],
      state: top.state,
      viewState: structuredClone(top.fields),
      derived: this.derived(top),
      visible: this.visibleNodes(top),
      calls: this.calls,
    };
    this.calls = [];
    this.observe?.(record, (text) => this.accessibilityTree(top, text));
    return record;
  }

  run(scenario: Obj): ScenarioResult {
    const records: StepRecord[] = [];
    let at = -1;
    this.stack = [];
    this.calls = [];
    this.dispatches = 0;
    this.answers = asArray<Obj>(scenario["ports"]).map((a) => ({ ...a }));
    try {
      const start = scenario["start"] as Obj;
      const entry = start["entry"] !== undefined ? asArray<Obj>(this.feature["navigation"]["entries"]).find((e) => e["id"] === start["entry"]) : undefined;
      if (start["entry"] !== undefined && !entry) this.fail(`there is no entry ${start["entry"]}`);
      const screenId = entry ? entry["screen"] : start["screen"];
      const params = this.evalMap(start["with"], {}, {}, "start");
      this.open(screenId, params);
      records.push(this.record(0, { kind: "start", screen: screenId, params }));

      const steps = asArray<Obj>(scenario["steps"]);
      for (at = 0; at < steps.length; at++) {
        const step = steps[at]!;
        const top = this.stack[this.stack.length - 1] ?? this.fail("no screen is open");
        if (step["send"] !== undefined) {
          const args = this.evalMap(step["with"], screenScope(top.screen), this.values(top), `arguments of ${step["send"]}`);
          this.dispatch(top, step["send"], args);
          records.push(this.record(at + 1, { kind: "send", event: step["send"], args }));
          continue;
        }
        const expect = step["expect"] as Obj;
        const record = this.record(at + 1, { kind: "expect" });
        if (record.screen !== expect["screen"]) this.fail(`the screen on top is ${record.screen}, expected ${expect["screen"]}`);
        if (record.state !== expect["state"]) this.fail(`the state of ${record.screen} is ${record.state}, expected ${expect["state"]}`);
        for (const expr of asArray<string>(expect["where"])) {
          if (this.eval(expr, screenScope(top.screen), this.values(top), "expectation") !== true) this.fail(`${expr} does not hold`);
        }
        for (const node of asArray<string>(expect["visible"])) if (!record.visible.includes(node)) this.fail(`the node ${node} is not visible`);
        for (const node of asArray<string>(expect["hidden"])) if (record.visible.includes(node)) this.fail(`the node ${node} is visible`);
        records.push(record);
      }
      at = -1;
      if (this.answers.length > 0) this.fail(`${this.answers.length} answer(s) of the scenario were never used, the first for ${this.answers[0]!["operation"]}`);
      return { id: scenario["id"], ok: true, records };
    } catch (error) {
      if (!(error instanceof ScenarioFailure)) throw error;
      return { id: scenario["id"], ok: false, failure: { step: at, message: error.message }, records };
    }
  }
}

/** A type reference of a provider, as a file that requires it under an alias names it. */
export function qualify(ws: Workspace, file: IrFile, alias: string | undefined, ref: string): string {
  if (!alias) return ref;
  const provider = ws.provider(file, alias);
  if (!provider) return ref;
  const rewrite = (text: string): string => {
    const type = parseType(text);
    if (!type) return text;
    switch (type.kind) {
      case "list":
        return `list<${rewrite(text.slice(5, -1))}>`;
      case "named": {
        if (!type.alias) return `${alias}.${type.name}`;
        // A type of the provider's own provider: the same IR under this file's alias for it.
        const target = ws.requirement(provider, type.alias)?.["ir"];
        const mine = asArray<Obj>(file.data["requires"]).find((r) => r["ir"] === target);
        return mine ? `${mine["as"]}.${type.name}` : text;
      }
      default:
        return text;
    }
  };
  return rewrite(ref);
}

export function runScenarios(ws: Workspace, file: IrFile): ScenarioResult[] {
  return asArray<Obj>(file.data["scenarios"]).map((scenario) => new Interpreter(ws, file).run(scenario));
}
