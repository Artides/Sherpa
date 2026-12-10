#!/usr/bin/env node
import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { hasErrors, type Diagnostic } from "../core/diagnostics.js";
import { validateIrFile } from "../core/ir/validate.js";

const USAGE = `sherpa ir check <file or folder>... [--json]

Checks IR files against the JSON Schema of their kind. A folder stands for
every .yaml file below it. Exit status: 0 valid, 1 findings, 2 usage.`;

function irFiles(path: string): string[] {
  if (!statSync(path).isDirectory()) return [path];
  return readdirSync(path, { withFileTypes: true })
    .sort((a, b) => a.name.localeCompare(b.name))
    .flatMap((entry) => {
      const child = join(path, entry.name);
      if (entry.isDirectory()) return irFiles(child);
      return entry.name.endsWith(".yaml") ? [child] : [];
    });
}

function main(argv: string[]): number {
  const json = argv.includes("--json");
  const args = argv.filter((a) => a !== "--json");
  if (args[0] !== "ir" || args[1] !== "check" || args.length < 3) {
    console.error(USAGE);
    return 2;
  }
  let files: string[];
  try {
    files = args.slice(2).flatMap(irFiles);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 2;
  }
  const diagnostics: Diagnostic[] = files.flatMap(validateIrFile);
  if (json) {
    console.log(JSON.stringify({ files, diagnostics }, null, 2));
  } else {
    for (const d of diagnostics) {
      console.log(`${d.file}:${d.range.start.line + 1}:${d.range.start.character + 1} ${d.severity} ${d.ruleId} ${d.message}`);
    }
    console.log(`${files.length} file(s), ${diagnostics.length} finding(s)`);
  }
  return hasErrors(diagnostics) ? 1 : 0;
}

process.exitCode = main(process.argv.slice(2));
