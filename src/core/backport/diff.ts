/**
 * A unified diff of one file, from its text before and after, with three lines of context: what a change is opened with when
 * no version control gives one (the G0 case, tests). The longest common subsequence of lines; files of a few thousand lines.
 */
export function unifiedDiff(path: string, before: string, after: string, context = 3): string {
  // Lines as git counts them (S0-12, C-16): a final newline ends the last line and makes no empty line after it. A last line
  // with no newline is marked so that it differs from the same text with one, and is written with git's marker.
  const NO_NEWLINE = "\u0000";
  const linesOf = (text: string): string[] => {
    if (text === "") return [];
    const ends = text.endsWith("\n");
    const parts = (ends ? text.slice(0, -1) : text).split("\n");
    if (!ends) parts[parts.length - 1] += NO_NEWLINE;
    return parts;
  };
  const a = linesOf(before);
  const b = linesOf(after);
  const n = a.length;
  const m = b.length;
  const lcs: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
  type Line = { kind: " " | "-" | "+"; text: string; ai: number; bi: number };
  const lines: Line[] = [];
  let i = 0;
  let j = 0;
  while (i < n || j < m) {
    if (i < n && j < m && a[i] === b[j]) lines.push({ kind: " ", text: a[i]!, ai: i++, bi: j++ });
    else if (j < m && (i >= n || lcs[i]![j + 1]! >= lcs[i + 1]![j]!)) lines.push({ kind: "+", text: b[j]!, ai: i, bi: j++ });
    else lines.push({ kind: "-", text: a[i]!, ai: i++, bi: j });
  }
  const changed = lines.map((l, k) => (l.kind !== " " ? k : -1)).filter((k) => k >= 0);
  if (changed.length === 0) return "";
  const hunks: [number, number][] = [];
  for (const k of changed) {
    const start = Math.max(0, k - context);
    const end = Math.min(lines.length - 1, k + context);
    const last = hunks.at(-1);
    if (last && start <= last[1] + 1) last[1] = end;
    else hunks.push([start, end]);
  }
  const out = [`--- a/${path}`, `+++ b/${path}`];
  for (const [start, end] of hunks) {
    const part = lines.slice(start, end + 1);
    const aStart = part[0]!.ai + 1;
    const bStart = part[0]!.bi + 1;
    const aCount = part.filter((l) => l.kind !== "+").length;
    const bCount = part.filter((l) => l.kind !== "-").length;
    out.push(
      `@@ -${aCount === 0 ? aStart - 1 : aStart},${aCount} +${bCount === 0 ? bStart - 1 : bStart},${bCount} @@`,
      ...part.flatMap((l) => (l.text.endsWith(NO_NEWLINE) ? [`${l.kind}${l.text.slice(0, -1)}`, "\\ No newline at end of file"] : [`${l.kind}${l.text}`])),
    );
  }
  return `${out.join("\n")}\n`;
}

/** The lines a diff adds or removes, by file and by line of the file after the change (a removed line: the line after it). */
export function changedLines(diff: string): { path: string; line: number }[] {
  const out: { path: string; line: number }[] = [];
  let path = "";
  let line = 0;
  for (const text of diff.split("\n")) {
    const file = /^\+\+\+ (?:b\/)?(.+?)\s*$/.exec(text);
    if (file) {
      path = file[1]!;
      continue;
    }
    if (text.startsWith("--- ")) continue;
    const hunk = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(text);
    if (hunk) {
      line = Number(hunk[1]);
      continue;
    }
    if (text.startsWith("+")) out.push({ path, line: line++ });
    else if (text.startsWith("-")) out.push({ path, line });
    else if (text.startsWith(" ")) line++;
  }
  return out;
}
