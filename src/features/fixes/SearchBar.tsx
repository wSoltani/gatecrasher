import { MagnifyingGlass } from "@phosphor-icons/react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Bar } from "@/components/ui/surfaces";
import { nameOf } from "@/lib/copy";
import { list, plural } from "@/lib/format";
import type { Library, Search } from "@/lib/types";

import { useFixActions } from "./fixes";

/** The search for a problem mod, shown on every screen until it ends. */
export function SearchBar({ library, search }: { library: Library; search: Search }) {
  const actions = useFixActions();
  const [busy, setBusy] = useState(false);

  const act = async (work: () => Promise<unknown>) => {
    setBusy(true);
    await work();
    setBusy(false);
  };

  const putBack = (
    <Button
      variant="ghost"
      size="sm"
      disabled={busy}
      onClick={() => void act(() => actions.endSearch(false))}
    >
      Put my mods back
    </Button>
  );

  if (search.testing.length === 0) {
    const titles = search.suspects.map((name) => nameOf(name, library.mods));
    const one = titles.length === 1 ? titles[0] : undefined;
    const done = one ? `Turned off ${one}` : `Turned off ${plural(titles.length, "mod")}`;
    return (
      <Bar
        icon={MagnifyingGlass}
        actions={
          <>
            <Button
              size="sm"
              disabled={busy}
              onClick={() => void act(() => actions.endSearch(true, done))}
            >
              {one ? `Turn off ${one}` : "Turn them off"}
            </Button>
            {putBack}
          </>
        }
      >
        {one ? (
          <>
            The problem comes from <strong className="font-semibold">{one}</strong>.
          </>
        ) : (
          `The problem comes from one of ${list(titles)}. They need each other, so they can’t be tested apart.`
        )}
      </Bar>
    );
  }

  const off = search.saved.length - search.kept.length - search.testing.length;
  const answer = (stillHappens: boolean) =>
    void act(() => actions.answer(search.round, stillHappens));
  return (
    <Bar
      icon={MagnifyingGlass}
      actions={
        <>
          <Button
            size="sm"
            variant={library.crash ? "primary" : "secondary"}
            disabled={busy}
            onClick={() => answer(true)}
          >
            Still happens
          </Button>
          <Button size="sm" disabled={busy} onClick={() => answer(false)}>
            It’s gone
          </Button>
          {putBack}
        </>
      }
    >
      Round {search.round} of about {search.rounds}: {plural(off, "mod")} off. Launch XCOM 2 and see
      if the problem still happens.
    </Bar>
  );
}
