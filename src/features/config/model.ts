/**
 * Reads an Unreal ini file as lines, so the editor can change single lines and leave the rest of the
 * file exactly as it was.
 */

export type Op = "" | "+" | "-" | "." | "!";

export type Line =
  | { kind: "blank" }
  | { kind: "comment"; text: string }
  | { kind: "section"; name: string }
  | { kind: "entry"; indent: string; op: Op; key: string; value: string }
  | { kind: "text" };

export interface StructField {
  name: string;
  value: string;
  /** Where the value sits in the struct's text. */
  start: number;
  end: number;
}

export interface ListEntry {
  line: number;
  op: Op;
  value: string;
}

export type Item =
  | {
      kind: "value";
      line: number;
      key: string;
      value: string;
      comment: string | null;
      fields: StructField[] | null;
    }
  | { kind: "list"; key: string; comment: string | null; clears: boolean; entries: ListEntry[] };

export interface Section {
  /** `null` for lines above the first section header. */
  name: string | null;
  items: Item[];
  /** Lines the Settings view can't show as a setting. */
  textLines: number;
}

const ENTRY = /^(\s*)([+\-.!]?)([A-Za-z_][\w.[\]]*)\s*=(.*)$/;

export function splitLines(text: string): { lines: string[]; eol: string } {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  return { lines: text.split(/\r?\n/), eol };
}

export function parseLine(raw: string): Line {
  const trimmed = raw.trim();
  if (!trimmed) return { kind: "blank" };
  if (trimmed.startsWith(";")) return { kind: "comment", text: trimmed.slice(1).trim() };
  if (trimmed.startsWith("//")) return { kind: "comment", text: trimmed.slice(2).trim() };
  if (trimmed.startsWith("[") && trimmed.endsWith("]"))
    return { kind: "section", name: trimmed.slice(1, -1) };
  const entry = ENTRY.exec(raw);
  if (!entry) return { kind: "text" };
  const [, indent = "", op = "", key = "", value = ""] = entry;
  return { kind: "entry", indent, op: op as Op, key, value: value.trim() };
}

/** Splits `(A=1, B=(X=2))` into its fields, or returns `null` when the value isn't a struct. */
export function parseStruct(value: string): StructField[] | null {
  if (!value.startsWith("(") || !value.endsWith(")")) return null;
  const fields: StructField[] = [];
  let depth = 0;
  let quoted = false;
  let start = 1;

  const close = (end: number): boolean => {
    const part = value.slice(start, end);
    const equals = part.indexOf("=");
    const name = part.slice(0, equals).trim();
    if (equals < 0 || !/^[A-Za-z_][\w[\]]*$/.test(name)) return false;
    const raw = part.slice(equals + 1);
    const lead = raw.length - raw.trimStart().length;
    const valueStart = start + equals + 1 + lead;
    fields.push({
      name,
      value: raw.trim(),
      start: valueStart,
      end: valueStart + raw.trim().length,
    });
    return true;
  };

  for (let index = 1; index < value.length - 1; index += 1) {
    const character = value[index];
    if (character === '"') quoted = !quoted;
    else if (quoted) continue;
    else if (character === "(") depth += 1;
    else if (character === ")") depth -= 1;
    else if (character === "," && depth === 0) {
      if (!close(index)) return null;
      start = index + 1;
    }
    if (depth < 0) return null;
  }
  if (depth !== 0 || quoted || !close(value.length - 1)) return null;
  return fields;
}

export function setStructField(value: string, field: StructField, next: string): string {
  return value.slice(0, field.start) + next + value.slice(field.end);
}

const isListOp = (op: Op) => op !== "";

