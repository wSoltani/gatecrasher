import { CaretDown, CaretRight, FileText, Plus, X } from "@phosphor-icons/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useMemo, useRef, useState } from "react";

import { Tag } from "@/components/ui/badges";
import { Button, IconButton } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { plural } from "@/lib/format";

import {
  addOp,
  type Item,
  type ListEntry,
  parseLine,
  readSections,
  setStructField,
  withValue,
} from "./model";

export interface Edits {
  setLine: (line: number, raw: string) => void;
  removeLine: (line: number) => void;
  insertAfter: (line: number, raw: string) => void;
}

interface ViewProps {
  lines: string[];
  changed: Set<number>;
  edits: Edits;
  onEditAsText: () => void;
}

type Row =
  | { kind: "section"; name: string }
  | { kind: "item"; item: Item }
  | { kind: "text"; count: number };

const LONG_VALUE = 16;

function ValueInput({
  label,
  value,
  changed,
  wide,
  onChange,
}: {
  label: string;
  value: string;
  changed: boolean;
  wide?: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <input
      aria-label={label}
      value={value}
      spellCheck={false}
      onChange={(event) => onChange(event.target.value)}
      className={cn(
        "h-[30px] shrink-0 rounded-md border bg-field px-2 font-mono text-12 text-fg outline-offset-0",
        wide ? "w-full" : "w-[120px]",
        changed ? "border-accent" : "border-line-2",
      )}
    />
  );
}

function Comment({ children }: { children: string | null }) {
  return children ? (
    <span className="text-12 leading-4 text-fg-faint" data-selectable>
      {children}
    </span>
  ) : null;
}

function ValueRow({
  item,
  lines,
  changed,
  edits,
}: { item: Extract<Item, { kind: "value" }> } & Omit<ViewProps, "onEditAsText">) {
  const [open, setOpen] = useState(true);
  const raw = lines[item.line] ?? "";
  const isChanged = changed.has(item.line);

  if (item.fields) {
    const Caret = open ? CaretDown : CaretRight;
    return (
      <div
        className={cn(
          "flex flex-col gap-1.5 rounded-md border px-2.5 py-2",
          isChanged ? "border-accent" : "border-line",
        )}
      >
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
          className="flex min-h-6 items-center gap-1.5 border-0 bg-transparent p-0 text-left font-mono text-12 text-fg"
        >
          <Caret size={12} className="shrink-0 text-fg-muted" />
          <span className="truncate">{item.key}</span>
        </button>
        <Comment>{item.comment}</Comment>
        {open &&
          item.fields.map((field) => {
            const wide = field.value.length > LONG_VALUE;
            return (
              <label
                key={field.name}
                className={cn("flex gap-1.5 pl-[18px]", wide ? "flex-col" : "items-center")}
              >
                <span className="min-w-0 grow truncate font-mono text-12 text-fg-muted">
                  {field.name}
                </span>
                <ValueInput
                  label={`${item.key}, ${field.name}`}
                  value={field.value}
                  changed={false}
                  wide={wide}
                  onChange={(next) =>
                    edits.setLine(
                      item.line,
                      withValue(raw, setStructField(item.value, field, next)),
                    )
                  }
                />
              </label>
            );
          })}
      </div>
    );
  }

  const wide = item.value.length > LONG_VALUE;
  return (
    <div className="flex flex-col gap-1">
      <label className={cn("flex gap-1.5", wide ? "flex-col" : "items-center")}>
        <span className="min-w-0 grow truncate font-mono text-12 text-fg">{item.key}</span>
        <ValueInput
          label={item.key}
          value={item.value}
          changed={isChanged}
          wide={wide}
          onChange={(next) => edits.setLine(item.line, withValue(raw, next))}
        />
      </label>
      <Comment>{item.comment}</Comment>
    </div>
  );
}

const ENTRY_TAGS: Partial<Record<ListEntry["op"], { label: string; tone: "accent" | "warn" }>> = {
  "+": { label: "Add", tone: "accent" },
  ".": { label: "Add", tone: "accent" },
  "-": { label: "Remove", tone: "warn" },
};

