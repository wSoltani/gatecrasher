import { ArrowsClockwise, CaretDown, SortAscending } from "@phosphor-icons/react";
import { useMemo, useState } from "react";

import { Chip } from "@/components/ui/badges";
import { Button, IconButton } from "@/components/ui/button";
import { SearchField } from "@/components/ui/field";
import {
  Menu,
  MenuCheckboxItem,
  MenuGroup,
  MenuRadioGroup,
  MenuRadioItem,
} from "@/components/ui/menu";
import { Spinner } from "@/components/ui/surfaces";
import { sourceName } from "@/lib/format";
import type { Mod, Source } from "@/lib/types";

import { allTags, extraFilters, SORTS, type StateFilter, useModsView } from "./filters";

function toggled<T>(list: T[], value: T, on: boolean): T[] {
  return on ? [...list, value] : list.filter((each) => each !== value);
}

function unique<T>(values: T[]): T[] {
  return [...new Set(values)];
}

interface ToolbarProps {
  mods: Mod[];
  problems: number;
  disabled?: boolean;
  onRescan: () => Promise<void>;
}

export function Toolbar({ mods, problems, disabled = false, onRescan }: ToolbarProps) {
  const { filters, sort, setFilters, setSort } = useModsView();
  const [scanning, setScanning] = useState(false);

  const { sources, categories, tags } = useMemo(
    () => ({
      sources: unique(mods.map((mod) => mod.source)),
      categories: unique(mods.flatMap((mod) => (mod.category ? [mod.category] : []))).sort(),
      tags: unique(mods.flatMap(allTags)).sort(),
    }),
    [mods],
  );

  const stateChip = (state: StateFilter, label: string) => (
    <Chip
      active={filters.state === state}
      disabled={disabled}
      onClick={() => setFilters({ state })}
    >
      {label}
    </Chip>
  );

  const rescan = async () => {
    setScanning(true);
    await onRescan();
    setScanning(false);
  };

  const extra = extraFilters(filters);
  const hasMore = sources.length > 1 || categories.length > 0 || tags.length > 0;

  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2">
      <SearchField
        label="Search mods"
        className="w-[220px] @max-[700px]:w-auto @max-[700px]:grow"
        value={filters.search}
        onValueChange={(search) => setFilters({ search })}
      />
      <div className="flex items-center gap-2 @max-[700px]:order-last @max-[700px]:basis-full">
        {stateChip("all", `All ${mods.length}`)}
        {stateChip("on", "On")}
        {stateChip("off", "Off")}
        {stateChip("problems", problems > 0 ? `Problems ${problems}` : "Problems")}
        {hasMore && (
          <Menu
            width={240}
            trigger={
              <Chip active={extra > 0} trailingIcon={CaretDown} disabled={disabled}>
                {extra > 0 ? `More filters ${extra}` : "More filters"}
              </Chip>
            }
          >
            <div className="max-h-[420px] overflow-y-auto">
              {sources.length > 1 && (
                <MenuGroup label="Source">
                  {sources.map((source: Source) => (
                    <MenuCheckboxItem
                      key={source}
                      checked={filters.sources.includes(source)}
                      onCheckedChange={(on) =>
                        setFilters({ sources: toggled(filters.sources, source, on) })
                      }
                    >
                      {sourceName(source)}
                    </MenuCheckboxItem>
                  ))}
                </MenuGroup>
              )}
              {categories.length > 0 && (
                <MenuGroup label="Category">
                  {categories.map((category) => (
                    <MenuCheckboxItem
                      key={category}
                      checked={filters.categories.includes(category)}
                      onCheckedChange={(on) =>
                        setFilters({ categories: toggled(filters.categories, category, on) })
                      }
                    >
                      {category}
                    </MenuCheckboxItem>
                  ))}
                </MenuGroup>
              )}
              {tags.length > 0 && (
                <MenuGroup label="Tag">
                  {tags.map((tag) => (
                    <MenuCheckboxItem
                      key={tag}
                      checked={filters.tags.includes(tag)}
                      onCheckedChange={(on) => setFilters({ tags: toggled(filters.tags, tag, on) })}
                    >
                      {tag}
                    </MenuCheckboxItem>
                  ))}
                </MenuGroup>
              )}
            </div>
          </Menu>
        )}
      </div>
      <span className="ml-auto flex items-center gap-1">
        <Menu
          width={180}
          align="end"
          trigger={
            <Button
              variant="ghost"
              size="sm"
              icon={SortAscending}
              disabled={disabled}
              aria-label="Sort by"
            >
              {SORTS.find((each) => each.value === sort)?.label}
            </Button>
          }
        >
          <MenuRadioGroup value={sort} onValueChange={setSort}>
            {SORTS.map((each) => (
              <MenuRadioItem key={each.value} value={each.value}>
                {each.label}
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </Menu>
        {scanning ? (
          <span
            className="flex size-8 items-center justify-center"
            role="status"
            aria-label="Reading mod folders"
          >
            <Spinner />
          </span>
        ) : (
          <IconButton
            icon={ArrowsClockwise}
            label="Rescan mod folders"
            iconSize={16}
            disabled={disabled}
            onClick={() => void rescan()}
          />
        )}
      </span>
    </div>
  );
}
