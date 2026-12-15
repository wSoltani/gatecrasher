import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowSquareOut,
  ArrowsClockwise,
  Check,
  CheckCircle,
  FileZip,
  Info,
  Link as LinkIcon,
  MagnifyingGlass,
  WarningCircle,
} from "@phosphor-icons/react";
import { Fragment, type ReactNode, useEffect, useState } from "react";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { Count, Dot, Tag } from "@/components/ui/badges";
import { Button } from "@/components/ui/button";
import { TextArea, TextField } from "@/components/ui/field";
import { DropArea, EmptyState, ModArt, Panel, Spinner } from "@/components/ui/surfaces";
import { Mono, SectionTitle, Text } from "@/components/ui/text";
import { toast } from "@/components/ui/toast";
import { pickArchive } from "@/features/install/pick";
import { cn } from "@/lib/cn";
import { errorText, WORKSHOP_PROBLEMS } from "@/lib/copy";
import { call, imageUrl, reportOf } from "@/lib/ipc";
import { openUrl, openWorkshopBrowse, openWorkshopItem, skymodsSearchUrl } from "@/lib/links";
import type { Lookup, Waiting, WorkshopItem, WorkshopProblem } from "@/lib/types";

import { type Card, useWorkshop, waitingKey } from "./workshop";

const POLL_MS = 8000;

function Steps({ current }: { current: 1 | 2 | 3 }) {
  const names = ["Look up", "Download in your browser", "Import the zip"];
  return (
    <ol
      aria-label="Workshop download steps"
      className="m-0 flex shrink-0 list-none items-center gap-3 rounded-lg border border-line bg-sidebar px-4 py-3.5"
    >
      {names.map((name, index) => {
        const step = index + 1;
        const state = step < current ? "done" : step === current ? "current" : "next";
        return (
          <Fragment key={name}>
            {index > 0 && <li aria-hidden className="h-px min-w-6 flex-1 bg-line-2" />}
            <li
              aria-current={state === "current" ? "step" : undefined}
              className={cn(
                "flex items-center gap-2.5 text-14",
                state === "current"
                  ? "font-semibold text-fg"
                  : state === "done"
                    ? "text-fg-2"
                    : "text-fg-faint",
              )}
            >
              <span
                className={cn(
                  "flex size-6 shrink-0 items-center justify-center rounded-full text-12 leading-none",
                  state === "done" && "bg-accent-soft text-accent",
                  state === "current" && "bg-accent font-bold text-on-accent",
                  state === "next" && "border border-line-3 font-semibold",
                )}
              >
                {state === "done" ? <Check size={14} /> : <span className="cap">{step}</span>}
              </span>
              <span className="cap">{name}</span>
            </li>
          </Fragment>
        );
      })}
    </ol>
  );
}

function useWaitingList() {
  return useQuery({ queryKey: waitingKey, queryFn: () => call("waiting_list") });
}

function useOpenDownload() {
  const client = useQueryClient();
  return async (item: WorkshopItem) => {
    if (!item.url) return false;
    try {
      await openUrl(item.url);
      client.setQueryData(waitingKey, await call("add_waiting", { item, opened: true }));
      return true;
    } catch (error) {
      showError(error);
      return false;
    }
  };
}

/** Problems another site can't help with: the link itself is wrong. */
const WRONG_LINK: ReadonlySet<WorkshopProblem> = new Set(["notFound", "otherGame"]);

function ZipDrop() {
  return (
    <DropArea
      className="min-h-[150px]"
      title="Drop the zip here"
      description="Or choose it from where your browser saved it"
    >
      <Button size="sm" icon={FileZip} onClick={() => void pickArchive("workshop")}>
        Choose zip
      </Button>
    </DropArea>
  );
}

function CardShell({
  title,
  workshopId,
  size,
  image,
  failed,
  actions,
  status,
  children,
}: {
  title: string;
  workshopId: number;
  size?: string;
  /** A web address, unlike the picture of a mod on disk. */
  image?: string | null;
  failed?: boolean;
  actions?: ReactNode;
  status: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div
      className={cn(
        "flex flex-col gap-3 rounded-lg border bg-sidebar p-3.5",
        failed ? "border-danger-line" : "border-line-2",
      )}
    >
      <div className="flex items-center gap-3.5">
        <ModArt src={image} />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <span
            className="truncate text-14 leading-[18px] font-medium text-fg"
            title={title}
            data-selectable
          >
            {title}
          </span>
          <span className="flex items-center gap-2 text-12 leading-4 text-fg-faint">
            <Mono className="text-fg-faint">{workshopId}</Mono>
            {size && (
              <>
                <Dot />
                <span>{size}</span>
              </>
            )}
          </span>
        </div>
        {actions && <div className="flex items-center gap-2">{actions}</div>}
      </div>
      <div
        className={cn(
          "flex items-start gap-2 text-13 leading-[18px]",
          failed ? "text-danger" : "text-fg-2",
        )}
        role="status"
      >
        {status}
      </div>
      {children}
    </div>
  );
}

