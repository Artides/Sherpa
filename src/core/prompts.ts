import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ENGINE_ROOT } from "./ir/validate.js";

const cache = new Map<string, string>();

/** The text of an engine prompt, from `prompts/`. Prompts are files so that a change to one is a change G0 can see. */
export function prompt(name: string): string {
  let text = cache.get(name);
  if (text === undefined) {
    text = readFileSync(join(ENGINE_ROOT, "prompts", `${name}.md`), "utf8").trim();
    cache.set(name, text);
  }
  return text;
}
