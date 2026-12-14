import { hasRole, loadApprovers, personOfKey, rolesFor, type Approvers, type Role } from "./approvers.js";
import { NAMESPACES, canonical, fingerprintOf, sign, verify } from "./signing.js";
import type { Obj } from "./util.js";

/**
 * A person's answer, signed: a decision added by hand, the closing of a question, the decision on an escalated finding.
 * Each one is an entry of a decision log, signed with the person's SSH key over every field but its ID, its date and the
 * signature itself (the log is append-only and its entries keep their order; 0015). Entries written before M6b carry no
 * signature and are read as before; whatever needs a signed answer (a convention, the count of decisions) refuses them.
 */
export function answerPart(entry: Obj): string {
  const { id: _id, date: _date, signer: _signer, signature: _signature, ...signed } = entry;
  return canonical(signed);
}

/** Who may give an answer: the roles that may approve the gate the answer belongs to; an owner for anything else. */
export function answerRoles(on?: { gate: string; artifact: string; portOf?: string }): Role[] {
  return on ? rolesFor(on.gate, on.artifact, on.portOf) : ["owner"];
}

/** Signs an entry for the person whose key this is, or refuses when the key is not listed with a role allowed. */
export function signAnswer(root: string, entry: Obj, key: string, allowed: readonly Role[], now: Date): Obj {
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can answer while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person) throw new Error(`the key ${key} is not in the approvers file`);
  if (!hasRole(person, allowed)) throw new Error(`${person.name} has none of the roles that may give this answer: ${allowed.join(", ")}`);
  const signed = { ...entry, by: person.id, at: now.toISOString() };
  return { ...signed, signer: fingerprintOf(person.key), signature: sign(answerPart(signed), NAMESPACES.answer, key) };
}

/** Why a signed entry does not count, or nothing when it does. An entry with no signature is reported as unsigned. */
export function answerProblem(entry: Obj, approvers: Approvers): string | undefined {
  if (entry["signature"] === undefined) return "it is not signed";
  if (approvers.problems.length > 0) return `the approvers file is not trusted: ${approvers.problems[0]}`;
  const person = approvers.people.find((p) => p.id === entry["by"]);
  if (!person) return `${entry["by"]} is not in the approvers file`;
  if (fingerprintOf(person.key) !== entry["signer"]) return `the key that signed is not ${entry["by"]}'s`;
  if (!verify(answerPart(entry), entry["signature"], NAMESPACES.answer, person.key)) return "the signature does not hold: the entry changed after it was signed";
  return undefined;
}
