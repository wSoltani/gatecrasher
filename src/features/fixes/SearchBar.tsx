import { MagnifyingGlass } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { Bar } from "@/components/ui/surfaces";
import { nameOf } from "@/lib/copy";
import { plural } from "@/lib/format";
import type { Library, Search } from "@/lib/types";

import { useFixActions } from "./fixes";

/** The search for a problem mod, shown on every screen until it ends. */
export function SearchBar({ library, search }: { library: Library; search: Search }) {
  const actions = useFixActions();
  const putBack = (
    <Button variant="ghost" size="sm" onClick={() => void actions.endSearch(false)}>
      Put my mods back
    </Button>
  );

  const found = search.suspects.length === 1 ? search.suspects[0] : undefined;
  if (found !== undefined) {
    const title = nameOf(found, library.mods);
    return (
      <Bar
        icon={MagnifyingGlass}
        actions={
          <>
            <Button size="sm" onClick={() => void actions.endSearch(true, `Turned off ${title}`)}>
              Turn off {title}
            </Button>
            {putBack}
          </>
        }
      >
        The problem comes from <strong className="font-semibold">{title}</strong>.
      </Bar>
    );
  }

  const off = search.saved.length - search.kept.length - search.testing.length;
  return (
    <Bar
      icon={MagnifyingGlass}
      actions={
        <>
          <Button
            size="sm"
            variant={library.crash ? "primary" : "secondary"}
            onClick={() => void actions.answer(true)}
          >
            Still happens
          </Button>
          <Button size="sm" onClick={() => void actions.answer(false)}>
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