function ResultCard({ card }: { card: Card }) {
  const { update, markOpened, dismiss } = useWorkshop.getState();
  const openDownload = useOpenDownload();
  const [retrying, setRetrying] = useState(false);
  const { lookup, opened } = card;
  const { workshopId, item, problem } = lookup;

  const retry = async () => {
    setRetrying(true);
    try {
      update(await call("workshop_item", { workshopId }));
    } catch (error) {
      showError(error);
    }
    setRetrying(false);
  };

  if (!item) {
    const reason = problem ?? "notResponding";
    const lookOnSkymods = async () => {
      try {
        await openUrl(skymodsSearchUrl(workshopId));
        markOpened(workshopId);
      } catch (error) {
        showError(error);
      }
    };

    const dismissButton = (
      <Button variant="ghost" size="sm" onClick={() => dismiss(workshopId)}>
        Dismiss
      </Button>
    );

    if (opened) {
      return (
        <CardShell
          title={`Workshop ID ${workshopId}`}
          workshopId={workshopId}
          actions={
            <>
              <Button
                variant="ghost"
                size="sm"
                icon={ArrowSquareOut}
                onClick={() => void lookOnSkymods()}
              >
                Open again
              </Button>
              {dismissButton}
            </>
          }
          status={
            <>
              <ArrowSquareOut size={16} className="mt-px shrink-0 text-accent" />
              <span>Opened Skymods in your browser. Save the zip, then drop it here.</span>
            </>
          }
        >
          <ZipDrop />
        </CardShell>
      );
    }

    return (
      <CardShell
        failed
        title={`Workshop ID ${workshopId}`}
        workshopId={workshopId}
        actions={
          <>
            {reason === "notResponding" && (
              <Button
                size="sm"
                icon={ArrowsClockwise}
                disabled={retrying}
                onClick={() => void retry()}
              >
                Try again
              </Button>
            )}
            {!WRONG_LINK.has(reason) && (
              <Button size="sm" icon={ArrowSquareOut} onClick={() => void lookOnSkymods()}>
                Look on Skymods
              </Button>
            )}
            {dismissButton}
          </>
        }
        status={
          <>
            <WarningCircle size={16} weight="fill" className="mt-px shrink-0" />
            <span data-selectable>{WORKSHOP_PROBLEMS[reason]}</span>
          </>
        }
      />
    );
  }

  const open = async () => {
    if (await openDownload(item)) markOpened(workshopId);
  };
  const shared = { title: item.name, workshopId, size: item.size, image: item.image };

  if (opened) {
    return (
      <CardShell
        {...shared}
        actions={
          <Button variant="ghost" size="sm" icon={ArrowSquareOut} onClick={() => void open()}>
            Open again
          </Button>
        }
        status={
          <>
            <ArrowSquareOut size={16} className="mt-px shrink-0 text-accent" />
            <span>
              Opened in your browser. Click through the page, save the zip, then drop it here.
            </span>
          </>
        }
      >
        <ZipDrop />
      </CardShell>
    );
  }

  if (!item.url) {
    const place = item.queuePosition ? `, number ${item.queuePosition} in the queue` : "";
    return (
      <CardShell
        {...shared}
        actions={
          <Button size="sm" icon={ArrowSquareOut} disabled>
            Download in browser
          </Button>
        }
        status={
          <>
            <Spinner className="mt-px text-fg-muted" />
            <span>Preparing on GGNetwork{place}.</span>
          </>
        }
      />
    );
  }

  return (
    <CardShell
      {...shared}
      actions={
        <Button variant="primary" size="sm" icon={ArrowSquareOut} onClick={() => void open()}>
          Download in browser
        </Button>
      }
      status={
        <>
          <CheckCircle size={16} className="mt-px shrink-0 text-accent" />
          <span className="text-accent">Ready to download</span>
        </>
      }
    />
  );
}

