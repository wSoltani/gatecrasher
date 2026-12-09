import { create } from "zustand";

import type { AppEvent, Source, UpdateInfo } from "@/lib/types";

/** A file or folder waiting in the Install dialog. */
export interface InstallSource {
  path: string;
  origin: Source;
  version?: string;
}

export interface DownloadJob {
  id: number;
  name: string;
  received: number;
  total: number | null;
  status: "running" | "failed" | "cancelled";
  message?: string;
}

interface UiState {
  play: "idle" | "starting" | "running";
  paletteOpen: boolean;
  /** Key of the mod open in the details panel. */
  selectedMod: string | null;
  /** A mod the list should clear its filters for and scroll to, once. */
  revealMod: string | null;
  /** Files waiting for the Install dialog, which shows the first. */
  installs: InstallSource[];
  downloads: DownloadJob[];
  update: UpdateInfo | null;
  updateOpen: boolean;
  setPlay: (play: UiState["play"]) => void;
  setPaletteOpen: (open: boolean) => void;
  selectMod: (key: string | null) => void;
  reveal: (key: string | null) => void;
  openInstall: (install: InstallSource) => void;
  replaceInstall: (install: InstallSource) => void;
  closeInstall: () => void;
  trackDownload: (event: Extract<AppEvent, { type: "download" }>) => void;
  dismissDownload: (id: number) => void;
  setUpdate: (update: UpdateInfo | null) => void;
  setUpdateOpen: (open: boolean) => void;
}

export const useUi = create<UiState>((set) => ({
  play: "idle",
  paletteOpen: false,
  selectedMod: null,
  revealMod: null,
  installs: [],
  downloads: [],
  update: null,
  updateOpen: false,
  setPlay: (play) => set({ play }),
  setPaletteOpen: (paletteOpen) => set({ paletteOpen }),
  selectMod: (selectedMod) => set({ selectedMod }),
  reveal: (revealMod) => set(revealMod ? { revealMod, selectedMod: revealMod } : { revealMod }),
  openInstall: (install) => set((state) => ({ installs: [...state.installs, install] })),
  replaceInstall: (install) =>
    set((state) => ({ installs: [install, ...state.installs.slice(1)] })),
  closeInstall: () => set((state) => ({ installs: state.installs.slice(1) })),
  trackDownload: (event) =>
    set((state) => {
      const others = state.downloads.filter((job) => job.id !== event.id);
      if (event.state.status === "done") return { downloads: others };
      const job: DownloadJob = {
        id: event.id,
        name: event.name,
        received: event.received,
        total: event.total,
        status: event.state.status,
        message: event.state.status === "failed" ? event.state.message : undefined,
      };
      return { downloads: [...others, job] };
    }),
  dismissDownload: (id) =>
    set((state) => ({ downloads: state.downloads.filter((job) => job.id !== id) })),
  setUpdate: (update) => set({ update }),
  setUpdateOpen: (updateOpen) => set({ updateOpen }),
}));
