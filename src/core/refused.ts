/**
 * A refusal a client can act on, named by a rule (exit 5, `data.rule` over the server). S1-07: `packet/stale`, the packet a
 * person was shown is no longer what the engine would apply; the flow has dropped it, and `flow.next` stages a new one.
 */
export class Refused extends Error {
  constructor(
    readonly rule: string,
    message: string,
  ) {
    super(message);
  }
}
