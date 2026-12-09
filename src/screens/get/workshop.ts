import { create } from "zustand";

import { queryClient } from "@/app/query";
import { errorText } from "@/lib/copy";
import { call, reportOf } from "@/lib/ipc";
import type { Lookup } from "@/lib/types";

export const waitingKey = ["waiting"] as const;

function lineOf(input: string, entry: string): number {
  const lines = input.split("\n").map((line) => line.trim());
  return Math.max(0, lines.indexOf(entry)) + 1;
}

export interface Card {
  lookup: Lookup;
  /** The download page was opened in the browser, so the zip is on its way. */
  opened: boolean;
}

interface WorkshopState {
  input: string;
  cards: Card[];
  busy: boolean;
  /** Why the last lookup failed, for the field. */
  error: string | null;
  setInput: (input: string) => void;
  /** Asks GGNetwork about every link or ID in the text and puts what it finds on the waiting list. */
  lookUp: (text: string) => Promise<void>;
  /** Puts fresh answers first and drops older cards for the same items. */
  addLookups: (lookups: Lookup[]) => void;
  update: (lookup: Lookup) => void;
  markOpened: (workshopId: number) => void;
  dismiss: (workshopId: number) => void;
}

/** What was looked up on the Workshop tab, kept while the app is open. */
export const useWorkshop = create<WorkshopState>((set, get) => ({
  input: "",
  cards: [],
  busy: false,
  error: null,
  setInput: (input) => set({ input }),
  lookUp: async (text) => {
    set({ busy: true, error: null });
    try {
      const lookups = await call("workshop_lookup", { input: text });
      get().addLookups(lookups);
      for (const { item } of lookups) {
        if (item)
          queryClient.setQueryData(waitingKey, await call("add_waiting", { item, opened: false }));
      }
      set({ input: "", busy: false });
    } catch (failure) {
      const report = reportOf(failure);
      const badLine = report.kind === "badLink" && report.subject && text.trim().includes("\n");
      set({
        input: text,
        busy: false,
        error: badLine
          ? `Line ${lineOf(text, report.subject ?? "")} isn’t a Workshop link. Paste the mod’s Steam page link or its number, such as 1134256495.`
          : errorText(report),
      });
    }
  },
  addLookups: (lookups) =>
    set((state) => {
      const fresh = new Set(lookups.map((lookup) => lookup.workshopId));
      return {
        cards: [
          ...lookups.map((lookup) => ({ lookup, opened: false })),
          ...state.cards.filter((card) => !fresh.has(card.lookup.workshopId)),
        ],
      };
    }),
  update: (lookup) =>
    set((state) => ({
      cards: state.cards.map((card) =>
        card.lookup.workshopId === lookup.workshopId ? { ...card, lookup } : card,
      ),
    })),
  markOpened: (workshopId) =>
    set((state) => ({
      cards: state.cards.map((card) =>
        card.lookup.workshopId === workshopId ? { ...card, opened: true } : card,
      ),
    })),
  dismiss: (workshopId) =>
    set((state) => ({
      cards: state.cards.filter((card) => card.lookup.workshopId !== workshopId),
    })),
}));
