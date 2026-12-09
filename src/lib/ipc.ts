import type { AppEvent, Commands, ErrorReport } from "./types";

export type Command = keyof Commands;
type Args<C extends Command> = Commands[C]["args"];
type Reply<C extends Command> = Commands[C]["reply"];

/** What answers commands: the Rust core inside Tauri, or the mock when the page runs in a plain browser. */
export interface Backend {
  call<C extends Command>(command: C, args: Args<C>): Promise<Reply<C>>;
  listen(handler: (event: AppEvent) => void): Promise<() => void>;
  /** Paths of files dragged onto the window. */
  onFileDrop(
    handler: (drop: { phase: "over" | "drop" | "leave"; paths: string[] }) => void,
  ): Promise<() => void>;
  pickFile(options: { title: string; extensions?: string[] }): Promise<string | null>;
  pickFolder(title: string): Promise<string | null>;
  pickSaveFile(options: {
    title: string;
    name: string;
    extensions: string[];
  }): Promise<string | null>;
  imageUrl(path: string): string;
}

export const inTauri = "__TAURI_INTERNALS__" in window;

let loading: Promise<Backend> | undefined;

function backend(): Promise<Backend> {
  loading ??= inTauri
    ? import("./tauri").then((module) => module.tauriBackend)
    : import("./mock").then((module) => module.mockBackend);
  return loading;
}

export class CommandError extends Error {
  readonly report: ErrorReport;

  constructor(report: ErrorReport) {
    super(report.message);
    this.report = report;
  }
}

function isReport(value: unknown): value is ErrorReport {
  return typeof value === "object" && value !== null && "kind" in value && "message" in value;
}

export async function call<C extends Command>(
  command: C,
  ...args: Args<C> extends void ? [] : [Args<C>]
): Promise<Reply<C>> {
  try {
    return await (await backend()).call(command, args[0] as Args<C>);
  } catch (error) {
    if (error instanceof CommandError) throw error;
    throw new CommandError(
      isReport(error) ? error : { kind: "internal", message: String(error), subject: null },
    );
  }
}

export async function listen(handler: (event: AppEvent) => void): Promise<() => void> {
  return (await backend()).listen(handler);
}

export const files = {
  onDrop: async (handler: Parameters<Backend["onFileDrop"]>[0]) =>
    (await backend()).onFileDrop(handler),
  pick: async (options: Parameters<Backend["pickFile"]>[0]) => (await backend()).pickFile(options),
  pickFolder: async (title: string) => (await backend()).pickFolder(title),
  pickSave: async (options: Parameters<Backend["pickSaveFile"]>[0]) =>
    (await backend()).pickSaveFile(options),
};

let resolved: Backend | undefined;
void backend().then((loaded) => (resolved = loaded));

/** A URL the window can show for an image on disk. */
export function imageUrl(path: string): string {
  return resolved?.imageUrl(path) ?? "";
}

export function reportOf(error: unknown): ErrorReport {
  return error instanceof CommandError
    ? error.report
    : { kind: "internal", message: String(error), subject: null };
}
