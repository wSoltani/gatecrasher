export type Store = "steam" | "epic" | "gog" | "other";
export type Edition = "base" | "wotc";
export type WriteMethod = "user" | "default";
export type LaunchMethod = "direct" | "store";
export type RootKind = "default" | "workshop" | "custom";
export type Theme = "dark" | "light" | "system";
export type Channel = "stable" | "beta";
export type Source = "workshop" | "nexus" | "gitHub" | "manual" | "steam";

export interface ModRoot {
  path: string;
  kind: RootKind;
}

export interface LaunchOptions {
  flags: string[];
  language: string | null;
  extra: string;
}

export interface Game {
  id: number;
  store: Store;
  edition: Edition;
  root: string;
  configDir: string;
  modRoots: ModRoot[];
  writeMethod: WriteMethod;
  launchMethod: LaunchMethod;
  launchOptions: LaunchOptions;
  /** The Wine prefix a Windows copy runs in on Linux. */
  prefix: string | null;
  /** The Mac version's game data folder, which holds its xcomgame folder. */
  dataDir: string | null;
}

export interface Settings {
  theme: Theme;
  channel: Channel;
  checkUpdatesOnStart: boolean;
  backupsToKeep: number;
  setupDone: boolean;
  activeGame: number | null;
  turnOnAfterInstall: boolean;
  keepArchives: boolean;
  sendUsageData: boolean;
  /** Whether the person has been shown what a usage report holds. */
  usageDataShown: boolean;
}

/** Everything a usage report holds. */
export interface UsageReport {
  installId: string;
  appVersion: string;
  games: { store: Store; edition: Edition; mods: string }[];
}

export interface Boot {
  games: Game[];
  settings: Settings;
  version: string;
  logFile: string;
}

export interface FoundInstall {
  store: Store;
  root: string;
  editions: Edition[];
  workshopDir: string | null;
  prefix: string | null;
  /** Where each edition of the Mac version keeps its xcomgame folder, found or chosen. */
  dataDirs: Partial<Record<Edition, string>>;
  /** Editions of the Mac version whose data folder wasn't found. */
  missingData: Edition[];
}

export type ErrorKind =
  | "accessDenied"
  | "io"
  | "internal"
  | "network"
  | "archive"
  | "noMod"
  | "workshop"
  | "cancelled"
  | "badLink"
  | "notAGameFolder"
  | "gameRunning"
  | "notFound"
  | "invalid"
  | "epicPatchGame"
  | "epicPatchHighlander";

export interface ErrorReport {
  kind: ErrorKind;
  message: string;
  subject: string | null;
}

export interface Declaration {
  subject: string;
  displayName: string | null;
  required: string[];
  incompatible: string[];
  ignoreRequired: string[];
  runBefore: string[];
  runAfter: string[];
  runGroup: "first" | "standard" | "last";
}

export interface ClassOverride {
  baseClass: string;
  modClass: string;
}

/** Another Workshop item that a mod's Workshop page lists as required. */
export interface Needed {
  workshopId: number;
  title: string;
}

export interface Mod {
  key: string;
  dlcName: string;
  title: string;
  description: string;
  category: string | null;
  tags: string[];
  userTags: string[];
  /** The user's own text in place of `description`. */
  userDescription: string | null;
  folder: string;
  source: Source;
  workshopId: number | null;
  version: string | null;
  requiresXpack: boolean;
  image: string | null;
  size: number;
  installedAt: number | null;
  enabled: boolean;
  broken: boolean;
  hasArchive: boolean;
  usesHighlander: boolean;
  configFiles: string[];
  declarations: Declaration[];
  /** What the mod's Workshop page lists as required; null until the page has been read. */
  needs: Needed[] | null;
  /** How many texture positions in the mod's packages differ from where this game keeps them. */
  misplacedTextures: number;
  /** The mod's cooked packages that were read in full when its textures were checked. */
  readPackages: number;
  /** The mod's cooked packages that could not be read in full, as paths in its folder. */
  unreadPackages: string[];
  overrides: ClassOverride[];
  error: string | null;
}

