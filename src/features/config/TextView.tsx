import { memo } from "react";

import { parseLine } from "./model";

const HighlightedLine = memo(function HighlightedLine({ raw }: { raw: string }) {
  const line = parseLine(raw);
  if (line.kind === "comment") return <div className="text-fg-faint">{raw}</div>;
  if (line.kind === "section") return <div className="text-link">{raw}</div>;
  if (line.kind === "entry") {
    const equals = raw.indexOf("=");
    return (
      <div>
        <span className="text-fg">{raw.slice(0, equals)}</span>
        <span className="text-fg-faint">=</span>
        <span className="text-warn-fg">{raw.slice(equals + 1)}</span>
      </div>
    );
  }
  return <div className="text-fg-2">{raw || " "}</div>;
});

interface TextViewProps {
  label: string;
  text: string;
  lines: string[];
  onChange: (text: string) => void;
}

/** The whole file as text, coloured like the Settings view reads it. */
export function TextView({ label, text, lines, onChange }: TextViewProps) {
  return (
    <div className="min-h-0 grow overflow-auto rounded-md border border-line bg-canvas px-2 py-2.5 font-mono text-12 leading-5">
      <div className="flex min-w-max gap-3">
        <div
          aria-hidden
          className="shrink-0 text-right text-fg-faint"
          style={{ minWidth: `${Math.max(2, String(lines.length).length)}ch` }}
        >
          {lines.map((_, index) => (
            <div key={index}>{index + 1}</div>
          ))}
        </div>
        <div className="relative grow">
          <div aria-hidden className="whitespace-pre">
            {lines.map((raw, index) => (
              <HighlightedLine key={index} raw={raw} />
            ))}
          </div>
          <textarea
            aria-label={label}
            value={text}
            onChange={(event) => onChange(event.target.value)}
            wrap="off"
            spellCheck={false}
            autoCapitalize="off"
            autoCorrect="off"
            className="absolute inset-0 block size-full resize-none overflow-hidden border-0 bg-transparent p-0 font-mono leading-5 whitespace-pre text-transparent caret-fg outline-none"
          />
        </div>
      </div>
    </div>
  );
}
