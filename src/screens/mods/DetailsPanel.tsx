import { useGame } from "@/app/context";
import { useLibraryActions } from "@/app/library";
import { Switch } from "@/components/ui/switch";
import { type TabItem, TabPanel, Tabs } from "@/components/ui/tabs";
import { Breakable } from "@/components/ui/text";
import { ConfigEditor } from "@/features/config/ConfigEditor";
import { guarded } from "@/features/config/guard";
import { bytes, shortDate, sourceName } from "@/lib/format";
import { imageUrl } from "@/lib/ipc";
import type { Library, Mod } from "@/lib/types";

import { Conflicts } from "./tabs/Conflicts";
import { Dependencies } from "./tabs/Dependencies";
import { FolderError, Overview } from "./tabs/Overview";
import { activeClashes, unmetNeeds } from "./tabs/relations";

export type DetailsTab = "overview" | "dependencies" | "conflicts" | "config";

interface DetailsPanelProps {
  mod: Mod;
  library: Library;
  tab: DetailsTab;
  onTabChange: (tab: DetailsTab) => void;
  paused: boolean;
}

const ART_SHADE = "linear-gradient(180deg, rgb(8 9 11 / 0) 30%, rgb(8 9 11 / 0.88) 100%)";
const scrolling = "flex flex-col gap-3.5 overflow-y-auto px-5 py-4";

export function DetailsPanel({ mod, library, tab, onTabChange, paused }: DetailsPanelProps) {
  const game = useGame();
  const { setEnabled, rescan } = useLibraryActions();
  const failed = mod.error !== null;

  const summary = [
    sourceName(mod.source),
    bytes(mod.size),
    mod.installedAt !== null && `installed ${shortDate(mod.installedAt)}`,
  ]
    .filter(Boolean)
    .join(", ");

  const tabs: TabItem<DetailsTab>[] = [
    { value: "overview", label: "Overview" },
    {
      value: "dependencies",
      label: "Dependencies",
      count: unmetNeeds(mod, library.mods, game.edition),
    },
    { value: "conflicts", label: "Conflicts", count: activeClashes(mod, library.mods) },
    { value: "config", label: "Config" },
  ];

  return (
    <aside
      aria-label="Mod details"
      className="flex min-h-0 w-[380px] shrink-0 flex-col border-l border-line bg-sidebar"
    >
      <div
        className="relative h-[200px] shrink-0 bg-[#14161a] bg-cover bg-center"
        style={{
          backgroundImage: mod.image ? `${ART_SHADE}, url("${imageUrl(mod.image)}")` : ART_SHADE,
        }}
      >
        <div className="absolute right-4 bottom-3.5 left-5 flex items-end gap-3">
          <div className="flex min-w-0 grow flex-col gap-1">
            <h2
              className="m-0 line-clamp-4 font-display text-26 leading-7 font-bold wrap-break-word text-on-art"
              data-selectable
            >
              <Breakable name={mod.title} />
            </h2>
            <span className="text-13 leading-[18px] text-on-art-2">
              {failed ? "Couldn’t read this mod’s folder" : summary}
            </span>
          </div>
          {!failed && (
            <Switch
              label={mod.title}
              checked={mod.enabled}
              disabled={paused}
              onCheckedChange={(enabled) => void setEnabled([mod.key], enabled)}
            />
          )}
        </div>
      </div>
      {failed ? (
        <div className={scrolling}>
          <FolderError mod={mod} onRetry={() => void rescan()} />
        </div>
      ) : (
        <Tabs
          value={tab}
          onValueChange={(next) => guarded(() => onTabChange(next))}
          items={tabs}
          className="grow"
          listClassName="gap-[18px] px-5"
        >
          <TabPanel value="overview" className={scrolling}>
            <Overview mod={mod} paused={paused} />
          </TabPanel>
          <TabPanel value="dependencies" className={scrolling}>
            <Dependencies mod={mod} mods={library.mods} findings={library.findings} />
          </TabPanel>
          <TabPanel value="conflicts" className={scrolling}>
            <Conflicts mod={mod} mods={library.mods} paused={paused} />
          </TabPanel>
          <TabPanel value="config" className="flex flex-col px-5 py-4">
            <ConfigEditor key={mod.key} mod={mod} />
          </TabPanel>
        </Tabs>
      )}
    </aside>
  );
}