export type Check =
  | "epicPatch"
  | "highlander"
  | "alienHunters"
  | "steamTextures"
  | "unreadPackages"
  | "missingRequired"
  | "incompatible"
  | "wrongGame"
  | "duplicate"
  | "classClash"
  | "runOrderCycle"
  | "missingFlag";

export interface ModRef {
  key: string;
  dlcName: string;
  title: string;
}

export type Fix =
  | { kind: "turnOn"; key: string; title: string }
  | { kind: "turnOff"; key: string; title: string }
  | { kind: "installCore"; dlcName: string }
  | { kind: "find"; name: string }
  | { kind: "workshop"; workshopId: number; title: string }
  | { kind: "keepCopy"; key: string; folder: string }
  | { kind: "addFlag"; keys: string[] }
  | { kind: "epicPatch" }
  | { kind: "patchTextures"; key: string; title: string };

export interface Finding {
  id: string;
  check: Check;
  blocking: boolean;
  mods: ModRef[];
  target: string | null;
  targetInstalled: boolean;
  order: [string, string][];
  fixes: Fix[];
  ignored: boolean;
}

export interface Crash {
  error: string | null;
  culprit: string | null;
  cause: "steamTextures" | null;
  log: string;
}

export type ResetStep = "noMods" | "options" | "withMods" | "done";

export type GuidedFix =
  | { kind: "reset"; step: ResetStep; saved: string[]; backup: string | null }
  | { kind: "verify"; store: Store }
  | {
      kind: "search";
      saved: string[];
      kept: string[];
      suspects: string[];
      testing: string[];
      round: number;
      rounds: number;
      backup: string | null;
    };

export interface Library {
  gameId: number;
  mods: Mod[];
  findings: Finding[];
  profile: { id: number; name: string };
  running: boolean;
  crash: Crash | null;
  fix: GuidedFix | null;
}

export interface Outcome {
  library: Library;
  activityId: number | null;
}

export type Change =
  | {
      kind:
        | "installed"
        | "removed"
        | "restored"
        | "turnedOn"
        | "turnedOff"
        | "flagAdded"
        | "texturesPatched";
      mods: string[];
    }
  | { kind: "profileSwitched"; from: string; to: string }
  | { kind: "profileDeleted" | "profileImported" | "downloaded"; name: string }
  | { kind: "duplicateResolved"; kept: string }
  | { kind: "configSaved" | "configRestored"; file: string; title: string }
  | { kind: "backupRestored"; file: string }
  | { kind: "epicPatched" | "settingsReset" | "settingsRestored" }
  | { kind: "recycleEmptied"; mods: number; bytes: number };

export interface Activity {
  id: number;
  gameId: number | null;
  at: number;
  change: Change;
  canUndo: boolean;
  undone: boolean;
  backupId: number | null;
}

export interface PlannedMod {
  dlcName: string;
  title: string;
  size: number;
  requiresXpack: boolean;
  workshopId: number | null;
  archiveFolder: string | null;
  installed: string | null;
  otherGame: number | null;
  needs: string[];
}

export interface InstallPlan {
  token: string;
  sourceName: string;
  mods: PlannedMod[];
}

export interface InstallRequest {
  token: string;
  mods: { dlcName: string; replace: boolean; gameId: number | null }[];
  turnOn: boolean;
  keepArchive: boolean;
  source: Source;
  version: string | null;
}

export type WorkshopProblem =
  | "notFound"
  | "otherGame"
  | "dailyLimit"
  | "needsAccount"
  | "tooBig"
  | "refused"
  | "adultContent"
  | "membersOnly"
  | "notResponding";

export interface WorkshopItem {
  workshopId: number;
  name: string;
  size: string;
  image: string | null;
  url: string | null;
  queuePosition: number | null;
}

export interface Lookup {
  workshopId: number;
  item: WorkshopItem | null;
  problem: WorkshopProblem | null;
}

export interface Waiting {
  workshopId: number;
  name: string;
  size: string;
  url: string | null;
  addedAt: number;
  openedAt: number | null;
}

export interface Release {
  version: string;
  publishedAt: string | null;
  assetName: string;
  size: number;
  url: string;
}

