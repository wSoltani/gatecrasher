import {
  ArrowsClockwise,
  Check as CheckIcon,
  CheckCircle,
  EyeSlash,
  MagnifyingGlass,
  Warning,
  WarningCircle,
} from "@phosphor-icons/react";
import { type ReactNode, useState } from "react";
import { useNavigate } from "react-router";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { Page, PageScroll } from "@/components/shell/Page";
import { Count } from "@/components/ui/badges";
import { Button } from "@/components/ui/button";
import { ErrorBlock, Skeleton, Spinner } from "@/components/ui/surfaces";
import { PageHead } from "@/components/ui/text";
import { FixButtons } from "@/features/checks/FixButtons";
import { FixesList } from "@/features/fixes/FixesList";
import { CHECK_TITLES, checkPassed, errorText, findingDetail, findingText } from "@/lib/copy";
import { editionName, plural } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import { KNOWN_WORKSHOP_IDS } from "@/lib/links";
import type { Check, Finding, Game, Library } from "@/lib/types";
import { useWorkshop } from "@/screens/get/workshop";

const DESCRIPTION = "Checks run after every change and before launch.";

const ORDER: Check[] = [
  "epicPatch",
  "highlander",
  "alienHunters",
  "steamTextures",
  "unreadPackages",
  "missingRequired",
  "incompatible",
  "runOrderCycle",
  "classClash",
  "duplicate",
  "wrongGame",
  "missingFlag",
];

/**
 * The checks that apply to a game. The base game has no RequiresXPACK rule and no Highlander
 * for Alien Hunters, War of the Chosen no wrong-game rule, and only its Epic version needs the
 * patch. Only the Epic version keeps its textures at other places than mods expect.
 */
function checksFor({ edition, store }: Game): Check[] {
  const skipped: Check[] =
    edition === "wotc" ? ["wrongGame"] : ["missingFlag", "alienHunters", "epicPatch"];
  if (store !== "epic") skipped.push("epicPatch", "steamTextures", "unreadPackages");
  return ORDER.filter((check) => !skipped.includes(check));
}

function Group({
  name,
  count,
  action,
  children,
}: {
  name: string;
  count?: number;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-3">
        <h2 className="m-0 flex items-center gap-2 text-13 leading-5 font-semibold text-fg-muted">
          {name}
          {count !== undefined && <Count value={count} tone="neutral" />}
        </h2>
        {action}
      </div>
      {children}
    </section>
  );
}

/** The Workshop items the findings ask for, each once. */
function workshopIdsOf(findings: Finding[]): number[] {
  const ids = findings.flatMap((finding) =>
    finding.fixes.flatMap((fix) => {
      if (fix.kind === "workshop") return [fix.workshopId];
      const known = fix.kind === "find" ? KNOWN_WORKSHOP_IDS[fix.name.toLowerCase()] : undefined;
      return known === undefined ? [] : [known];
    }),
  );
  return [...new Set(ids)];
}

function FindAllButton({ findings }: { findings: Finding[] }) {
  const navigate = useNavigate();
  const ids = workshopIdsOf(findings);
  if (ids.length < 2) return null;
  return (
    <Button
      size="sm"
      icon={MagnifyingGlass}
      onClick={() => {
        void useWorkshop.getState().lookUp(ids.join("\n"));
        void navigate("/get/workshop");
      }}
    >
      Find all on Workshop
    </Button>
  );
}

function FindingCard({
  finding,
  library,
  onIgnore,
}: {
  finding: Finding;
  library: Library;
  onIgnore: () => void;
}) {
  const Glyph = finding.blocking ? WarningCircle : Warning;
  const detail = findingDetail(finding, library.mods);
  return (
    <div className="flex gap-3 rounded-lg border border-line-2 bg-sidebar px-4 py-3.5">
      <Glyph
        size={18}
        weight="fill"
        className={`mt-px shrink-0 ${finding.blocking ? "text-danger" : "text-warn"}`}
      />
      <div className="flex min-w-0 grow flex-col gap-2.5">
        <div className="flex flex-col gap-1" data-selectable>
          <span className="text-14 leading-5 font-medium text-fg">{findingText(finding)}</span>
          {detail && <p className="m-0 text-13 leading-5 text-fg-muted">{detail}</p>}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <FixButtons finding={finding} />
          <Button variant="ghost" size="sm" onClick={onIgnore}>
            Ignore
          </Button>
        </div>
      </div>
    </div>
  );
}

