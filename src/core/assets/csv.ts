/** Parses CSV as RFC 4180 writes it: commas, double quotes, a quote doubled inside a quoted field. */
export function parseCsv(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i]!;
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        field += '"';
        i++;
      } else if (c === '"') quoted = false;
      else field += c;
    } else if (c === '"' && field === "") quoted = true;
    else if (c === ",") {
      row.push(field);
      field = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && text[i + 1] === "\n") i++;
      row.push(field);
      field = "";
      if (row.length > 1 || row[0] !== "") rows.push(row);
      row = [];
    } else field += c;
  }
  if (field !== "" || row.length > 0) {
    row.push(field);
    rows.push(row);
  }
  return rows;
}

/** A catalog of texts: `key` in the first column, one column per language. */
export interface StringCatalog {
  languages: string[];
  /** key to language to text */
  texts: Map<string, Record<string, string>>;
}

export function parseCatalog(text: string): StringCatalog | string {
  const rows = parseCsv(text);
  const header = rows[0];
  if (!header || header[0] !== "key" || header.length < 2) return 'the first line must be "key" followed by one language per column';
  const languages = header.slice(1);
  const texts = new Map<string, Record<string, string>>();
  for (const row of rows.slice(1)) {
    const key = row[0] ?? "";
    if (texts.has(key)) return `the key ${key} is written twice`;
    const entry: Record<string, string> = {};
    languages.forEach((language, i) => (entry[language] = row[i + 1] ?? ""));
    texts.set(key, entry);
  }
  return { languages, texts };
}

/** The placeholders of a text, written `{name}`. */
export function placeholders(text: string): string[] {
  return [...new Set([...text.matchAll(/\{([A-Za-z][A-Za-z0-9]*)\}/g)].map((m) => m[1]!))].sort();
}