export interface CoreModStatus {
  dlcName: string;
  name: string;
  summary: string;
  repo: string;
  edition: Edition;
  installed: boolean;
  installedVersion: string | null;
  latest: Release | null;
  updateAvailable: boolean;
  error: string | null;
}

export interface Profile {
  id: number;
  gameId: number;
  name: string;
  mods: string[];
  active: boolean;
  createdAt: number;
  usedAt: number | null;
}

export interface ProfileFile {
  gatecrasher: number;
  name: string;
  edition: Edition;
  mods: { dlcName: string; title: string; workshopId: number | null; installed: boolean }[];
}

export interface PlayState {
  running: boolean;
  crash: Crash | null;
}

export interface Recycled {
  id: number;
  gameId: number | null;
  dlcName: string;
  title: string;
  original: string;
  stored: string;
  size: number;
  removedAt: number;
}

export interface StorageSummary {
  archives: number;
  archiveBytes: number;
  recycled: Recycled[];
  recycledBytes: number;
}

export interface BackupEntry {
  id: number;
  gameId: number | null;
  original: string;
  stored: string;
  at: number;
  pristine: boolean;
  fileName: string;
  size: number;
}

export interface Folders {
  gameDir: string;
  exeFound: boolean;
  dataDir: string | null;
  dataDirFound: boolean;
  configDir: string;
  configDirExists: boolean;
  modRoots: (ModRoot & { exists: boolean })[];
}

export interface WriteTest {
  file: string;
  error: ErrorReport | null;
}

export interface WriteTests {
  user: WriteTest;
  default: WriteTest;
}

export interface ConfigFile {
  text: string;
  canRestore: boolean;
}

export interface UpdateInfo {
  version: string;
  notes: string | null;
}

export type DownloadState =
  | { status: "running" }
  | { status: "done"; path: string; version: string }
  | { status: "failed"; message: string }
  | { status: "cancelled" };

/** An install can be stopped until it is finishing. */
export type InstallStep = "unpacking" | "copying" | "keepingArchive" | "checking" | "finishing";

export type AppEvent =
  | { type: "game"; gameId: number; state: "starting" | "running" | "stopped" }
  | { type: "library"; gameId: number }
  | { type: "install"; token: string; step: InstallStep; done: number; total: number }
  | { type: "patch"; key: string; done: number; total: number }
  | {
      type: "download";
      id: number;
      name: string;
      received: number;
      total: number | null;
      state: DownloadState;
    };