function WaitingRow({ item }: { item: Waiting }) {
  const client = useQueryClient();
  const openDownload = useOpenDownload();
  const [busy, setBusy] = useState(false);

  const download = async () => {
    setBusy(true);
    try {
      const { item: fresh, problem } = await call("workshop_item", { workshopId: item.workshopId });
      if (fresh?.url) await openDownload(fresh);
      else if (fresh)
        useWorkshop
          .getState()
          .addLookups([{ workshopId: item.workshopId, item: fresh, problem: null }]);
      else toast(WORKSHOP_PROBLEMS[problem ?? "notResponding"], { tone: "error" });
    } catch (error) {
      showError(error);
    }
    setBusy(false);
  };

  const forget = async () => {
    try {
      client.setQueryData(
        waitingKey,
        await call("forget_waiting", { workshopId: item.workshopId }),
      );
      useWorkshop.getState().dismiss(item.workshopId);
    } catch (error) {
      showError(error);
    }
  };

  return (
    <div className="flex flex-col gap-2 border-b border-line py-2.5 last:border-b-0">
      <div className="flex items-center gap-2">
        <div className="flex min-w-0 grow flex-col gap-0.5">
          <span className="truncate text-14 font-medium text-fg" title={item.name}>
            {item.name}
          </span>
          <Mono className="text-fg-faint">{item.workshopId}</Mono>
        </div>
        <Button variant="ghost" size="sm" onClick={() => void forget()}>
          Forget
        </Button>
      </div>
      <div className="flex gap-2">
        <Button size="sm" icon={ArrowSquareOut} disabled={busy} onClick={() => void download()}>
          Download in browser
        </Button>
        <Button size="sm" icon={FileZip} onClick={() => void pickArchive("workshop")}>
          Choose zip
        </Button>
      </div>
    </div>
  );
}

function WaitingPanel() {
  const { data: waiting = [] } = useWaitingList();
  return (
    <Panel className="flex max-h-full w-[340px] shrink-0 flex-col gap-1.5 self-start px-4 py-3.5">
      <SectionTitle className="min-h-6 shrink-0">
        Waiting for a zip
        {waiting.length > 0 && <Count value={waiting.length} tone="neutral" />}
      </SectionTitle>
      {waiting.length === 0 ? (
        <Text tone="muted" className="py-5 text-13">
          Mods you look up stay here until you import their zip, even after you close Gatecrasher.
        </Text>
      ) : (
        <div className="-mx-2 flex min-h-0 flex-col overflow-y-auto px-2">
          {waiting.map((item) => (
            <WaitingRow key={item.workshopId} item={item} />
          ))}
        </div>
      )}
    </Panel>
  );
}

function LookupForm() {
  const { input, busy, error, setInput, lookUp } = useWorkshop();
  const rows = Math.min(6, Math.max(3, input.split("\n").length));

  return (
    <form
      className="flex shrink-0 flex-col gap-2.5"
      onSubmit={(event) => {
        event.preventDefault();
        void lookUp(input);
      }}
    >
      <TextArea
        label="Workshop link or ID"
        placeholder="steamcommunity.com/sharedfiles/filedetails/?id=1134256495"
        rows={rows}
        spellCheck={false}
        value={input}
        error={error}
        onChange={(event) => setInput(event.target.value)}
      />
      <div className="flex items-center gap-3">
        <Button
          type="submit"
          variant="primary"
          icon={MagnifyingGlass}
          disabled={busy || !input.trim()}
        >
          {busy ? "Looking up" : "Look up"}
        </Button>
        <span className="text-13 text-fg-muted">One link or ID per line</span>
      </div>
    </form>
  );
}

