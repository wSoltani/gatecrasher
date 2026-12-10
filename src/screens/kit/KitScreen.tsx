import {
  ArrowsClockwise,
  CaretDown,
  DotsThree,
  DownloadSimple,
  FolderOpen,
  Plus,
  PuzzlePiece,
  Trash,
  Warning,
} from "@phosphor-icons/react";
import { type ReactNode, useState } from "react";

import { Chip, Count, Dot, Kbd, StoreBadge, Tag } from "@/components/ui/badges";
import { Button, IconButton } from "@/components/ui/button";
import { Checkbox, Radio, RadioGroup } from "@/components/ui/choice";
import { Dialog } from "@/components/ui/dialog";
import { SearchField, Select, TextArea, TextField } from "@/components/ui/field";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { Segmented } from "@/components/ui/segmented";
import {
  Bar,
  DropArea,
  EmptyState,
  ErrorBlock,
  ModArt,
  Panel,
  ProblemText,
  Progress,
  Skeleton,
  Spinner,
} from "@/components/ui/surfaces";
import { Switch } from "@/components/ui/switch";
import { Tabs } from "@/components/ui/tabs";
import { Mono, PageTitle, SectionTitle } from "@/components/ui/text";
import { toast } from "@/components/ui/toast";

const SWATCHES = [
  "bg-canvas",
  "bg-sidebar",
  "bg-surface",
  "bg-raised",
  "bg-selected",
  "bg-line-3",
  "bg-accent",
  "bg-accent-soft",
  "bg-accent-selected",
  "bg-warn",
  "bg-warn-soft",
  "bg-danger",
  "bg-danger-soft",
];

const VARIANTS = ["primary", "secondary", "ghost", "danger", "link"] as const;
const SIZES = ["sm", "md", "lg"] as const;
const TABS = [
  { value: "overview", label: "Overview" },
  { value: "dependencies", label: "Dependencies", count: 2 },
  { value: "config", label: "Config" },
] as const;
const VIEWS = [
  { value: "settings", label: "Settings" },
  { value: "text", label: "Text" },
] as const;
const LANGUAGES = [
  { value: "int", label: "English" },
  { value: "fra", label: "French" },
] as const;

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <SectionTitle>{title}</SectionTitle>
      <div className="flex flex-wrap items-center gap-3">{children}</div>
    </section>
  );
}

