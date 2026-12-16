import { createHash } from "node:crypto";

/** JSON with object keys in sorted order: the same value always gives the same text. */
export function canonicalJson(value: unknown): string {
  return JSON.stringify(sortKeys(value));
}

function sortKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortKeys);
  if (typeof value === "bigint") return Number(value);
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const key of Object.keys(value as object).sort()) {
      const v = (value as Record<string, unknown>)[key];
      if (v !== undefined) out[key] = sortKeys(v);
    }
    return out;
  }
  return value;
}

/**
 * Orders two strings by code point, which is UTF-8 byte order: the same on every machine and locale, unlike
 * `localeCompare` (S0-10), and the order the Rust engine uses for every sort a result shows (S7-R0-07). It differs from
 * JavaScript's default `sort()` (UTF-16 code units) only between a character above U+FFFF and one in U+E000–U+FFFF.
 * `canonicalJson` keeps UTF-16 key order, so hashes do not change (OD-31).
 */
export function compareText(a: string, b: string): number {
  const x = [...a];
  const y = [...b];
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const d = x[i]!.codePointAt(0)! - y[i]!.codePointAt(0)!;
    if (d !== 0) return d < 0 ? -1 : 1;
  }
  return x.length === y.length ? 0 : x.length < y.length ? -1 : 1;
}

export function sha256(text: string | Uint8Array): string {
  return `sha256:${createHash("sha256").update(text).digest("hex")}`;
}

export function hashOf(value: unknown): string {
  return sha256(canonicalJson(value));
}

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export type Obj = Record<string, any>;

export function asArray<T = any>(value: unknown): T[] {
  return Array.isArray(value) ? (value as T[]) : [];
}

export function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}

/** Compares semantic versions; negative when a is lower than b. */
export function compareVersions(a: string, b: string): number {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}

/** Whether a version satisfies an exact version, `^x.y.z` or `~x.y.z`. */
export function satisfies(version: string, range: string): boolean {
  const op = range.startsWith("^") || range.startsWith("~") ? range.charAt(0) : "";
  const base = op ? range.slice(1) : range;
  if (op === "") return compareVersions(version, base) === 0;
  if (compareVersions(version, base) < 0) return false;
  const [vMajor = 0, vMinor = 0] = version.split(".").map(Number);
  const [bMajor = 0, bMinor = 0] = base.split(".").map(Number);
  if (op === "~") return vMajor === bMajor && vMinor === bMinor;
  // Caret: the leftmost non-zero part must not change.
  if (bMajor > 0) return vMajor === bMajor;
  return vMajor === 0 && vMinor === bMinor;
}
