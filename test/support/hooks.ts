/** Two neutral hooks on the sample: one on a node, one on a moment of a screen (M14). */
export const HOOKS = [
  { id: "saveBounce", title: "Save bounce", description: "The save action springs when it is pressed.", at: { screen: "NoteEdit", node: "save" }, purpose: "animation", reason: "How an action answers a press is each platform's own motion; the IR says only that it is pressed." },
  { id: "listWarmUp", title: "List warm-up", description: "Prepares the rows before the list is shown.", at: { screen: "NoteList", on: "appear" }, purpose: "performance", reason: "Preparing rows ahead is a measure of one platform's renderer; it changes nothing the user can observe." },
];

/** The sample's port made optional: the store answers an empty list and fails a save where no module implements it. */
export function optional(d: any): void {
  d.optional = true;
  d.operations[0].default = { returns: "[]" };
  d.operations[1].default = { fails: "Unavailable" };
  delete d.implementations.android;
}