function ListCard({
  item,
  lines,
  changed,
  edits,
}: { item: Extract<Item, { kind: "list" }> } & Omit<ViewProps, "onEditAsText">) {
  const last = item.entries[item.entries.length - 1];
  const indent = (() => {
    const first = parseLine(lines[item.entries[0]?.line ?? -1] ?? "");
    return first.kind === "entry" ? first.indent : "";
  })();

  return (
    <div className="flex flex-col gap-1 rounded-md border border-line px-2.5 py-2">
      <div className="flex min-h-6 flex-wrap items-center gap-x-2">
        <span className="truncate font-mono text-12 text-fg">{item.key}</span>
        {item.clears && (
          <span className="text-12 text-warn-fg">Clears the game’s default list</span>
        )}
      </div>
      <Comment>{item.comment}</Comment>
      {item.entries.map((entry, index) => {
        const tag = ENTRY_TAGS[entry.op];
        return (
          <div key={entry.line} className="flex h-7 items-center gap-1.5">
            {tag && <Tag tone={tag.tone}>{tag.label}</Tag>}
            <input
              aria-label={`${item.key}, entry ${index + 1}`}
              value={entry.value}
              spellCheck={false}
              onChange={(event) =>
                edits.setLine(entry.line, withValue(lines[entry.line] ?? "", event.target.value))
              }
              className={cn(
                "h-7 min-w-0 grow rounded-md border bg-transparent px-1.5 font-mono text-12 text-fg outline-offset-0 hover:border-line-2 focus:border-line-2 focus:bg-field",
                changed.has(entry.line) ? "border-accent" : "border-transparent",
              )}
            />
            <IconButton
              icon={X}
              label="Delete entry"
              size={24}
              iconSize={14}
              onClick={() => edits.removeLine(entry.line)}
            />
          </div>
        );
      })}
      {last && (
        <Button
          variant="ghost"
          size="sm"
          icon={Plus}
          className="-ml-3 self-start"
          onClick={() =>
            edits.insertAfter(last.line, `${indent}${addOp(item.entries)}${item.key}=`)
          }
        >
          Add entry
        </Button>
      )}
    </div>
  );
}

/** The file as settings: plain values, structs as fields, and lists of added and removed entries. */
export function SettingsView({ lines, changed, edits, onEditAsText }: ViewProps) {
  const scroller = useRef<HTMLDivElement>(null);

  const rows = useMemo(() => {
    const flat: Row[] = [];
    for (const section of readSections(lines)) {
      if (section.name !== null) flat.push({ kind: "section", name: section.name });
      for (const item of section.items) flat.push({ kind: "item", item });
      if (section.textLines > 0) flat.push({ kind: "text", count: section.textLines });
    }
    return flat;
  }, [lines]);

  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 40,
    overscan: 12,
  });
  const items = virtual.getVirtualItems();

  if (rows.length === 0) {
    return <p className="m-0 grow text-13 text-fg-muted">This file has no settings.</p>;
  }

  return (
    <div ref={scroller} className="-mx-5 min-h-0 grow overflow-y-auto px-5">
      <div className="relative" style={{ height: virtual.getTotalSize() }}>
        <div
          className="absolute top-0 left-0 w-full"
          style={{ transform: `translateY(${items[0]?.start ?? 0}px)` }}
        >
          {items.map((virtualRow) => {
            const row = rows[virtualRow.index];
            if (!row) return null;
            return (
              <div
                key={virtualRow.key}
                data-index={virtualRow.index}
                ref={virtual.measureElement}
                className="pb-2.5"
              >
                {row.kind === "section" && (
                  <div
                    className="truncate pt-1.5 font-mono text-12 leading-4 text-fg-faint"
                    data-selectable
                  >
                    [{row.name}]
                  </div>
                )}
                {row.kind === "item" && row.item.kind === "value" && (
                  <ValueRow item={row.item} lines={lines} changed={changed} edits={edits} />
                )}
                {row.kind === "item" && row.item.kind === "list" && (
                  <ListCard item={row.item} lines={lines} changed={changed} edits={edits} />
                )}
                {row.kind === "text" && (
                  <div className="flex items-center gap-2 text-13 text-fg-muted">
                    <FileText size={14} className="shrink-0" />
                    <span className="grow">{plural(row.count, "line")} shown as text</span>
                    <Button variant="link" size="sm" onClick={onEditAsText}>
                      Edit as text
                    </Button>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
