import { Cel } from "../cel/cel.js";
import { asArray, type Obj } from "../util.js";
import type { IrFile, Workspace } from "../workspace.js";
import { checkObservation, contractCases } from "./samples.js";

/**
 * The value an operation's default returns: a constant, evaluated with no input in scope, so a pack writes it as a
 * value. Throws when it reads anything.
 */
export function defaultValue(ws: Workspace, file: IrFile, operation: Obj): unknown {
  return new Cel(ws.resolver(file)).evaluate((operation["default"] as Obj)["returns"], {}, {});
}

/**
 * An optional port (M14, 0102): what its generated default answers to one call. An operation whose output is `unit`
 * returns nothing.
 */
export function defaultAnswer(ws: Workspace, file: IrFile, operation: Obj, args: Obj): Obj {
  const answer = operation["default"] as Obj | undefined;
  if (answer?.["fails"] !== undefined) return { operation: operation["id"], args, error: answer["fails"] };
  if (answer?.["returns"] === undefined) return { operation: operation["id"], args, ...(operation["output"] === "unit" ? {} : { result: undefined }) };
  return { operation: operation["id"], args, result: defaultValue(ws, file, operation) };
}

/** Whether the default of an optional port holds its contract: each operation's default, on every call of the contract cases. */
export function defaultProblems(ws: Workspace, file: IrFile): { operation: string; message: string }[] {
  if (file.data["optional"] !== true) return [];
  const problems: { operation: string; message: string }[] = [];
  const operations = asArray<Obj>(file.data["operations"]);
  for (const operation of operations) {
    if (operation["output"] !== "unit" && operation["default"] === undefined) problems.push({ operation: operation["id"], message: `${operation["id"]} gives a ${operation["output"]} and has no default: an optional port says what its default answers` });
  }
  for (const operation of operations) {
    if (operation["default"]?.["returns"] === undefined) continue;
    try {
      defaultValue(ws, file, operation);
    } catch (error) {
      problems.push({ operation: operation["id"], message: `the default of ${operation["id"]} must be a constant that reads no input: ${error instanceof Error ? error.message : String(error)}` });
    }
  }
  if (problems.length > 0) return problems;
  let cases;
  try {
    cases = contractCases(ws, file);
  } catch (error) {
    return [{ operation: "", message: `the contract cases cannot be made: ${error instanceof Error ? error.message : String(error)}` }];
  }
  const seen = new Set<string>();
  for (const item of cases) {
    for (const call of item.calls) {
      const operation = operations.find((o) => o["id"] === call.operation)!;
      if (seen.has(operation["id"])) continue;
      let problem: string | undefined;
      try {
        problem = checkObservation(ws, file, defaultAnswer(ws, file, operation, call.args));
      } catch (error) {
        problem = `its default cannot be evaluated: ${error instanceof Error ? error.message : String(error)}`;
      }
      if (problem) {
        seen.add(operation["id"]);
        problems.push({ operation: operation["id"], message: `the default of ${operation["id"]}, called with ${JSON.stringify(call.args)}: ${problem}` });
      }
    }
  }
  return problems;
}