function Results({ library }: { library: Library }) {
  const game = useGame();
  const { show } = useLibraryActions();
  const open = library.findings.filter((finding) => !finding.ignored);
  const ignored = library.findings.filter((finding) => finding.ignored);
  const checks = checksFor(game);
  const passed = checks.filter(
    (check) => !library.findings.some((finding) => finding.check === check),
  );

  const setIgnored = (finding: Finding, value: boolean) =>
    call("ignore_finding", { gameId: game.id, finding: finding.id, ignored: value })
      .then(show)
      .catch(showError);

  return (
    <div className="flex max-w-[900px] flex-col gap-5">
      {open.length === 0 && (
        <div className="flex items-center gap-3 rounded-lg border border-line-2 bg-sidebar px-5 py-[18px]">
          <CheckCircle size={24} className="shrink-0 text-accent" />
          <div className="flex flex-col gap-0.5">
            <span className="text-15 font-semibold text-fg">Your mods are ready to play</span>
            <span className="text-13 text-fg-muted">{plural(passed.length, "check")} passed</span>
          </div>
        </div>
      )}
      {checks.map((check) => {
        const found = open.filter((finding) => finding.check === check);
        return (
          found.length > 0 && (
            <Group
              key={check}
              name={CHECK_TITLES[check]}
              count={found.length}
              action={
                check === "missingRequired" &&
                game.store !== "steam" && <FindAllButton findings={found} />
              }
            >
              {found.map((finding) => (
                <FindingCard
                  key={finding.id}
                  finding={finding}
                  library={library}
                  onIgnore={() => void setIgnored(finding, true)}
                />
              ))}
            </Group>
          )
        );
      })}
      <Group name="General fixes">
        <FixesList library={library} />
      </Group>
      {ignored.length > 0 && (
        <Group name="Ignored" count={ignored.length}>
          {ignored.map((finding) => (
            <div
              key={finding.id}
              className="flex min-h-10 items-center gap-3 text-14 text-fg-muted"
            >
              <EyeSlash size={16} className="shrink-0" />
              <span className="grow" data-selectable>
                {findingText(finding)}
              </span>
              <Button variant="ghost" size="sm" onClick={() => void setIgnored(finding, false)}>
                Stop ignoring
              </Button>
            </div>
          ))}
        </Group>
      )}
      {passed.length > 0 && (
        <Group name="Passed" count={passed.length}>
          <ul className="m-0 grid list-none grid-cols-2 gap-x-6 p-0">
            {passed.map((check) => (
              <li key={check} className="flex min-h-6 items-center gap-2 text-13 text-fg-2">
                <CheckIcon size={14} className="shrink-0 text-accent" />
                {checkPassed(check, library.mods)}
              </li>
            ))}
          </ul>
        </Group>
      )}
    </div>
  );
}

function Checking({ mods }: { mods: number | undefined }) {
  return (
    <div className="flex max-w-[900px] flex-col gap-2.5">
      <div className="flex items-center gap-2 text-14 text-fg-2" role="status">
        <Spinner />
        {mods === undefined ? "Reading mod folders" : `Checking ${plural(mods, "mod")}`}
      </div>
      {[0, 1, 2].map((index) => (
        <div
          key={index}
          aria-hidden
          className="flex gap-3 rounded-lg border border-line px-4 py-3.5"
        >
          <Skeleton className="size-[18px] rounded-full" />
          <div className="flex grow flex-col gap-2.5">
            <Skeleton className="h-3.5 w-3/5" />
            <Skeleton className="h-7 w-[200px] rounded-md" />
          </div>
        </div>
      ))}
    </div>
  );
}

export function ChecksScreen() {
  const game = useGame();
  const library = useLibrary();
  const { rescan } = useLibraryActions();
  const [running, setRunning] = useState(false);
  const checking = running || library.isPending;
  const problems = library.data?.findings.filter((finding) => !finding.ignored).length ?? 0;

  const run = async () => {
    setRunning(true);
    await rescan();
    setRunning(false);
  };

  const title = checking
    ? "Checking your mods"
    : problems > 0
      ? `${plural(problems, "problem")} in ${editionName(game.edition)}`
      : "No problems found";

  return (
    <Page>
      <PageHead title={title} description={DESCRIPTION}>
        <Button icon={ArrowsClockwise} disabled={checking} onClick={() => void run()}>
          Run checks again
        </Button>
      </PageHead>
      <PageScroll>
        {library.isError ? (
          <ErrorBlock>{errorText(reportOf(library.error))}</ErrorBlock>
        ) : checking || !library.data ? (
          <Checking mods={library.data?.mods.length} />
        ) : (
          <Results library={library.data} />
        )}
      </PageScroll>
    </Page>
  );
}
