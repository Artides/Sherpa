import { runCostUsd } from "../metrics.js";
import { spawn } from "node:child_process";
import type { Exec } from "../generate/adapter.js";
import type { GateContext } from "../gates/gate.js";
import type { Provider } from "../model/types.js";
import type { Obj } from "../util.js";
import { clockNow } from "../clock.js";

/**
 * What the steps of a Change run with (M13, 0114): the engine's session, a signal that cancels a step between its parts and
 * kills the tool it runs, and a listener of its progress. The integrator maps `rpc.cancel` to the signal and the progress to
 * an RPC event.
 */
export interface ChangeSession {
  root: string;
  provider?: Provider;
  runId?: string;
  now?: () => Date;
  sleep?: (ms: number) => Promise<void>;
  exec?: Exec;
  onEvent?: (entry: Obj) => void;
  evaluating?: boolean;
  cold?: boolean;
  /** Cancels the step: checked between its parts, and passed to every tool it runs. A model call in progress finishes. */
  signal?: AbortSignal;
  /** Told each part of a step as it starts. */
  onProgress?: (progress: Progress) => void;
}

export interface Progress {
  event: "progress";
  change: string;
  step: string;
  /** Parts done before this one, and the parts the step has, as far as it knows them. */
  done: number;
  of: number;
  what: string;
  at: string;
  /** What the flow has spent so far, in dollars at the config's prices, its staged runs included (S1-16, OD-11). */
  spentUsd: number;
}

export class ChangeCancelled extends Error {}

/** Opens the context of a gate for a session: the API's `contextOf`, given by the caller so this module does not import the API. */
export type Opener = (session: ChangeSession) => Promise<GateContext>;

/** The parts of a step, told as they start; the signal is read before each. */
export class Steps {
  private done = 0;

  constructor(
    private readonly session: ChangeSession,
    private readonly change: string,
    private readonly step: string,
    private of: number,
    /** The copy a step works in, whose run log is not yet the project's: its spending counts too. */
    private readonly copy?: string,
  ) {}

  /** Before a part: stops when the step is cancelled, then tells who listens. */
  next(what: string, part = this.step): void {
    if (this.session.signal?.aborted) throw new ChangeCancelled(`${this.change}: ${this.step} was cancelled before ${what}; the Change stays at its last step done`);
    if (this.done >= this.of) this.of = this.done + 1;
    const spentUsd = Number((runCostUsd(this.session.root, this.change) + (this.copy ? runCostUsd(this.copy, this.change) : 0)).toFixed(6));
    const progress: Progress = { event: "progress", change: this.change, step: part, done: this.done, of: this.of, what, at: (this.session.now?.() ?? clockNow()).toISOString(), spentUsd };
    this.done += 1;
    this.session.onProgress?.(progress);
    this.session.onEvent?.(progress as unknown as Obj);
  }

  /** Waits for a part; when the step was cancelled meanwhile, whatever the part gave, the step stops there. */
  async guard<T>(part: Promise<T>): Promise<T> {
    try {
      const value = await part;
      if (this.session.signal?.aborted) throw new ChangeCancelled(`${this.change}: ${this.step} was cancelled; the Change stays at its last step done`);
      return value;
    } catch (error) {
      if (this.session.signal?.aborted && !(error instanceof ChangeCancelled)) throw new ChangeCancelled(`${this.change}: ${this.step} was cancelled (${(error as Error).message}); the Change stays at its last step done`);
      throw error;
    }
  }

  /** The last check, after the last part. */
  end(): void {
    if (this.session.signal?.aborted) throw new ChangeCancelled(`${this.change}: ${this.step} was cancelled; the Change stays at its last step done`);
  }
}

/** A tool run that a cancelled step kills: the session's own runner when it has one (tests), else a process the signal ends. */
export function cancellable(exec: Exec | undefined, signal: AbortSignal | undefined): Exec | undefined {
  if (!signal) return exec;
  if (exec) {
    return async (program, args, options) => {
      if (signal.aborted) throw new ChangeCancelled(`cancelled before ${program} ran`);
      return exec(program, args, options);
    };
  }
  return (program, args, options) =>
    new Promise((done, fail) => {
      if (signal.aborted) return fail(new ChangeCancelled(`cancelled before ${program} ran`));
      let output = "";
      let timedOut = false;
      const child = spawn(program, args, { cwd: options.cwd, stdio: ["ignore", "pipe", "pipe"], signal });
      const timer = setTimeout(() => {
        timedOut = true;
        child.kill("SIGKILL");
      }, options.timeoutMs);
      child.stdout.on("data", (d) => (output += d));
      child.stderr.on("data", (d) => (output += d));
      child.on("error", (error) => {
        clearTimeout(timer);
        if (signal.aborted) fail(new ChangeCancelled(`${program} was cancelled`));
        else done({ code: null, output: `${program} could not start: ${error.message}`, timedOut });
      });
      child.on("close", (code) => {
        clearTimeout(timer);
        if (signal.aborted) fail(new ChangeCancelled(`${program} was cancelled`));
        else done({ code, output, timedOut });
      });
    });
}

/** The cost caps of a Change (6.2): the high-risk pair when its IR is high risk and the configuration has them. */
export function capsOf(config: Obj | undefined, highRisk: boolean): { soft: number; hard: number } | undefined {
  const caps = ((config?.["budgets"] ?? {}) as Obj)["change"] as Obj | undefined;
  if (!caps) return undefined;
  return highRisk && caps["softHighRisk"] !== undefined ? { soft: caps["softHighRisk"], hard: caps["hardHighRisk"] ?? caps["hard"] } : { soft: caps["soft"], hard: caps["hard"] };
}
