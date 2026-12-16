import { existsSync, mkdirSync, mkdtempSync } from "node:fs";

/**
 * The engine's randomness (S7-R0-04, 0190). Unseeded, it is the system's. With `SHERPA_SEED=<n>` (a test facility, accepted
 * on the same terms as `--now`), every random value the engine draws comes from SplitMix64 seeded with `n`, so two runs with
 * one seed give identical trees, and the Rust engine, which implements the same generator, gives the same values.
 *
 * SplitMix64 (Steele, Lea, Flood 2014), on unsigned 64-bit integers:
 *   state = state + 0x9E3779B97F4A7C15
 *   z = state
 *   z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
 *   z = (z ^ (z >> 27)) * 0x94D049BB133111EB
 *   return z ^ (z >> 31)
 * A temporary folder's suffix is 6 characters, each `ALPHABET[next() % 36]`.
 */
const MASK = (1n << 64n) - 1n;
const ALPHABET = "0123456789abcdefghijklmnopqrstuvwxyz";
let state: bigint | undefined;

/** Seeds the generator; `undefined` goes back to the system's randomness. Throws on a seed that is not a whole number. */
export function setSeed(seed: string | undefined): void {
  if (seed === undefined || seed === "") {
    state = undefined;
    return;
  }
  if (!/^\d+$/.test(seed)) throw new Error(`SHERPA_SEED takes a whole number, not "${seed}"`);
  state = BigInt(seed) & MASK;
}

/** Whether a seed is in force. */
export function seeded(): boolean {
  return state !== undefined;
}

/** The next 64-bit value of the seeded generator. */
export function next(): bigint {
  if (state === undefined) throw new Error("the generator is not seeded");
  state = (state + 0x9e3779b97f4a7c15n) & MASK;
  let z = state;
  z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & MASK;
  z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & MASK;
  return z ^ (z >> 31n);
}

/** A new empty folder named `<prefix><6 characters>`: random, or drawn from the seed. */
export function tempFolder(prefix: string): string {
  if (state === undefined) return mkdtempSync(prefix);
  for (;;) {
    let suffix = "";
    for (let i = 0; i < 6; i++) suffix += ALPHABET[Number(next() % 36n)];
    const path = `${prefix}${suffix}`;
    if (existsSync(path)) continue;
    mkdirSync(path, { recursive: true });
    return path;
  }
}
