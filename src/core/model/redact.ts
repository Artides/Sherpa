export interface Leak {
  /** What kind of secret or personal data. The value itself is never reported. */
  kind: string;
  /** Where: the index of the text and the offset in it. */
  text: number;
  offset: number;
}

function luhn(digits: string): boolean {
  let sum = 0;
  let double = false;
  for (let i = digits.length - 1; i >= 0; i--) {
    let n = digits.charCodeAt(i) - 48;
    if (double) {
      n *= 2;
      if (n > 9) n -= 9;
    }
    sum += n;
    double = !double;
  }
  return sum % 10 === 0;
}

function iban(text: string): boolean {
  const moved = text.slice(4) + text.slice(0, 4);
  let rest = 0;
  for (const ch of moved) {
    const value = ch >= "A" ? String(ch.charCodeAt(0) - 55) : ch;
    for (const digit of value) rest = (rest * 10 + (digit.charCodeAt(0) - 48)) % 97;
  }
  return rest === 1;
}

const PATTERNS: { kind: string; re: RegExp; confirm?: (match: string) => boolean }[] = [
  { kind: "api-key", re: /\bsk-ant-[A-Za-z0-9_-]{16,}/g },
  { kind: "api-key", re: /\b(?:sk|pk|rk)[-_](?:live|test|proj)[-_][A-Za-z0-9_-]{16,}/g },
  { kind: "api-key", re: /\bAKIA[0-9A-Z]{16}\b/g },
  { kind: "api-key", re: /\bgh[pousr]_[A-Za-z0-9]{30,}\b/g },
  { kind: "api-key", re: /\bxox[abprs]-[A-Za-z0-9-]{10,}/g },
  { kind: "private-key", re: /-----BEGIN [A-Z ]*PRIVATE KEY-----/g },
  { kind: "token", re: /\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}/g },
  {
    kind: "password",
    re: /\b(?:password|passwd|pwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token)\b\s*[:=]\s*["']?([^\s"']{8,})/gi,
    confirm: (m) => /[0-9]/.test(m.split(/[:=]/).slice(1).join("")) && /[A-Za-z]/.test(m.split(/[:=]/).slice(1).join("")),
  },
  { kind: "email", re: /\b[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b/g },
  { kind: "iban", re: /\b[A-Z]{2}[0-9]{2}[A-Z0-9]{11,30}\b/g, confirm: iban },
  { kind: "card-number", re: /\b(?:[0-9][ -]?){12,18}[0-9]\b/g, confirm: (m) => luhn(m.replace(/[ -]/g, "")) },
];

/**
 * The values of the secrets this process resolved (M16): a secret a pack setting names reaches a tool only through its
 * environment, and none of its bytes may leave in a prompt, a log, a finding or a message.
 */
const KNOWN = new Set<string>();

/** Adds a resolved secret to the list every prompt and every tool output is checked against. Short values are not secrets. */
export function registerSecret(value: string): void {
  if (value.length >= 4) KNOWN.add(value);
}

/** The text with every known secret replaced. */
export function redactKnown(text: string): string {
  let out = text;
  for (const secret of KNOWN) out = out.split(secret).join("[secret]");
  return out;
}

/** The secrets and personal data in the texts of a prompt. A prompt with one is never sent. */
export function findLeaks(texts: readonly string[]): Leak[] {
  const leaks: Leak[] = [];
  texts.forEach((text, index) => {
    for (const secret of KNOWN) {
      const at = text.indexOf(secret);
      if (at >= 0) leaks.push({ kind: "secret", text: index, offset: at });
    }
    for (const { kind, re, confirm } of PATTERNS) {
      for (const match of text.matchAll(re)) {
        if (confirm && !confirm(match[0])) continue;
        leaks.push({ kind, text: index, offset: match.index });
      }
    }
  });
  return leaks;
}