/** Every command the core answers, with its arguments and reply. */
export interface Commands {
  boot: { args: void; reply: Boot };
  save_settings: { args: { settings: Settings }; reply: null };
  usage_report: { args: void; reply: UsageReport };
  report_usage: { args: void; reply: null };
  detect_installs: { args: void; reply: FoundInstall[] };
  inspect_game_folder: { args: { folder: string }; reply: FoundInstall };
  add_install: { args: { install: FoundInstall }; reply: Game[] };
  inspect_data_folder: { args: { folder: string }; reply: string };
  set_data_dir: { args: { gameId: number; folder: string }; reply: Game };
  remove_game: { args: { gameId: number }; reply: Game[] };
  mod_counts: { args: void; reply: Record<number, number> };
  game_folders: { args: { gameId: number }; reply: Folders };
  set_config_dir: { args: { gameId: number; folder: string }; reply: Game };
  add_mod_root: { args: { gameId: number; folder: string }; reply: Game };
  remove_mod_root: { args: { gameId: number; folder: string }; reply: Game };
  create_mod_root: { args: { gameId: number; folder: string }; reply: null };
  set_write_method: { args: { gameId: number; method: WriteMethod }; reply: Game };
  set_launch: {
    args: { gameId: number; method: LaunchMethod; options: LaunchOptions };
    reply: Game;
  };
  test_writing: { args: { gameId: number }; reply: WriteTests };
  finish_setup: { args: void; reply: Settings };
  library: { args: { gameId: number; rescan: boolean }; reply: Library };
  set_enabled: { args: { gameId: number; keys: string[]; enabled: boolean }; reply: Outcome };
  remove_mods: { args: { gameId: number; keys: string[] }; reply: Outcome };
  apply_fix: { args: { gameId: number; fix: Fix }; reply: Outcome };
  ignore_finding: { args: { gameId: number; finding: string; ignored: boolean }; reply: Library };
  set_mod_tags: { args: { gameId: number; dlcName: string; tags: string[] }; reply: null };
  set_mod_description: {
    args: { gameId: number; dlcName: string; description: string | null };
    reply: null;
  };
  set_mod_broken: { args: { gameId: number; dlcName: string; broken: boolean }; reply: null };
  undo: { args: { activityId: number }; reply: Library | null };
  activity: { args: { before: number | null; limit: number }; reply: Activity[] };
  read_config: { args: { gameId: number; key: string; file: string }; reply: ConfigFile };
  write_config: {
    args: { gameId: number; key: string; file: string; text: string };
    reply: ConfigFile;
  };
  restore_config: { args: { gameId: number; key: string; file: string }; reply: ConfigFile };
  inspect_install: { args: { gameId: number; source: string }; reply: InstallPlan };
  cancel_install: { args: { token: string }; reply: null };
  install: { args: { gameId: number; request: InstallRequest }; reply: Outcome };
  kept_archive: { args: { gameId: number; dlcName: string }; reply: string };
  workshop_lookup: { args: { input: string }; reply: Lookup[] };
  workshop_item: { args: { workshopId: number }; reply: Lookup };
  waiting_list: { args: void; reply: Waiting[] };
  add_waiting: { args: { item: WorkshopItem; opened: boolean }; reply: Waiting[] };
  forget_waiting: { args: { workshopId: number }; reply: Waiting[] };
  core_mods: { args: { gameId: number }; reply: CoreModStatus[] };
  download_core_mod: { args: { dlcName: string }; reply: number };
  cancel_download: { args: { id: number }; reply: null };
  profiles: { args: { gameId: number }; reply: Profile[] };
  create_profile: { args: { gameId: number; name: string; copyCurrent: boolean }; reply: Profile };
  rename_profile: { args: { profileId: number; name: string }; reply: null };
  duplicate_profile: { args: { profileId: number }; reply: Profile };
  delete_profile: { args: { profileId: number }; reply: number };
  switch_profile: { args: { profileId: number }; reply: Outcome };
  export_profile: { args: { profileId: number; file: string }; reply: null };
  read_profile_file: { args: { gameId: number; file: string }; reply: ProfileFile };
  import_profile: { args: { gameId: number; file: string; addMissing: boolean }; reply: Profile };
  play_state: { args: { gameId: number }; reply: PlayState };
  launch: { args: { gameId: number }; reply: null };
  launch_line_to_paste: { args: { gameId: number }; reply: string | null };
  dismiss_crash: { args: { gameId: number }; reply: null };
  reset_settings: { args: { gameId: number }; reply: Library };
  restore_settings: { args: { gameId: number }; reply: Library };
  verify_files: { args: { gameId: number }; reply: null };
  files_verified: { args: { gameId: number }; reply: Library };
  find_problem_mod: { args: { gameId: number }; reply: Library };
  answer_search: { args: { gameId: number; stillHappens: boolean }; reply: Library };
  end_search: { args: { gameId: number; turnOffFound: boolean }; reply: Outcome };
  close_fix: { args: { gameId: number }; reply: Library };
  storage_summary: { args: void; reply: StorageSummary };
  clean_archives: { args: void; reply: StorageSummary };
  restore_recycled: { args: { id: number }; reply: StorageSummary };
  empty_recycle: { args: void; reply: StorageSummary };
  backups: { args: void; reply: BackupEntry[] };
  restore_backup: { args: { backupId: number }; reply: null };
  diagnostics: { args: void; reply: string };
  open_log: { args: void; reply: null };
  open_path: { args: { path: string }; reply: null };
  reveal_path: { args: { path: string }; reply: null };
  open_url: { args: { url: string }; reply: null };
  open_workshop: {
    args: { link: string | null; search: string | null; inSteam: boolean };
    reply: null;
  };
  check_update: { args: { channel: Channel }; reply: UpdateInfo | null };
  install_update: { args: void; reply: null };
}