/** Every control once, to check the kit by eye and with the measuring script. Development only. */
export function KitScreen() {
  const [on, setOn] = useState(true);
  const [checked, setChecked] = useState(true);
  const [choice, setChoice] = useState("a");
  const [tab, setTab] = useState<(typeof TABS)[number]["value"]>("overview");
  const [view, setView] = useState<(typeof VIEWS)[number]["value"]>("settings");
  const [language, setLanguage] = useState<(typeof LANGUAGES)[number]["value"]>("int");
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState(true);
  const [dialog, setDialog] = useState(false);

  return (
    <main className="mx-auto flex h-full max-w-[1100px] flex-col gap-8 overflow-y-auto p-8">
      <PageTitle description="Every control once">Kit</PageTitle>

      <Block title="Colours">
        {SWATCHES.map((swatch) => (
          <div key={swatch} className="flex flex-col gap-1.5">
            <div className={`${swatch} h-12 w-24 rounded-md border border-line-2`} />
            <Mono className="text-11 text-fg-muted">{swatch.slice(3)}</Mono>
          </div>
        ))}
      </Block>

      <Block title="Buttons">
        {SIZES.map((size) =>
          VARIANTS.map((variant) => (
            <Button key={`${size}-${variant}`} size={size} variant={variant}>
              {variant}
            </Button>
          )),
        )}
        <Button icon={DownloadSimple}>With icon</Button>
        <Button trailingIcon={CaretDown}>Menu</Button>
        <Button disabled>Disabled</Button>
        <IconButton icon={DotsThree} label="More" />
        <IconButton icon={ArrowsClockwise} label="Scan again" />
      </Block>

      <Block title="Choices">
        <Switch label="Example switch" checked={on} onCheckedChange={setOn} />
        <Switch
          label="Disabled switch"
          checked={false}
          onCheckedChange={() => undefined}
          disabled
        />
        <Checkbox checked={checked} onCheckedChange={setChecked} label="Turn on after installing" />
        <RadioGroup label="Example" value={choice} onValueChange={setChoice}>
          <Radio
            value="a"
            label="Write to my user settings"
            description="The game folder stays untouched."
          />
          <Radio value="b" label="Write to the game folder" />
        </RadioGroup>
        <Segmented label="View" value={view} onValueChange={setView} options={VIEWS} />
        <Chip active={filter} onClick={() => setFilter(!filter)}>
          All 42
        </Chip>
        <Chip trailingIcon={CaretDown}>More filters</Chip>
      </Block>

      <Block title="Fields">
        <TextField label="Profile name" defaultValue="Covert ops run" className="w-60" />
        <TextField
          label="With an error"
          defaultValue="Default"
          error="A profile has this name already"
          className="w-60"
        />
        <Select
          label="Language"
          value={language}
          onValueChange={setLanguage}
          options={LANGUAGES}
          className="w-48"
        />
        <SearchField
          label="Search mods"
          value={search}
          onValueChange={setSearch}
          className="w-60"
        />
        <TextArea label="Extra arguments" mono defaultValue="-log -autodebug" className="w-80" />
      </Block>

      <Block title="Tabs">
        <Tabs value={tab} onValueChange={setTab} items={TABS} />
      </Block>

      <Block title="Badges">
        <Tag>Workshop</Tag>
        <Tag tone="accent">Core</Tag>
        <Tag tone="warn">Needs update</Tag>
        <Tag tone="danger">Broken</Tag>
        <StoreBadge>Epic</StoreBadge>
        <Count value={3} />
        <Count value={12} tone="accent" />
        <Kbd>Ctrl K</Kbd>
        <span className="flex items-center gap-2 text-14 text-fg-2">
          Default profile <Dot /> 38 of 42 mods on
        </span>
        <ProblemText>Needs Community Highlander</ProblemText>
        <ProblemText tone="danger">Folder is missing</ProblemText>
      </Block>

      <Block title="Overlays">
        <Menu trigger={<Button trailingIcon={CaretDown}>Add mods</Button>}>
          <MenuItem icon={Plus}>From a file</MenuItem>
          <MenuItem icon={FolderOpen} description="A mod that is already unpacked">
            From a folder
          </MenuItem>
          <MenuSeparator />
          <MenuItem icon={Trash} danger>
            Remove
          </MenuItem>
        </Menu>
        <Button onClick={() => setDialog(true)}>Open dialog</Button>
        <Button
          onClick={() =>
            toast("3 mods turned on", { action: { label: "Undo", run: () => undefined } })
          }
        >
          Show toast
        </Button>
        <Button onClick={() => toast("Couldn’t write XComModOptions.ini", { tone: "error" })}>
          Show error toast
        </Button>
        <Dialog
          open={dialog}
          onOpenChange={setDialog}
          width={480}
          title="Permanently delete 14 mods (2.3 GB)?"
          description="The mods in the recycle area will be deleted from this PC. This can’t be undone."
          footer={
            <>
              <Button variant="ghost" onClick={() => setDialog(false)}>
                Cancel
              </Button>
              <Button variant="danger" icon={Trash} onClick={() => setDialog(false)}>
                Delete 14 mods
              </Button>
            </>
          }
        />
      </Block>

      <Block title="Surfaces">
        <div className="flex w-full flex-col gap-3">
          <Bar icon={Warning} tone="warn" actions={<Button size="sm">Open Checks</Button>}>
            XCOM 2 closed unexpectedly
          </Bar>
          <ErrorBlock actions={<Button size="sm">Test again</Button>}>
            Couldn’t write XComModOptions.ini: the file is read-only.
          </ErrorBlock>
          <Panel className="flex items-center gap-4 p-4">
            <ModArt />
            <div className="flex grow flex-col gap-2">
              <Skeleton className="h-3 w-64" />
              <Skeleton className="h-2.5 w-40" />
            </div>
            <Progress value={42} label="Downloading" className="w-60" />
            <Spinner />
          </Panel>
          <DropArea
            title="Drop a mod here"
            description="A .zip, .7z or .rar file, or a mod folder"
          />
          <EmptyState
            icon={PuzzlePiece}
            title="No mods yet"
            description="Add your first mod from a file or the Workshop."
          />
        </div>
      </Block>
    </main>
  );
}
