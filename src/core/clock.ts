import { existsSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { ENGINE_ROOT } from "./ir/validate.js";

/**
 * The engine's clock (S0-15, 0174). Real time, unless a test run shifted it with `--now <ISO>` or `SHERPA_NOW`: the clock then
 * starts at that instant and keeps running, so the order of what is written stays the order it was written in. In-process
 * callers that pass their own `now` (the tests' `session.now`) are not affected.
 */
let offset = 0;

/** What the engine takes as "now". */
export function clockNow(): Date {
  return new Date(Date.now() + offset);
}

/** Whether the clock was shifted in this process. */
export function clockShifted(): boolean {
  return offset !== 0;
}

/** Starts the clock at `iso`. Throws on a text that is not a date. */
export function setClock(iso: string): void {
  const at = Date.parse(iso);
  if (!Number.isFinite(at)) throw new Error(`--now takes an ISO date or time, such as 2026-12-15 or 2026-12-15T10:00:00Z, not "${iso}"`);
  offset = at - Date.now();
}

/** Back to real time (for tests of this module). */
export function resetClock(): void {
  offset = 0;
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
