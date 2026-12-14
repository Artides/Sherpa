import { readFileSync, writeFileSync } from "node:fs";
import { ERROR_DOCS, EVENTS, PROTOCOL, RESERVED, describe, type Param } from "./rpc.js";

/**
 * The generated sections of `docs/protocol.md`, made from the tables of `rpc.ts`. Each sits between
 * `<!-- generated:<name> -->` and `<!-- /generated:<name> -->`; the text around them is written by hand.
 */

const cell = (s: string) => s.replace(/\|/g, "\\|").replace(/\n/g, " ");
const typeOf = (p: Param) => (p.values ? p.values.map((v) => `\`"${v}"\``).join(" \\| ") : p.type === "strings" ? "string[]" : p.type === "objects" ? "object[]" : p.type === "path" ? "string (path)" : p.type === "id" ? "string \\| number" : p.type);

function methods(): string {
  const table = describe()["methods"] as { name: string; doc: string; cli: string | null; params: Param[]; result: string; reads: boolean; long: boolean; signs: boolean; exit: string; replacedBy?: string }[];
  const families = [...new Set(table.map((m) => m.name.split(".")[0]!))];
  const out: string[] = [`${table.length} methods, protocol ${PROTOCOL}.`, ""];
  out.push("| Method | Kind | Command |", "| --- | --- | --- |");
  for (const m of table) out.push(`| [\`${m.name}\`](#${anchor(m.name)}) | ${kind(m)} | ${m.cli === null ? "—" : `\`sherpa ${cell(m.cli)}\``} |`);
  for (const family of families) {
    out.push("", `### ${family}`);
    for (const m of table.filter((x) => x.name.split(".")[0] === family)) {
      out.push("", `#### <a id="${anchor(m.name)}"></a>\`${m.name}\``, "", `${m.doc}.`, "");
      out.push(`- **Command:** ${m.cli === null ? "none: a method of the protocol itself" : `\`sherpa ${m.cli}\``}`);
      out.push(`- **Kind:** ${kind(m)}`);
      out.push(`- **Result:** ${m.result}`);
      out.push(`- **Exit:** ${m.exit}`);
      if (m.params.length > 0) {
        out.push("", "| Parameter | Type | Required | Meaning |", "| --- | --- | --- | --- |");
        for (const p of m.params) out.push(`| \`${p.name}\` | ${typeOf(p)} | ${p.required ? "yes" : "no"} | ${cell(p.doc)} |`);
      } else out.push("", "No parameters.");
    }
  }
  return out.join("\n");
}

const anchor = (name: string) => `m-${name.replace(/\./g, "-")}`;

function kind(m: { reads: boolean; long: boolean; signs: boolean; replacedBy?: string }): string {
  return [...(m.replacedBy ? [`deprecated: use \`${m.replacedBy}\``] : []), m.reads ? "reads, answered at once" : "writes, in the queue", ...(m.long ? ["long: cancellable, with progress"] : []), ...(m.signs ? ["signs"] : [])].join("; ");
}

function events(): string {
  const out = ["| `type` | When | Carries |", "| --- | --- | --- |"];
  for (const e of EVENTS) out.push(`| \`${e.type}\` | ${cell(e.when)} | ${cell(e.carries)} |`);
  return out.join("\n");
}

function errors(): string {
  const out = ["| Code | Name | When | CLI exit | `data` |", "| --- | --- | --- | --- | --- |"];
  for (const e of ERROR_DOCS) out.push(`| ${e.code} | ${e.name} | ${cell(e.when)} | ${cell(e.exit)} | ${cell(e.data) || "—"} |`);
  return out.join("\n");
}

function reserved(): string {
  const out = ["| Name | What | Arrives with |", "| --- | --- | --- |"];
  for (const [name, by] of Object.entries(RESERVED.methods)) out.push(`| \`${name}\` | method | ${by} |`);
  for (const [name, by] of Object.entries(RESERVED.events)) out.push(`| \`${name}\` | event | ${by} |`);
  for (const [name, by] of Object.entries(RESERVED.params)) out.push(`| \`${name}\` | parameter of every method that does not declare it | ${by} |`);
  return out.join("\n");
}

export const SECTIONS: Record<string, () => string> = { methods, events, errors, reserved };

/** The document with every generated section made again from the tables. */
export function regenerate(text: string): string {
  let out = text;
  for (const [name, make] of Object.entries(SECTIONS)) {
    const open = `<!-- generated:${name} -->`;
    const close = `<!-- /generated:${name} -->`;
    const a = out.indexOf(open);
    const b = out.indexOf(close);
    if (a < 0 || b < a) throw new Error(`the document has no section ${open} … ${close}`);
    out = `${out.slice(0, a + open.length)}\n${make()}\n${out.slice(b)}`;
  }
  return out;
}

export function writeProtocolDoc(path: string): boolean {
  const before = readFileSync(path, "utf8");
  const after = regenerate(before);
  if (after !== before) writeFileSync(path, after);
  return after !== before;
}