/** Asks GGNetwork again about items it is still preparing. */
function usePreparingPoll(cards: Card[]) {
  const preparing = cards
    .filter((card) => card.lookup.item && !card.lookup.item.url)
    .map((card) => card.lookup.workshopId)
    .join(",");

  useEffect(() => {
    if (!preparing) return;
    const timer = window.setInterval(() => {
      for (const id of preparing.split(",").map(Number)) {
        call("workshop_item", { workshopId: id })
          .then((lookup: Lookup) => useWorkshop.getState().update(lookup))
          .catch(() => undefined);
      }
    }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [preparing]);
}

function Lookups() {
  const { data: waiting } = useWaitingList();
  const { data: library } = useLibrary();
  const cards = useWorkshop((state) => state.cards);
  usePreparingPoll(cards);

  const stillWaiting = new Set(waiting?.map((item) => item.workshopId));
  const installed = new Set(library?.mods.map((mod) => mod.workshopId));
  const shown = cards.filter(({ opened, lookup }) => {
    if (!opened) return true;
    if (!lookup.item) return !installed.has(lookup.workshopId);
    return !waiting || stillWaiting.has(lookup.workshopId);
  });
  const step = shown.some((card) => card.opened)
    ? 3
    : shown.some((card) => card.lookup.item?.url)
      ? 2
      : 1;

  return (
    <div className="flex min-h-0 grow gap-6">
      <div className="flex min-w-0 flex-1 flex-col gap-4">
        <Steps current={step} />
        <LookupForm />
        {shown.length === 0 ? (
          <EmptyState
            icon={LinkIcon}
            title="Paste a Workshop link to start"
            description="Gatecrasher asks GGNetwork for the mod, then you download the zip in your own browser and import it here."
          />
        ) : (
          <div className="-mx-2 flex min-h-0 flex-col gap-4 overflow-y-auto px-2">
            {shown.map((card) => (
              <ResultCard key={card.lookup.workshopId} card={card} />
            ))}
          </div>
        )}
      </div>
      <WaitingPanel />
    </div>
  );
}

function SteamPageForm() {
  const [link, setLink] = useState("");
  const [error, setError] = useState<string | undefined>();

  return (
    <Panel>
      <form
        className="flex flex-col gap-2.5"
        onSubmit={(event) => {
          event.preventDefault();
          setError(undefined);
          openWorkshopItem(link.trim(), true).catch((failure: unknown) => {
            const report = reportOf(failure);
            if (report.kind === "badLink") setError(errorText(report));
            else showError(failure);
          });
        }}
      >
        <TextField
          label="Workshop link or ID"
          placeholder="steamcommunity.com/sharedfiles/filedetails/?id=1134256495"
          spellCheck={false}
          value={link}
          error={error}
          onChange={(event) => setLink(event.target.value)}
        />
        <div>
          <Button type="submit" size="sm" icon={ArrowSquareOut} disabled={!link.trim()}>
            Open in Steam
          </Button>
        </div>
      </form>
    </Panel>
  );
}

function SteamCopy() {
  const { data: library } = useLibrary();
  const { rescan } = useLibraryActions();
  const subscribed = library?.mods.filter((mod) => mod.source === "steam") ?? [];

  useEffect(() => {
    const onFocus = () => void rescan();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [rescan]);

  return (
    <div className="flex min-h-0 grow flex-col gap-4">
      <div className="grid shrink-0 grid-cols-2 gap-4">
        <SteamPageForm />
        <Panel className="flex items-start gap-3">
          <Info size={18} className="mt-px shrink-0 text-accent" />
          <div className="flex grow flex-col gap-1.5">
            <span className="text-14 font-semibold text-fg">
              Steam installs Workshop mods on this copy
            </span>
            <Text tone="muted" className="text-13">
              Subscribe to a mod on the Workshop, then come back here.
            </Text>
            <div className="mt-2 flex gap-2">
              <Button
                variant="primary"
                size="sm"
                icon={ArrowSquareOut}
                onClick={() => void openWorkshopBrowse(true).catch(showError)}
              >
                Browse the Workshop
              </Button>
              <Button size="sm" icon={ArrowsClockwise} onClick={() => void rescan()}>
                Rescan
              </Button>
            </div>
          </div>
        </Panel>
      </div>
      {subscribed.length > 0 && (
        <div className="flex min-h-0 flex-col gap-1">
          <SectionTitle className="shrink-0">
            Found in the Workshop folder
            <Count value={subscribed.length} tone="neutral" />
          </SectionTitle>
          <div className="-mx-2 min-h-0 overflow-y-auto px-2">
            {subscribed.map((mod) => (
              <div
                key={mod.key}
                className="flex min-h-16 items-center gap-3.5 border-b border-line"
              >
                <ModArt src={mod.image && imageUrl(mod.image)} />
                <div className="flex min-w-0 grow flex-col gap-1">
                  <span className="truncate text-14 font-medium text-fg" title={mod.title}>
                    {mod.title}
                  </span>
                  <Mono className="text-fg-faint">{mod.workshopId ?? mod.dlcName}</Mono>
                </div>
                <Tag tone={mod.enabled ? "accent" : "neutral"}>{mod.enabled ? "On" : "Off"}</Tag>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

export function WorkshopTab() {
  const game = useGame();
  return game.store === "steam" ? <SteamCopy /> : <Lookups />;
}
