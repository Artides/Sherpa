/** The interviewer's side of the notes sample and the brief it leads to: what a model would return, written by hand. */
export const QUESTIONS = [
  "What can a user do with a note, from start to finish, and where does the app start?",
  "What is a note made of, and which limits apply to each part?",
  "Which states does a note go through, and which changes are final?",
  "Where are notes kept, and who owns the code that keeps them?",
  "What does the user see when something fails? Take each failure you expect in turn.",
  "What does this feature not do?",
  "Which requirements are there on speed, languages and motion?",
  "Is anything still open? For each open point, who decides, by which gate, and what is the default?",
];

const T = (...turns: number[]) => turns;

export const BRIEF = {
  title: "Notes",
  domain: {
    summary: "People keep short text notes on the device. A note has a title and a body and moves from draft to saved to archived.",
    terms: [
      { term: "note", definition: "A short text with a required title and a body that may be empty.", turns: T(1, 5) },
      { term: "draft", definition: "A note that has not been stored yet.", turns: T(7) },
      { term: "archived", definition: "A note the user no longer needs. It leaves the list and cannot be edited or brought back.", turns: T(3, 7) },
    ],
  },
  expectedResult: [
    { id: "R-1", statement: "The user sees the list of their notes. The list shows only saved notes.", turns: T(3) },
    { id: "R-2", statement: "The user adds a note.", turns: T(3) },
    { id: "R-3", statement: "The user changes a note.", turns: T(3) },
    { id: "R-4", statement: "The user archives a note they no longer need. An archived note leaves the list for good.", turns: T(3) },
    { id: "R-5", statement: "A note is a draft until it is stored for the first time, then saved, then archived. Archived is final.", turns: T(7) },
    { id: "R-6", statement: "Notes are stored on the device through a native module that the platform teams own. The store gives a note its ID when it stores it for the first time.", turns: T(9) },
    { id: "R-7", statement: "A title that breaks a rule is reported beside the title field and the user corrects it.", turns: T(11) },
    { id: "R-8", statement: "A storage failure while saving or archiving is shown as a notice and the user can try again.", turns: T(11) },
    { id: "R-9", statement: "When the list cannot be loaded, a message takes the place of the list, with a retry action.", turns: T(11) },
    { id: "R-10", statement: "An attempt to change a note that can no longer be changed is shown as a notice the user acknowledges.", turns: T(11) },
    { id: "R-11", statement: "The app has this one feature and starts at the list.", turns: T(3) },
    { id: "R-12", statement: "The texts are in English with an Italian translation, kept in a catalog of translations.", turns: T(15) },
    { id: "R-13", statement: "The move from the list to the editor uses the motion token motion.transition.listToEdit.", turns: T(15) },
  ],
  guardrails: [
    { id: "G-1", statement: "The title has at most 120 characters.", criterion: { metric: "title length", operator: "<=", value: 120, unit: "characters" }, turns: T(5) },
    { id: "G-2", statement: "The title has at least one character that is not white space.", criterion: { metric: "title characters that are not white space", operator: ">=", value: 1, unit: "characters" }, turns: T(5) },
    { id: "G-3", statement: "The body has at most 10,000 characters and may be empty.", criterion: { metric: "body length", operator: "<=", value: 10000, unit: "characters" }, turns: T(5) },
  ],
  outOfScope: [
    { id: "X-1", statement: "Deleting a note.", turns: T(13) },
    { id: "X-2", statement: "Searching notes.", turns: T(13) },
    { id: "X-3", statement: "Sharing a note.", turns: T(13) },
    { id: "X-4", statement: "Sync between devices.", turns: T(13) },
  ],
  nonFunctional: [
    { id: "N-1", statement: "The list is shown within 300 ms of opening the screen with 1,000 saved notes, at the 95th percentile.", criterion: { metric: "time to show the list with 1,000 saved notes, 95th percentile", operator: "<=", value: 300, unit: "ms" }, turns: T(15) },
    { id: "N-2", statement: "A store operation that takes more than 5 seconds counts as a failure.", criterion: { metric: "store operation time before it counts as failed", operator: "<=", value: 5, unit: "s" }, turns: T(15) },
  ],
  openQuestions: [
    { id: "Q-1", question: "Can archived notes be looked at somewhere later?", owner: "the product owner", closesAt: "G4", default: "No, archived notes are not shown anywhere.", highRisk: false, about: [], turns: T(17) },
  ],
};
