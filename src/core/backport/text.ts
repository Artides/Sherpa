import { sha256 } from "../util.js";

/**
 * Runs of words shared between two texts: what the plan's copy rule counts (2.4 step 2). A text is read as its words, lower
 * case, letters and digits only, so that punctuation, case and line breaks do not hide a copy.
 */
export const RUN = 8;

export function wordsOf(text: string): string[] {
  return text.toLowerCase().match(/[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*/gu) ?? [];
}

/** The runs of `n` consecutive words of a text, as they read. */
export function runsOf(text: string, n = RUN): string[] {
  const words = wordsOf(text);
  const out: string[] = [];
  for (let i = 0; i + n <= words.length; i++) out.push(words.slice(i, i + n).join(" "));
  return out;
}

/** A run kept by its hash: what a record stores so that the text it withholds is not copied into another file. */
export const runHash = (run: string): string => sha256(run).slice(7, 23);

/** The quoted spans of a text: straight, curly and angle quotes. */
const QUOTED = /"([^"\n]+)"|“([^”\n]+)”|«([^»\n]+)»/g;

/** Whether `inner` is, word for word, a part of `outer`. */
function within(inner: string, outer: string): boolean {
  const a = wordsOf(inner).join(" ");
  return a.length > 0 && ` ${wordsOf(outer).join(" ")} `.includes(` ${a} `);
}

/**
 * The intent with the quotations of a question it answers taken out: what the copy rule reads (a citation of the question is
 * not a copy of it) and, with a marker in their place, what the authors read (no text of the reader reaches them).
 */
export function withoutCitations(text: string, questions: readonly string[], marker = " … "): string {
  return text.replace(QUOTED, (whole, a: string | undefined, b: string | undefined, c: string | undefined) => {
    const inner = a ?? b ?? c ?? "";
    return questions.some((q) => within(inner, q)) ? marker : whole;
  });
}

/** The first run of `RUN` words of `text` whose hash is among `withheld`, as it reads in `text`; nothing when there is none. */
export function sharedRun(text: string, withheld: ReadonlySet<string>): string | undefined {
  return runsOf(text).find((run) => withheld.has(runHash(run)));
}
