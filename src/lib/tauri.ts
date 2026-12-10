import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";

import type { Backend } from "./ipc";
import type { AppEvent } from "./types";

export const tauriBackend: Backend = {
  call: (command, args) => invoke(command, args ?? undefined),

  listen: (handler) => listen<AppEvent>("gatecrasher", (event) => handler(event.payload)),

  onFileDrop: (handler) =>
    getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter") handler({ phase: "over", paths: payload.paths });
      else if (payload.type === "drop") handler({ phase: "drop", paths: payload.paths });
      else if (payload.type === "leave") handler({ phase: "leave", paths: [] });
    }),

  pickFile: ({ title, extensions }) =>
    open({ title, multiple: false, filters: extensions && [{ name: title, extensions }] }),

  pickFolder: (title) => open({ title, directory: true, multiple: false }),

  pickSaveFile: ({ title, name, extensions }) =>
    save({ title, defaultPath: name, filters: [{ name: title, extensions }] }),

  imageUrl: (path) => convertFileSrc(path),
};
