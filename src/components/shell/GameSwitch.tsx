import { CaretDown, Check, FolderPlus } from "@phosphor-icons/react";

import { useApp, useGame } from "@/app/context";
import { installsOf, useAddGameFolder, useModCounts } from "@/app/games";
import { StoreBadge } from "@/components/ui/badges";
import { Menu, MenuGroup, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { editionName, plural, storeName } from "@/lib/format";

export function GameSwitch() {
  const { games, switchGame } = useApp();
  const game = useGame();
  const { data: counts } = useModCounts();
  const addFolder = useAddGameFolder();

  return (
    <Menu
      width={300}
      alignOffset={12}
      trigger={
        <button
          type="button"
          className="flex h-full w-full items-center gap-2 px-[22px] text-left text-13 leading-none font-medium text-fg -outline-offset-2 hover:bg-hover data-[popup-open]:bg-hover"
        >
          <StoreBadge>{storeName(game.store)}</StoreBadge>
          <span className="cap-truncate grow">{editionName(game.edition)}</span>
          <CaretDown size={14} className="shrink-0 text-fg-muted" />
        </button>
      }
    >
      {installsOf(games).map((install) => (
        <MenuGroup key={install.label} label={install.label}>
          {install.games.map((each) => {
            const count = counts?.[each.id];
            return (
              <MenuItem
                key={each.id}
                indent
                description={count === undefined ? undefined : plural(count, "mod")}
                trailing={
                  each.id === game.id && (
                    <Check size={16} className="mt-[7px] shrink-0 text-accent" />
                  )
                }
                onClick={() => void switchGame(each.id)}
              >
                {editionName(each.edition)}
              </MenuItem>
            );
          })}
        </MenuGroup>
      ))}
      <MenuSeparator />
      <MenuItem icon={FolderPlus} onClick={() => void addFolder()}>
        Add game folder
      </MenuItem>
    </Menu>
  );
}
