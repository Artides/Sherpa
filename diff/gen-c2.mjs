// Writes diff/cases/c2/fixtures.cases.yaml: corpus C2 of the differential harness (S7-H), the reads on every fixture of
// test/fixtures and every eval case of evals/cases that edits the sample. Run again when a fixture changes:
// node diff/gen-c2.mjs
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { parse } from "yaml";

const reads = (artifact) => [
  ["ir", "check", "--json"],
  ["ir", "replay", "--json"],
  ["status", "--json"],
  ...(artifact ? [["ir", "graph", artifact, "--json"], ["ir", "read", artifact, "--view", "markdown"], ["policy", "show", artifact, "--json"], ["finding", "list", "G2", artifact, "--json"]] : []),
  ["generate", "--target", "ios", "--plan", "--json"],
];
const cases = [];
for (const name of readdirSync("evals/cases").sort()) {
  const eval_ = parse(readFileSync(`evals/cases/${name}`, "utf8"));
  if (!Array.isArray(eval_.edits)) continue;
  const artifact = eval_.artifact && !eval_.artifact.includes("@") ? eval_.artifact : undefined;
  cases.push({ id: `c2/eval-${eval_.id}`, about: `the sample as G0's case ${eval_.id} edits it`, edits: eval_.edits.map((e) => ({ file: e.file, find: e.find, replace: e.replace })), steps: reads(artifact).map((cli) => ({ cli })) });
}
// The pilot's step-sensor IR files, beside the sample's.
const steps = readdirSync("test/fixtures/steps").sort();
cases.push({
  id: "c2/fixture-steps",
  about: "the sample with the step-sensor domain and port of test/fixtures/steps",
  files: steps.map((f) => ({ to: `.sherpa/ir/${f}`, text: readFileSync(`test/fixtures/steps/${f}`, "utf8") })),
  steps: [...reads(undefined), ["ir", "graph", "steps.domain", "--json"], ["ir", "read", "steps.domain"], ["ir", "refs", "steps.domain", "DaySteps", "--json"]].map((cli) => ({ cli })),
});
// The stub packs, installed in the project in place of the engine's.
for (const target of ["ios", "android"]) {
  cases.push({
    id: `c2/fixture-pack-${target}`,
    about: `the sample with the stub ${target} pack of test/fixtures/packs`,
    files: [{ to: `.sherpa/packs/${target}/pack.yaml`, text: readFileSync(`test/fixtures/packs/${target}/pack.yaml`, "utf8") }],
    steps: [["generate", "--target", target, "--plan", "--json"], ["target", "show", target, "--json"], ["drift", "--target", target, "--json"], ["ir", "check", "--json"]].map((cli) => ({ cli })),
  });
}
// The library fixture: its modules people own over the sample's.
const lib = (rel) => readFileSync(`test/fixtures/library/${rel}`, "utf8");
cases.push({
  id: "c2/fixture-library",
  about: "the sample with the native modules of test/fixtures/library",
  files: [
    { to: "native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift", text: lib("native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift") },
    { to: "native/android/notestore/src/main/kotlin/notestore/JsonFileNoteStore.kt", text: lib("native/android/notestore/src/main/kotlin/notestore/JsonFileNoteStore.kt") },
  ],
  steps: [["hand", "list", "--json"], ["drift", "--json"], ["library", "surface", "notes.app", "--target", "ios", "--json"], ["library", "surface", "notes.app", "--target", "android", "--json"], ["status", "--json"]].map((cli) => ({ cli })),
});
mkdirSync("diff/cases/c2", { recursive: true });
writeFileSync("diff/cases/c2/fixtures.cases.yaml", `# Corpus C2 (S7-H): written by diff/gen-c2.mjs; do not edit by hand.\n${cases.map((c) => `- ${JSON.stringify(c)}`).join("\n")}\n`);
console.log(cases.length, "cases");
