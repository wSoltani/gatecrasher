import { useQueryClient } from "@tanstack/react-query";
import {
  Copy,
  DotsThree,
  DownloadSimple,
  Export,
  PencilSimple,
  Plus,
  Trash,
  UsersThree,
} from "@phosphor-icons/react";
import { type FormEvent, useState } from "react";

import { useGame } from "@/app/context";
import { showError, useLibrary, useLibraryActions } from "@/app/library";
import { profilesKey, useProfiles, useSwitchProfile } from "@/app/profiles";
import { useUi } from "@/app/store";
import { Page, PageScroll } from "@/components/shell/Page";
import { Dot, Tag } from "@/components/ui/badges";
import { Button, IconButton } from "@/components/ui/button";
import { Radio, RadioGroup } from "@/components/ui/choice";
import { TextField } from "@/components/ui/field";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { ErrorBlock, Panel, Skeleton } from "@/components/ui/surfaces";
import { PageHead, SectionTitle } from "@/components/ui/text";
import { toast } from "@/components/ui/toast";
import { errorText } from "@/lib/copy";
import { cn } from "@/lib/cn";
import { day, editionName, plural, shortDate } from "@/lib/format";
import { call, files, reportOf } from "@/lib/ipc";
import type { Profile } from "@/lib/types";

import { ImportDialog } from "./ImportDialog";

const PROFILE_EXTENSION = "gcprofile";

function lastUsed(profile: Profile): string {
  if (profile.active) return "In use now";
  if (profile.usedAt === null) return "Never used";
  const when = day(profile.usedAt);
  return when === "Today" || when === "Yesterday"
    ? `Used ${when.toLowerCase()}`
    : `Used ${shortDate(profile.usedAt)}`;
}

function nameProblem(name: string, profiles: Profile[], self?: Profile): string | null {
  const trimmed = name.trim();
  if (!trimmed) return "Give the profile a name.";
  const taken = profiles.some(
    (each) => each.id !== self?.id && each.name.toLowerCase() === trimmed.toLowerCase(),
  );
  return taken ? `There is already a profile called ${trimmed}. Use another name.` : null;
}

function NewProfileForm({
  profiles,
  modsOn,
  onDone,
}: {
  profiles: Profile[];
  modsOn: number;
  onDone: () => void;
}) {
  const game = useGame();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [start, setStart] = useState<"copy" | "empty">("copy");
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const create = async (event: FormEvent) => {
    event.preventDefault();
    const invalid = nameProblem(name, profiles);
    setProblem(invalid);
    if (invalid) return;
    setBusy(true);
    try {
      const created = await call("create_profile", {
        gameId: game.id,
        name: name.trim(),
        copyCurrent: start === "copy",
      });
      await client.invalidateQueries({ queryKey: profilesKey(game.id) });
      toast(`Created ${created.name}`);
      onDone();
    } catch (error) {
      setProblem(errorText(reportOf(error)));
      setBusy(false);
    }
  };

  return (
    <Panel className="max-w-[900px] shrink-0 py-[18px]">
      <form className="flex flex-col gap-3.5" onSubmit={(event) => void create(event)}>
        <SectionTitle>New profile</SectionTitle>
        <TextField
          autoFocus
          label="Name"
          className="w-[360px]"
          value={name}
          error={problem}
          onChange={(event) => setName(event.target.value)}
        />
        <div className="flex flex-col gap-2">
          <span className="text-13 font-medium text-fg-2">Start from</span>
          <RadioGroup label="Start from" className="gap-2" value={start} onValueChange={setStart}>
            <Radio
              value="copy"
              label="A copy of the mods on now"
              description={plural(modsOn, "mod")}
            />
            <Radio value="empty" label="No mods on" />
          </RadioGroup>
        </div>
        <div className="flex gap-2">
          <Button type="submit" variant="primary" disabled={busy}>
            Create profile
          </Button>
          <Button variant="ghost" onClick={onDone}>
            Cancel
          </Button>
        </div>
      </form>
    </Panel>
  );
}

