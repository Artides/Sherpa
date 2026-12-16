import { existsSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { ENGINE_ROOT } from "./ir/validate.js";

/**
 * The engine's clock (S0-15, 0174). Real time, unless a test run set it with `--now <ISO>` or `SHERPA_NOW`: the clock then
 * stands at that instant for the whole process (0195), as the in-process tests' `session.now` always has, so that two runs of
 * the same commands write the same records. In-process callers that pass their own `now` are not affected.
 */
let fixed: number | undefined;

/** What the engine takes as "now". */
export function clockNow(): Date {
  return new Date(fixed ?? Date.now());
}

/** Whether the clock was set in this process. */
export function clockShifted(): boolean {
  return fixed !== undefined;
}

/** Sets the clock at `iso`, where it stands. Throws on a text that is not a date. */
export function setClock(iso: string): void {
  const at = Date.parse(iso);
  if (!Number.isFinite(at)) throw new Error(`--now takes an ISO date or time, such as 2026-12-15 or 2026-12-15T10:00:00Z, not "${iso}"`);
  fixed = at;
}

/** Back to real time (for tests of this module). */
export function resetClock(): void {
  fixed = undefined;
}

/**
 * Why a shifted clock is refused on this run, or nothing. It is a test facility (0174): accepted only when the models are a
 * recording (`SHERPA_RECORDING`), and never on the engine's own sample, so nobody can backdate an act on it.
 */
export function clockRefusal(root: string, env: NodeJS.ProcessEnv = process.env): string | undefined {
  if (!env["SHERPA_RECORDING"]) return "--now is a test facility: it is accepted only with SHERPA_RECORDING set (the models answered from a recording)";
  const sample = join(ENGINE_ROOT, "examples", "notes");
  if (existsSync(root) && existsSync(sample) && realpathSync(root) === realpathSync(sample)) return "--now is refused on the engine's own sample: run it on a copy";
  return undefined;
}
