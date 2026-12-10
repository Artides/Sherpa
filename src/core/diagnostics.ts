/**
 * A finding of a deterministic check, in the shape a language server publishes:
 * positions are zero-based, `character` counts UTF-16 code units.
 */
export interface Position {
  line: number;
  character: number;
}

export interface Range {
  start: Position;
  end: Position;
}

export type Severity = "error" | "warning" | "information" | "hint";

export interface Diagnostic {
  /** Path of the file, as given to the check. */
  file: string;
  range: Range;
  severity: Severity;
  /** Stable ID of the rule, such as `schema/required`. */
  ruleId: string;
  message: string;
}

export function hasErrors(diagnostics: readonly Diagnostic[]): boolean {
  return diagnostics.some((d) => d.severity === "error");
}
