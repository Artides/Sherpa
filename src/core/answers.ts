import { loadApprovers, personOfKey, type Approvers } from "./approvers.js";
import { NAMESPACES, canonical, fingerprintOf, gitAuthor, keySource, sign, signingMode, verify } from "./signing.js";
import type { Obj } from "./util.js";

/**
 * A person's answer, signed: a decision added by hand, the closing of a question, the decision on an escalated finding.
 * Each one is an entry of a decision log, signed with the person's SSH key over every field but its ID, its date and the
 * signature itself (the log is append-only and its entries keep their order; 0015). Entries written before M6b carry no
 * signature and are read as before; whatever needs a signed answer (a convention, the count of decisions) refuses them.
 */
export function answerPart(entry: Obj): string {
  const { id: _id, date: _date, signer: _signer, signature: _signature, keySource: _keySource, author: _author, ...signed } = entry;
  return canonical(signed);
}

/**
 * A person's act on an entry. When the project does not sign (the default, P-D, 0179), a record: who (the git author) and when.
 * With `signing: ssh`, signed for the person whose key this is, refused when the key is not listed; any person listed may answer
 * (P-C, 0178).
 */
export function signAnswer(root: string, entry: Obj, key: string | undefined, now: Date): Obj {
  if (signingMode(root) === "none") {
    const author = gitAuthor(root);
    return { ...entry, by: author.name, at: now.toISOString(), author: `${author.name} <${author.email}>` };
  }
  if (key === undefined) throw new Error("this project signs its acts (signing: ssh), and no key was given");
  const approvers = loadApprovers(root);
  if (approvers.problems.length > 0) throw new Error(`nobody can answer while the approvers file is not trusted: ${approvers.problems.join("; ")}`);
  const person = personOfKey(approvers, key);
  if (!person) throw new Error(`the key ${key} is not in the approvers file`);
  const signed = { ...entry, by: person.id, at: now.toISOString() };
  return { ...signed, signer: fingerprintOf(person.key), signature: sign(answerPart(signed), NAMESPACES.answer, key), keySource: keySource(key) };
}

/**
 * Why an entry does not count, or nothing when it does. When the project does not sign, every entry counts: git review judges
 * who wrote it. When it signs, an entry with no signature is reported as unsigned.
 */
export function answerProblem(entry: Obj, approvers: Approvers): string | undefined {
  if (approvers.signing === "none") return undefined;
  if (entry["signature"] === undefined) return "it is not signed";
  if (approvers.problems.length > 0) return `the approvers file is not trusted: ${approvers.problems[0]}`;
  const person = approvers.people.find((p) => p.id === entry["by"]);
  if (!person) return `${entry["by"]} is not in the approvers file`;
  if (fingerprintOf(person.key) !== entry["signer"]) return `the key that signed is not ${entry["by"]}'s`;
  if (!verify(answerPart(entry), entry["signature"], NAMESPACES.answer, person.key)) return "the signature does not hold: the entry changed after it was signed";
  return undefined;
}
