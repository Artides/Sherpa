// E1 of M8 (plan 4.2): the steps of a change backported from code into the IR, one per call, on the API, until the integrator
// adds them to the command line (study §5, decisions 0060–0064). Every step that calls a model runs under the change's ID.
//
//   npx tsx scripts/e1.ts <root> open <target> <patch> [--intent <one line>] [--blind] [--ir <id>]
//   npx tsx scripts/e1.ts <root> read|scenarios|revise|check|packet|show <CH-n>
//   npx tsx scripts/e1.ts <root> answer <CH-n> <Q-id> <answer>
//   npx tsx scripts/e1.ts <root> intent <CH-n> <text> [--neutral] [--key <file>]
//   npx tsx scripts/e1.ts <root> behavior <CH-n> <packet hash> [--key <file>]
//   npx tsx scripts/e1.ts <root> resolve <CH-n> <Q-id> code|intent|platform
//   npx tsx scripts/e1.ts <root> decide <CH-n> freeze|close|park [--key <file>]
//   npx tsx scripts/e1.ts <root> transcribe <ir> <expectation file>     prints the scenarios, adds nothing to the IR
//   npx tsx scripts/e1.ts <root> expect <ir> <scenarios file>           runs them on the frozen IR
//   npx tsx scripts/e1.ts <root> table
//
// Exit 3 when a change stops for a person (a limit, a cap, an exception packet), as the engine's commands do.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parse, stringify } from "yaml";
import * as api from "../src/core/api.js";
import { ChangeStopped } from "../src/core/backport/loop.js";

const [rootArg, command, ...rest] = process.argv.slice(2);
if (!rootArg || !command) {
  console.error("usage: npx tsx scripts/e1.ts <root> <step> ...; see the head of this file");
  process.exit(2);
}
const root = resolve(rootArg);
const flag = (name: string): string | undefined => {
  const at = rest.indexOf(`--${name}`);
  return at >= 0 ? rest[at + 1] : undefined;
};
const has = (name: string): boolean => rest.includes(`--${name}`);
const args = rest.filter((a, i) => !a.startsWith("--") && !(i > 0 && rest[i - 1]!.startsWith("--") && !["--blind", "--neutral"].includes(rest[i - 1]!)));
const key = flag("key") ?? process.env["SHERPA_E1_KEY"];
const session: api.Session = { root };
const print = (value: unknown) => console.log(stringify(JSON.parse(JSON.stringify(value)), { lineWidth: 0 }));

async function main(): Promise<void> {
  const [a, b, c] = args;
  switch (command) {
    case "open":
      return print(api.changeOpen(root, { target: a!, diffFile: resolve(b!), ...(flag("intent") ? { given: flag("intent")! } : {}), ...(has("blind") ? { blind: true } : {}), ...(flag("ir") ? { ir: flag("ir")! } : {}) }));
    case "read":
      return print(await api.changeRead(session, a!));
    case "answer":
      return print(api.changeAnswer(root, a!, b!, c!));
    case "intent":
      return print(api.changeIntent(root, a!, b!, { ...(has("neutral") ? { neutral: true } : {}), ...(key ? { key } : {}) }).rounds.at(-1));
    case "scenarios":
      return print(await api.changeScenarios(session, a!));
    case "packet": {
      const p = api.changeBehaviorPacket(root, a!);
      console.log(p.text);
      return print({ hash: p.hash, scenarios: p.scenarios, problems: p.problems });
    }
    case "behavior":
      return print(api.changeBehavior(root, a!, b!, key));
    case "revise":
      return print(await api.changeRevise(session, a!));
    case "check": {
      const change = await api.changeCheck(session, a!);
      print({ status: change.status, check: change.rounds.at(-1)?.check, questions: change.questions.filter((q) => !q.answer), ...(change.exception ? { exception: change.exception.packet } : {}) });
      if (change.status === "exception") process.exitCode = 3;
      return;
    }
    case "resolve":
      return print(api.changeResolve(root, a!, b!, c as "code" | "intent" | "platform").status);
    case "decide":
      return print(api.changeDecide(root, a!, b as "freeze" | "close" | "park", key));
    case "show":
      return print(api.changeShow(root, a));
    case "transcribe":
      return print(await api.expectTranscribe(session, a!, readFileSync(resolve(b!), "utf8")));
    case "expect":
      return print(api.expectCheck(root, a!, (parse(readFileSync(resolve(b!), "utf8")) as { scenarios?: object[] }).scenarios ?? []));
    case "table": {
      const t = api.e1Table(root);
      console.log(readFileSync(resolve(root, t.table), "utf8"));
      return print(t.summary);
    }
  }
  console.error(`there is no step ${command}`);
  process.exit(2);
}

main().catch((error) => {
  console.error((error as Error).message);
  process.exit(error instanceof ChangeStopped || /exception packet|waits for a person/.test((error as Error).message) ? 3 : 1);
});
