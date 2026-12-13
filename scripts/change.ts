// M13 (0110–0114): the steps of a Change on the API, one per call, until the integrator adds them to the command line and to
// `sherpa serve`. Every step that calls a model runs under the Change's ID, so its cost is the run log of that ID.
//
// A code-driven Change, from a hand edit to G4 on both targets, on a copy of the sample (scripts/e1.sh prepare <folder>):
//
//   1. edit a generated file of one target by hand, then make its diff (git diff, relative to the target's root)
//   npx tsx scripts/change.ts <root> start code <target> <patch> [--branch] [--worktree <path>]
//                                                   a token edit is found here, by program, and goes to step 6
//   npx tsx scripts/change.ts <root> read <CH-n>                    the diff reader's questions (interactions)
//   npx tsx scripts/change.ts <root> answer <CH-n> <Q-id> <answer>
//   npx tsx scripts/change.ts <root> intent <CH-n> <text> [--neutral]  in your own words
//   npx tsx scripts/change.ts <root> scenarios <CH-n>               the scenario writer, then C1
//   npx tsx scripts/change.ts <root> behavior-packet <CH-n>         prints the packet and its hash
//   npx tsx scripts/change.ts <root> behavior <CH-n> <hash>         DECISION 1: Behavior, signed
//   npx tsx scripts/change.ts <root> revise <CH-n>
//   npx tsx scripts/change.ts <root> check <CH-n>                   C1, C2, C3 and the walks on the code
//   npx tsx scripts/change.ts <root> resolve <CH-n> <Q-id> code|intent|platform   (interactions)
//   npx tsx scripts/change.ts <root> verify <CH-n>                  deterministic checks block, the judges advise
//   6. npx tsx scripts/change.ts <root> result-packet <CH-n> [--fate absorbed|discarded|platform-only] [--reason <r>]
//   npx tsx scripts/change.ts <root> result <CH-n> <hash> [--fate ...] [--reason ...]   DECISION 2: Result, signed once
//   npx tsx scripts/change.ts <root> ready <CH-n>                   G4 on the app; the Change is done
//   npx tsx scripts/change.ts <root> status|count|cost|rebase <CH-n>
//
// Spec mode: `start spec <feature>`, then intent, scenarios, behavior, revise, verify, result-packet, result, ready.
// The key: --key <file>, else SHERPA_E1_KEY (the simulated signer of scripts/e1.sh), else the user's settings.
// Exit 3 when a Change stops for a person (a cap, a limit, an exception packet) or is behind its base.
import { resolve } from "node:path";
import { stringify } from "yaml";
import * as api from "../src/core/api.js";
import { ChangeStopped } from "../src/core/backport/loop.js";
import { ChangeBehind } from "../src/core/change/change.js";

const [rootArg, command, ...rest] = process.argv.slice(2);
if (!rootArg || !command) {
  console.error("usage: npx tsx scripts/change.ts <root> <step> ...; see the head of this file");
  process.exit(2);
}
const root = resolve(rootArg);
const flag = (name: string): string | undefined => {
  const at = rest.indexOf(`--${name}`);
  return at >= 0 ? rest[at + 1] : undefined;
};
const has = (name: string): boolean => rest.includes(`--${name}`);
const bare = new Set(["--branch", "--neutral", "--blind"]);
const args = rest.filter((a, i) => !a.startsWith("--") && !(i > 0 && rest[i - 1]!.startsWith("--") && !bare.has(rest[i - 1]!)));
const key = flag("key") ?? process.env["SHERPA_E1_KEY"];
const controller = new AbortController();
process.on("SIGINT", () => controller.abort());
const session: api.Session & { signal: AbortSignal; onProgress: (p: { step: string; what: string }) => void } = { root, signal: controller.signal, onProgress: (p) => console.error(`… ${p.step}: ${p.what}`) };
const print = (value: unknown) => console.log(stringify(JSON.parse(JSON.stringify(value)), { lineWidth: 0 }));
const choice = () => ({ ...(flag("fate") ? { fate: flag("fate") as "absorbed" | "discarded" | "platform-only" } : {}), ...(flag("reason") ? { reason: flag("reason")! } : {}) });

async function main(): Promise<void> {
  const [a, b, c] = args;
  switch (command) {
    case "start":
      if (a === "spec") return print(api.changeStart(root, { mode: "spec", ir: b! }));
      return print(api.changeStart(root, { mode: "code", target: b!, diffFile: resolve(c!), ...(has("branch") ? { branch: true } : {}), ...(flag("worktree") ? { worktree: flag("worktree")! } : {}) }));
    case "read":
      return print(await api.changeRead(session, a!));
    case "answer":
      return print(api.changeAnswer(root, a!, b!, c!));
    case "intent":
      return print(api.changeIntent(root, a!, b!, { ...(has("neutral") ? { neutral: true } : {}), ...(key ? { key } : {}) }).rounds.at(-1));
    case "scenarios":
      return print(await api.changeScenarios(session, a!));
    case "behavior-packet": {
      const packet = api.changeBehaviorPacket(root, a!);
      console.log(packet.text);
      return print({ hash: packet.hash, problems: packet.problems });
    }
    case "behavior":
      return print(api.changeBehavior(root, a!, b!, key));
    case "revise":
      return print(await api.changeRevise(session, a!));
    case "check":
      return print(await api.changeCheck(session, a!));
    case "resolve":
      return print(api.changeResolve(root, a!, b!, c as "code" | "intent" | "platform"));
    case "verify":
      return print(await api.changeVerify(session, a!));
    case "result-packet": {
      const packet = await api.changeResultPacket(session, a!, choice());
      console.log(packet.text);
      return print({ hash: packet.hash, problems: packet.problems });
    }
    case "result":
      return print(await api.changeResult(session, a!, b!, { ...choice(), ...(key ? { key } : {}) }));
    case "ready": {
      const out = await api.changeReady(session, a!);
      return print({ status: out.change.status, g4: out.g4.map((g) => ({ artifact: g.artifact, status: g.status })), count: out.count });
    }
    case "status":
      return print(api.changeStatus(root, a!));
    case "count":
      return print(api.changeCount(root, a!));
    case "cost":
      return print(api.changeCost(root, a!));
    case "rebase":
      return print(api.changeRebase(root, a!));
    case "decide":
      return print(api.changeDecide(root, a!, b as "freeze" | "close" | "park", key));
    default:
      console.error(`there is no step ${command}; see the head of scripts/change.ts`);
      process.exit(2);
  }
}

main().catch((error: Error) => {
  console.error(error.message);
  process.exit(error instanceof ChangeStopped || error instanceof ChangeBehind ? 3 : 1);
});