function RenameField({
  profile,
  profiles,
  onDone,
}: {
  profile: Profile;
  profiles: Profile[];
  onDone: () => void;
}) {
  const game = useGame();
  const client = useQueryClient();
  const [name, setName] = useState(profile.name);
  const problem = name.trim() === profile.name ? null : nameProblem(name, profiles, profile);

  const save = async () => {
    if (problem || name.trim() === profile.name) return onDone();
    try {
      await call("rename_profile", { profileId: profile.id, name: name.trim() });
      await client.invalidateQueries({ queryKey: profilesKey(game.id) });
      void client.invalidateQueries({ queryKey: ["library", game.id] });
    } catch (error) {
      showError(error);
    }
    onDone();
  };

  return (
    <div className="flex flex-col gap-1">
      <input
        autoFocus
        aria-label={`New name for ${profile.name}`}
        aria-invalid={problem ? true : undefined}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={() => void save()}
        onKeyDown={(event) => {
          if (event.key === "Enter") void save();
          if (event.key === "Escape") onDone();
        }}
        className={cn(
          "h-8 w-[280px] rounded-md border bg-field px-2 text-14 text-fg outline-offset-0",
          problem ? "border-danger" : "border-line-2",
        )}
      />
      {problem && (
        <span role="alert" className="text-12 text-danger">
          {problem}
        </span>
      )}
    </div>
  );
}

function ProfileRow({
  profile,
  profiles,
  paused,
}: {
  profile: Profile;
  profiles: Profile[];
  paused: boolean;
}) {
  const game = useGame();
  const client = useQueryClient();
  const { undo } = useLibraryActions();
  const switchProfile = useSwitchProfile();
  const [renaming, setRenaming] = useState(false);
  const refresh = () => client.invalidateQueries({ queryKey: profilesKey(game.id) });

  const duplicate = async () => {
    try {
      const copy = await call("duplicate_profile", { profileId: profile.id });
      await refresh();
      toast(`Created ${copy.name}`);
    } catch (error) {
      showError(error);
    }
  };

  const exportFile = async () => {
    const file = await files.pickSave({
      title: "Export profile",
      name: `${profile.name}.${PROFILE_EXTENSION}`,
      extensions: [PROFILE_EXTENSION],
    });
    if (!file) return;
    try {
      await call("export_profile", { profileId: profile.id, file });
      toast(`Exported ${profile.name}`);
    } catch (error) {
      showError(error);
    }
  };

  const remove = async () => {
    try {
      const activityId = await call("delete_profile", { profileId: profile.id });
      await refresh();
      void client.invalidateQueries({ queryKey: ["activity"] });
      toast(`Deleted ${profile.name}`, {
        action: { label: "Undo", run: () => void undo(activityId).then(refresh) },
      });
    } catch (error) {
      showError(error);
    }
  };

  return (
    <div
      className={cn(
        "flex min-h-16 items-center gap-4 rounded-md px-3",
        profile.active && "bg-selected",
      )}
    >
      <span className="flex size-9 shrink-0 items-center justify-center rounded-md bg-raised text-fg-muted">
        <UsersThree size={18} />
      </span>
      <div className="flex min-w-0 grow flex-col gap-1">
        {renaming ? (
          <RenameField profile={profile} profiles={profiles} onDone={() => setRenaming(false)} />
        ) : (
          <span className="truncate text-14 font-medium text-fg">{profile.name}</span>
        )}
        <span className="flex items-center gap-2 text-12 text-fg-faint">
          {plural(profile.mods.length, "mod")} on
          <Dot />
          {lastUsed(profile)}
        </span>
      </div>
      {profile.active ? (
        <Tag tone="accent">Active</Tag>
      ) : (
        <Button size="sm" disabled={paused} onClick={() => void switchProfile(profile)}>
          Switch
        </Button>
      )}
      <Menu
        width={200}
        align="end"
        trigger={<IconButton icon={DotsThree} label={`More for ${profile.name}`} />}
      >
        <MenuItem icon={PencilSimple} onClick={() => setRenaming(true)}>
          Rename
        </MenuItem>
        <MenuItem icon={Copy} onClick={() => void duplicate()}>
          Duplicate
        </MenuItem>
        <MenuItem icon={Export} onClick={() => void exportFile()}>
          Export
        </MenuItem>
        <MenuSeparator />
        <MenuItem icon={Trash} danger disabled={profile.active} onClick={() => void remove()}>
          Delete
        </MenuItem>
      </Menu>
    </div>
  );
}