/** The file as sections of settings, in the order they appear. */
export function readSections(lines: string[]): Section[] {
  const sections: Section[] = [{ name: null, items: [], textLines: 0 }];
  let byKey = new Map<string, { item: Item; entries: ListEntry[]; first: number }>();
  let comment: string[] = [];

  const finish = () => {
    const section = sections[sections.length - 1];
    if (!section) return;
    section.items = [...byKey.values()]
      .sort((a, b) => a.first - b.first)
      .map(({ item, entries }) => {
        const [only] = entries;
        if (entries.length === 1 && only && !isListOp(only.op)) {
          return {
            kind: "value",
            line: only.line,
            key: item.key,
            value: only.value,
            comment: item.comment,
            fields: parseStruct(only.value),
          };
        }
        return {
          kind: "list",
          key: item.key,
          comment: item.comment,
          clears: entries.some((entry) => entry.op === "!"),
          entries: entries.filter((entry) => entry.op !== "!"),
        };
      });
  };

  lines.forEach((raw, index) => {
    const line = parseLine(raw);
    switch (line.kind) {
      case "section":
        finish();
        byKey = new Map();
        sections.push({ name: line.name, items: [], textLines: 0 });
        break;
      case "comment":
        comment.push(line.text);
        return;
      case "entry": {
        const id = line.key.toLowerCase();
        const known = byKey.get(id);
        const entry = { line: index, op: line.op, value: line.value };
        if (known) known.entries.push(entry);
        else {
          const item: Item = {
            kind: "list",
            key: line.key,
            comment: comment.join(" ") || null,
            clears: false,
            entries: [],
          };
          byKey.set(id, { item, entries: [entry], first: index });
        }
        break;
      }
      case "text": {
        const section = sections[sections.length - 1];
        if (section) section.textLines += 1;
        break;
      }
      case "blank":
        break;
    }
    comment = [];
  });
  finish();

  return sections.filter((section) => section.items.length > 0 || section.textLines > 0);
}

/** The line as it should be written after its value changed. */
export function withValue(raw: string, value: string): string {
  const line = parseLine(raw);
  return line.kind === "entry" ? `${line.indent}${line.op}${line.key}=${value}` : raw;
}

/** The operator a new entry of this list should use, following what the list already does. */
export function addOp(entries: ListEntry[]): Op {
  if (entries.some((entry) => entry.op === ".")) return ".";
  return entries.length > 0 && entries.every((entry) => entry.op === "") ? "" : "+";
}

export interface Diff {
  /** Lines of the current text that are new or changed. */
  changed: Set<number>;
  /** How many separate changes there are; a changed line counts once. */
  count: number;
}

const DIFF_LIMIT = 4_000_000;

/** Compares two versions of a file line by line. */
export function diffLines(saved: string[], current: string[]): Diff {
  let head = 0;
  while (head < saved.length && head < current.length && saved[head] === current[head]) head += 1;
  let tail = 0;
  while (
    tail < saved.length - head &&
    tail < current.length - head &&
    saved[saved.length - 1 - tail] === current[current.length - 1 - tail]
  ) {
    tail += 1;
  }

  const before = saved.slice(head, saved.length - tail);
  const after = current.slice(head, current.length - tail);
  const changed = new Set<number>();

  if (before.length * after.length > DIFF_LIMIT) {
    after.forEach((_, index) => changed.add(head + index));
    return { changed, count: Math.max(before.length, after.length) };
  }

  const width = after.length + 1;
  const common = new Uint32Array((before.length + 1) * width);
  for (let row = before.length - 1; row >= 0; row -= 1) {
    for (let column = after.length - 1; column >= 0; column -= 1) {
      common[row * width + column] =
        before[row] === after[column]
          ? (common[(row + 1) * width + column + 1] ?? 0) + 1
          : Math.max(
              common[(row + 1) * width + column] ?? 0,
              common[row * width + column + 1] ?? 0,
            );
    }
  }

  let count = 0;
  let removed = 0;
  let added = 0;
  const closeHunk = () => {
    count += Math.max(removed, added);
    removed = 0;
    added = 0;
  };
  let row = 0;
  let column = 0;
  while (row < before.length || column < after.length) {
    if (row < before.length && column < after.length && before[row] === after[column]) {
      closeHunk();
      row += 1;
      column += 1;
    } else if (
      column < after.length &&
      (row === before.length ||
        (common[row * width + column + 1] ?? 0) >= (common[(row + 1) * width + column] ?? 0))
    ) {
      changed.add(head + column);
      added += 1;
      column += 1;
    } else {
      removed += 1;
      row += 1;
    }
  }
  closeHunk();
  return { changed, count };
}