export function ProfilesScreen() {
  const game = useGame();
  const client = useQueryClient();
  const profiles = useProfiles();
  const { data: library } = useLibrary();
  const paused = useUi((state) => state.play === "running");
  const [creating, setCreating] = useState(false);
  const [importing, setImporting] = useState<string | null>(null);

  const chooseImport = async () => {
    const file = await files.pick({
      title: "Choose a profile file",
      extensions: [PROFILE_EXTENSION, "json"],
    });
    if (file) setImporting(file);
  };

  const list = profiles.data ?? [];
  const modsOn = library?.mods.filter((mod) => mod.enabled).length ?? 0;

  return (
    <Page>
      <PageHead
        title="Profiles"
        description={`A profile is a set of mods that are on, for ${editionName(game.edition)}. Changes save to the active profile by themselves.`}
      >
        <Button icon={DownloadSimple} onClick={() => void chooseImport()}>
          Import profile
        </Button>
        <Button variant="primary" icon={Plus} disabled={creating} onClick={() => setCreating(true)}>
          New profile
        </Button>
      </PageHead>
      <PageScroll className="flex flex-col gap-4">
        {creating && (
          <NewProfileForm profiles={list} modsOn={modsOn} onDone={() => setCreating(false)} />
        )}
        {profiles.isError && <ErrorBlock>{errorText(reportOf(profiles.error))}</ErrorBlock>}
        <div className="flex max-w-[900px] shrink-0 flex-col gap-0.5">
          {profiles.isPending &&
            [0, 1].map((index) => (
              <div key={index} aria-hidden className="flex h-16 items-center gap-4 px-3">
                <Skeleton className="size-9 rounded-md" />
                <Skeleton className="h-3.5 w-48" />
              </div>
            ))}
          {list.map((profile) => (
            <ProfileRow key={profile.id} profile={profile} profiles={list} paused={paused} />
          ))}
        </div>
        {list.length === 1 && !creating && (
          <div className="flex max-w-[900px] shrink-0 flex-col items-center gap-2.5 rounded-lg border border-dashed border-line-3 py-10 text-center">
            <UsersThree size={28} className="text-fg-muted" />
            <SectionTitle>Save your current mods as a profile to switch between sets</SectionTitle>
            <p className="m-0 text-14 text-fg-muted">
              Keep a vanilla-plus set and a heavy set, and switch in one step.
            </p>
            <Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>
              New profile
            </Button>
          </div>
        )}
      </PageScroll>
      {importing && (
        <ImportDialog
          key={importing}
          file={importing}
          onClose={() => setImporting(null)}
          onChooseAnother={() => void chooseImport()}
          onImported={(profile, added) => {
            setImporting(null);
            void client.invalidateQueries({ queryKey: profilesKey(game.id) });
            void client.invalidateQueries({ queryKey: ["waiting"] });
            void client.invalidateQueries({ queryKey: ["activity"] });
            toast(
              added > 0
                ? `Imported ${profile.name} and added ${plural(added, "mod")} to the Workshop list`
                : `Imported ${profile.name}`,
            );
          }}
        />
      )}
    </Page>
  );
}
