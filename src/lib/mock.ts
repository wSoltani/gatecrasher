/**
 * A stand-in for the Rust core, used when the page runs in a plain browser: for interface
 * work, screenshots and tests. It is loaded on demand and never inside the app itself.
 *
 * `?mock=` in the address picks a starting state: `first-run`, `empty`, `running`, `crashed`,
 * `crashed-unnamed` (a crash whose log names no mod),
 * `update`, `slow`, `old-epic`, `unpatched`, `steam` (a Steam copy with Workshop subscriptions),
 * `mac` (first run with a Mac copy whose War of the Chosen data folder wasn't found). `?theme=light` starts in the light theme.
 */
import type { Backend, Command } from "./ipc";
import type {
  Activity,
  AppEvent,
  BackupEntry,
  Change,
  Commands,
  CoreModStatus,
  ErrorReport,
  Finding,
  Game,
  GuidedFix,
  InstallStep,
  Library,
  Lookup,
  Mod,
  Needed,
  Profile,
  Recycled,
  Settings,
  Source,
  Waiting,
} from "./types";

const params = new URLSearchParams(window.location.search);
const scenario = params.get("mock") ?? "";
const NOW = Math.floor(Date.UTC(2026, 11, 9, 14, 30) / 1000);
const DAY = 86_400;

const ART = [
  ["#1e4a52", "#0e1a1d", "#3a2a12"],
  ["#3a1f1f", "#151012", "#2d3a1a"],
  ["#2a2440", "#111018", "#1a2f3a"],
  ["#2f2a1a", "#121110", "#1a2a3a"],
  ["#1a2f26", "#0f1412", "#3a1a2a"],
  ["#33261a", "#14100c", "#1a2440"],
  ["#1a2440", "#0d1018", "#2a3a1a"],
  ["#3a2a30", "#141012", "#1e3a40"],
  ["#24303a", "#0e1114", "#3a301a"],
  ["#3a1a24", "#120d10", "#1a3a33"],
  ["#283a1a", "#10140c", "#2a1a3a"],
  ["#1a3a3a", "#0c1414", "#3a241a"],
] as const;

function art(index: number): string {
  const [from, middle, to] = ART[index % ART.length] ?? ART[0];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="336" height="200"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${from}"/><stop offset=".58" stop-color="${middle}"/><stop offset="1" stop-color="${to}"/></linearGradient></defs><rect width="336" height="200" fill="url(#g)"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const MODS_DIR = "C:\\Games\\XCOM2\\XCom2-WarOfTheChosen\\XComGame\\Mods";

interface Seed {
  title: string;
  dlcName: string;
  source: Source;
  on: boolean;
  size: number;
  daysAgo: number;
  category?: string;
  description?: string;
  workshopId?: number;
  needs?: Needed[];
  requires?: string[];
  replaces?: string[];
  tags?: string[];
}

const SEEDS: Seed[] = [
  {
    title: "X2WOTCCommunityPromotionScreen",
    dlcName: "X2WOTCCommunityPromotionScreen",
    source: "workshop",
    on: true,
    size: 0.9e6,
    daysAgo: 1,
    category: "UI",
    workshopId: 1124609091,
    description:
      "Community Promotion Screen is an expanded and improved version of the New Promotion Screen.",
  },
  {
    title:
      "[WOTC] Extended Information! Tactical HUD Icons, Enemy Stats and Shot Breakdown Overhaul",
    dlcName: "WOTC_ExtendedInformationTacticalHUDOverhaul",
    source: "nexus",
    on: true,
    size: 3.2e6,
    daysAgo: 2,
    category: "UI",
  },
  {
    title: "Community Highlander",
    dlcName: "X2WOTCCommunityHighlander",
    source: "workshop",
    on: true,
    size: 4.1e6,
    daysAgo: 37,
    category: "Framework",
    workshopId: 1134256495,
    tags: ["Core", "Must have"],
    description: "A shared base that lets many War of the Chosen mods run together.",
  },
  {
    title: "Covert Infiltration",
    dlcName: "CovertInfiltration",
    source: "workshop",
    on: true,
    size: 27e6,
    daysAgo: 34,
    category: "Gameplay",
    workshopId: 2207278045,
    requires: ["X2WOTCCommunityHighlander", "ModConfigMenu"],
    description:
      "Turns missions into infiltrations: squads go out ahead of time and the clock runs while they hide.",
  },
  {
    title: "Proficiency Class Pack",
    dlcName: "ProficiencyClassPack",
    source: "nexus",
    on: false,
    size: 38e6,
    daysAgo: 42,
    category: "Classes",
    description: "Twelve new soldier classes built around a single proficiency each.",
  },
  {
    title: "Robojumper Squad Select",
    dlcName: "robojumperSquadSelect",
    source: "workshop",
    on: true,
    size: 2.4e6,
    daysAgo: 30,
    category: "UI",
    workshopId: 1122974240,
  },
  {
    title: "Let's Talk About Gear",
    dlcName: "LetsTalkAboutGear",
    source: "manual",
    on: true,
    size: 0.6e6,
    daysAgo: 12,
    category: "UI",
  },
  {
    title: "Mod Config Menu",
    dlcName: "ModConfigMenu",
    source: "gitHub",
    on: false,
    size: 0.9e6,
    daysAgo: 20,
    category: "Framework",
  },
  {
    title: "Instant Avenger Menus",
    dlcName: "InstantAvengerMenus",
    source: "nexus",
    on: true,
    size: 1.2e6,
    daysAgo: 38,
    category: "UI",
    replaces: ["UIArmory_MainMenu", "UIAvengerShortcuts"],
  },
  {
    title: "Detailed Soldier Lists",
    dlcName: "DetailedSoldierLists",
    source: "workshop",
    on: true,
    size: 1.8e6,
    daysAgo: 25,
    category: "UI",
    workshopId: 1458945379,
  },
  {
    title: "Faster Avenger",
    dlcName: "FasterAvenger",
    source: "workshop",
    on: true,
    size: 0.4e6,
    daysAgo: 22,
    category: "UI",
    workshopId: 1130817270,
    replaces: ["UIArmory_MainMenu"],
  },
  {
    title: "Long War of the Chosen Alien Pack",
    dlcName: "LWOTC_AlienPack",
    source: "workshop",
    on: true,
    size: 212e6,
    daysAgo: 60,
    category: "Aliens",
    workshopId: 2683996590,
  },
  {
    title: "Yet Another F1",
    dlcName: "YetAnotherF1",
    source: "workshop",
    on: true,
    size: 0.7e6,
    daysAgo: 3,
    category: "UI",
    workshopId: 1128263618,
  },
  {
    title: "Stop Wasting My Time",
    dlcName: "StopWastingMyTime",
    source: "workshop",
    on: false,
    size: 0.3e6,
    daysAgo: 50,
    category: "Gameplay",
    workshopId: 1123174832,
    needs: [
      { workshopId: 1134256495, title: "X2WOTCCommunityHighlander v1.32.0" },
      { workshopId: 2550561145, title: "[WOTC] Community Promotion Screen" },
    ],
  },
];

const FILLER = [
  "Additional Icons",
  "Better Second Wave",
  "Blackmarket Usage",
  "Cost Based Ability Colors",
  "Evac All",
  "Extract Corpses",
  "Free Camera Rotation",
  "Gotcha Again",
  "Grimy's Loot Mod",
  "Hack Plus",
  "Iridar's Weapon Skin Replacer",
  "Loot Mist",
  "Mission Award Variety",
  "More Photobooth Options",
  "New Target Icons",
  "Overwatch All",
  "Peek From Concealment",
  "Perfect Information",
  "Quick Soldier Info",
  "Revival Protocol Fixes",
  "Show Enemies On Mission Planning",
  "Squad Notoriety",
  "Tactical Kill Counter",
  "True Retroactive AWC",
  "Unrestricted Customization",
  "Upcoming Events Bars",
  "Use My Class",
  "Weapon Skin Replacer",
  "WOTC Simple Reward Decks",
  "Zzz Fog Of War Tweaks",
];

function seedMod(seed: Seed, index: number): Mod {
  const folder = `${MODS_DIR}\\${seed.dlcName}`;
  return {
    key: folder,
    dlcName: seed.dlcName,
    title: seed.title,
    description: seed.description ?? "",
    category: seed.category ?? null,
    tags: [],
    userTags: seed.tags ?? [],
    userDescription: null,
    folder,
    source: seed.source,
    workshopId: seed.workshopId ?? null,
    version: seed.dlcName === "X2WOTCCommunityHighlander" ? "1.30.0" : null,
    requiresXpack: true,
    image: art(index),
    size: seed.size,
    installedAt: NOW - seed.daysAgo * DAY,
    enabled: seed.on,
    broken: false,
    hasArchive: seed.source !== "manual",
    usesHighlander: (seed.requires ?? []).includes("X2WOTCCommunityHighlander"),
    configFiles:
      seed.dlcName === "CovertInfiltration"
        ? ["Config/XComGameCore.ini", "Config/XComUI.ini"]
        : ["Config/XComGame.ini"],
    declarations: seed.requires
      ? [
          {
            subject: seed.dlcName,
            displayName: null,
            required: seed.requires,
            incompatible: seed.dlcName === "CovertInfiltration" ? ["LongWarOfTheChosen"] : [],
            ignoreRequired: [],
            runBefore: [],
            runAfter: seed.requires,
            runGroup: "standard",
          },
        ]
      : [],
    needs: seed.needs ?? (seed.workshopId ? [] : null),
    misplacedTextures: 0,
    readPackages: 0,
    unreadPackages: [],
    overrides: (seed.replaces ?? []).map((baseClass) => ({
      baseClass,
      modClass: `${seed.dlcName}_${baseClass}`,
    })),
    error: null,
  };
}

function seedMods(): Mod[] {
  const filler = FILLER.map<Seed>((title, index) => ({
    title,
    dlcName: title.replace(/[^A-Za-z0-9]/g, ""),
    source: index % 5 === 0 ? "nexus" : "workshop",
    on: index !== 12,
    size: (0.2 + ((index * 7) % 23)) * 1e6,
    daysAgo: 5 + index * 3,
    category: ["UI", "Gameplay", "Cosmetic"][index % 3],
    workshopId: index % 5 === 0 ? undefined : 1_500_000_000 + index * 7919,
  }));
  const mods = [...SEEDS, ...filler].map(seedMod);
  const steam = mods.find((mod) => mod.dlcName === "LWOTC_AlienPack");
  if (steam) steam.source = "workshop";
  return mods;
}

function game(id: number, store: Game["store"], edition: Game["edition"], root: string): Game {
  const wotc = edition === "wotc";
  const gameDir = wotc ? `${root}\\XCom2-WarOfTheChosen` : root;
  const documents = `C:\\Users\\Commander\\Documents\\My Games\\${wotc ? "XCOM2 War of the Chosen" : "XCOM2"}`;
  const modRoots: Game["modRoots"] = [{ path: `${gameDir}\\XComGame\\Mods`, kind: "default" }];
  if (store === "steam")
    modRoots.push({
      path: "D:\\SteamLibrary\\steamapps\\workshop\\content\\268500",
      kind: "workshop",
    });
  return {
    id,
    store,
    edition,
    root,
    configDir: `${documents}\\XComGame\\Config`,
    modRoots,
    writeMethod: "user",
    launchMethod: "direct",
    launchOptions: { flags: ["-review", "-noRedScreens"], language: null, extra: "" },
    prefix: null,
    dataDir: null,
  };
}

interface State {
  settings: Settings;
  games: Game[];
  mods: Map<number, Mod[]>;
  profiles: Profile[];
  ignored: Set<string>;
  activity: (Activity & { restore?: () => void })[];
  waiting: Waiting[];
  recycled: (Recycled & { mod: Mod })[];
  backups: BackupEntry[];
  running: boolean;
  crashed: boolean;
  fix: GuidedFix | null;
  epicPatched: boolean;
  configs: Map<string, { text: string; original: string }>;
  nextId: number;
}

const firstRun = scenario === "first-run" || scenario === "mac";

const state: State = {
  settings: {
    theme: params.get("theme") === "light" ? "light" : "dark",
    channel: "stable",
    checkUpdatesOnStart: true,
    backupsToKeep: 20,
    setupDone: !firstRun,
    activeGame: firstRun ? null : 1,
    turnOnAfterInstall: true,
    keepArchives: true,
    sendUsageData: true,
    usageDataShown: scenario !== "usage-notice",
  },
  games: firstRun
    ? []
    : [
        game(1, "epic", "wotc", "C:\\Games\\XCOM2"),
        game(2, "epic", "base", "C:\\Games\\XCOM2"),
        game(3, "steam", "wotc", "D:\\SteamLibrary\\steamapps\\common\\XCOM 2"),
        game(4, "steam", "base", "D:\\SteamLibrary\\steamapps\\common\\XCOM 2"),
      ],
  mods: new Map(),
  profiles: [],
  ignored: new Set(),
  activity: [],
  waiting: [
    {
      workshopId: 2567230730,
      name: "[WOTC] Covert Infiltration",
      size: "34 MB",
      url: "https://ouo.io/PCNwaQ",
      addedAt: NOW - DAY,
      openedAt: NOW - DAY,
    },
    {
      workshopId: 1127539414,
      name: "Evac All - WotC",
      size: "1 MB",
      url: "https://ouo.io/example",
      addedAt: NOW - 2 * DAY,
      openedAt: null,
    },
  ],
  recycled: [],
  backups: [],
  epicPatched: scenario !== "unpatched",
  running: scenario === "running",
  crashed: scenario.startsWith("crashed"),
  fix: null,
  configs: new Map(),
  nextId: 100,
};

const emptyGames = scenario === "empty";
state.mods.set(1, emptyGames ? [] : seedMods());
state.mods.set(
  2,
  emptyGames
    ? []
    : seedMods()
        .slice(12, 21)
        .map((mod) => ({
          ...mod,
          requiresXpack: false,
          key: mod.key.replace("\\XCom2-WarOfTheChosen", ""),
          folder: mod.folder.replace("\\XCom2-WarOfTheChosen", ""),
        })),
);
state.mods.set(
  3,
  scenario === "steam"
    ? seedMods().map((mod) =>
        mod.source === "workshop" && mod.workshopId !== null
          ? {
              ...mod,
              source: "steam" as Source,
              needs:
                mod.dlcName === seedMods()[2]?.dlcName
                  ? [
                      { workshopId: 1127539414, title: "Evac All - WotC" },
                      { workshopId: 2567230730, title: "[WOTC] Covert Infiltration Extras" },
                    ]
                  : mod.needs,
            }
          : mod,
      )
    : [],
);
if (scenario === "steam") state.settings.activeGame = 3;
state.mods.set(4, []);
for (const each of state.games) {
  const enabled = (state.mods.get(each.id) ?? [])
    .filter((mod) => mod.enabled)
    .map((mod) => mod.dlcName);
  state.profiles.push({
    id: each.id,
    gameId: each.id,
    name: "Default",
    mods: enabled,
    active: true,
    createdAt: NOW - 40 * DAY,
    usedAt: NOW,
  });
}
if (!firstRun && !emptyGames) {
  state.recycled = seedMods()
    .slice(30, 33)
    .map((mod, index) => ({
      id: 70 + index,
      gameId: 1,
      dlcName: `${mod.dlcName}Old`,
      title: `${mod.title} (old copy)`,
      original: `${mod.folder}Old`,
      stored: `recycle\\${mod.dlcName}Old`,
      size: mod.size,
      removedAt: NOW - (index * 3 + 1) * DAY,
      mod: { ...mod, key: `${mod.key}Old`, dlcName: `${mod.dlcName}Old`, enabled: false },
    }));
}
if (!firstRun) {
  state.profiles.push(
    {
      id: 50,
      gameId: 1,
      name: "Covert ops run",
      mods: ["X2WOTCCommunityHighlander", "CovertInfiltration", "ModConfigMenu"],
      active: false,
      createdAt: NOW - 20 * DAY,
      usedAt: NOW - 3 * DAY,
    },
    {
      id: 51,
      gameId: 1,
      name: "Vanilla plus",
      mods: ["X2WOTCCommunityHighlander", "YetAnotherF1"],
      active: false,
      createdAt: NOW - 10 * DAY,
      usedAt: null,
    },
  );
  state.backups.push(
    {
      id: 1,
      gameId: 1,
      original: `${state.games[0]?.configDir}\\XComModOptions.ini`,
      stored: "backups\\1",
      at: NOW - 3600,
      pristine: false,
      fileName: "XComModOptions.ini",
      size: 1840,
    },
    {
      id: 2,
      gameId: 1,
      original: `${state.games[0]?.configDir}\\XComModOptions.ini`,
      stored: "backups\\2",
      at: NOW - DAY,
      pristine: false,
      fileName: "XComModOptions.ini",
      size: 1795,
    },
  );
}

const SAMPLE_CONFIG = `; Covert Infiltration settings
[CovertInfiltration.X2InfiltrationMod]
; Days a squad needs before the mission can start
DaysToInfiltrate=4
bAllowOverInfiltrate=true
SquadSize=(Min=2, Max=6)
!InfiltrationMissions=()
+InfiltrationMissions=(MissionType="Infiltrate_Supply")
+InfiltrationMissions=(MissionType="Infiltrate_Hack")
-InfiltrationMissions=(MissionType="GatherSupplies")

; legacy, kept by the author
OldTimerScale=1.0 ; unused
this line is not a setting
`.replace(/\n/g, "\r\n");

function fail(kind: ErrorReport["kind"], message: string, subject: string | null = null): never {
  throw { kind, message, subject } satisfies ErrorReport;
}

function gameOf(id: number): Game {
  return (
    state.games.find((each) => each.id === id) ?? fail("notFound", "no such game", "That game")
  );
}

function modsOf(gameId: number): Mod[] {
  return state.mods.get(gameId) ?? [];
}

function findingsOf(gameId: number): Finding[] {
  const mods = modsOf(gameId);
  const on = mods.filter((mod) => mod.enabled);
  const isOn = (dlcName: string) => on.some((mod) => mod.dlcName === dlcName);
  const ref = (mod: Mod) => ({ key: mod.key, dlcName: mod.dlcName, title: mod.title });
  const found: Finding[] = [];
  const base = { blocking: true, target: null, targetInstalled: false, order: [], ignored: false };
  const highlander = "X2WOTCCommunityHighlander";
  const alienHunters = "DLC2CommunityHighlander";
  const { store, edition } = gameOf(gameId);

  const core = on.find((mod) => mod.dlcName === highlander);
  if (core && edition === "wotc" && store === "epic" && !state.epicPatched)
    found.push({
      ...base,
      id: "EpicPatch",
      check: "epicPatch",
      mods: [ref(core)],
      fixes: [{ kind: "epicPatch" }],
    });
  if (core && scenario === "unpatched" && edition === "wotc" && !isOn(alienHunters)) {
    const copy = mods.find((mod) => mod.dlcName === alienHunters);
    found.push({
      ...base,
      id: "AlienHunters",
      check: "alienHunters",
      mods: [ref(core)],
      target: alienHunters,
      targetInstalled: Boolean(copy),
      fixes: [
        copy
          ? { kind: "turnOn", key: copy.key, title: copy.title }
          : { kind: "installCore", dlcName: alienHunters },
      ],
    });
  }

  if (store === "epic")
    for (const mod of on.filter((each) => each.misplacedTextures > 0))
      found.push({
        ...base,
        id: `SteamTextures:${mod.dlcName}`.toLowerCase(),
        check: "steamTextures",
        mods: [ref(mod)],
        fixes: [{ kind: "patchTextures", key: mod.key, title: mod.title }],
      });
  if (store === "epic")
    for (const mod of on.filter((each) => each.unreadPackages.length > 0))
      found.push({
        ...base,
        id: `UnreadPackages:${mod.dlcName}`.toLowerCase(),
        check: "unreadPackages",
        blocking: false,
        mods: [ref(mod)],
        fixes: [],
      });

  const lists = (mod: Mod, workshopId: number) =>
    (mod.needs ?? []).some((need) => need.workshopId === workshopId);
  const needing = on.filter((mod) => mod.usesHighlander || lists(mod, 1134256495));
  if (needing.length > 0 && !isOn(highlander)) {
    const copy = mods.find((mod) => mod.dlcName === highlander);
    found.push({
      ...base,
      id: "Highlander",
      check: "highlander",
      mods: needing.map(ref),
      target: highlander,
      targetInstalled: Boolean(copy),
      fixes: [
        copy
          ? { kind: "turnOn", key: copy.key, title: copy.title }
          : { kind: "installCore", dlcName: highlander },
      ],
    });
  }
  for (const mod of on) {
    for (const name of mod.declarations.flatMap((declared) => declared.required)) {
      if (name === highlander || isOn(name)) continue;
      const copy = mods.find((other) => other.dlcName === name);
      found.push({
        ...base,
        id: `MissingRequired:${mod.dlcName}:${name}`.toLowerCase(),
        check: "missingRequired",
        mods: [ref(mod)],
        target: copy?.title ?? name,
        targetInstalled: Boolean(copy),
        fixes: [
          copy ? { kind: "turnOn", key: copy.key, title: copy.title } : { kind: "find", name },
        ],
      });
    }
  }
  for (const mod of on) {
    for (const need of mod.needs ?? []) {
      if (
        need.workshopId === 1134256495 ||
        on.some((other) => other.workshopId === need.workshopId)
      )
        continue;
      const copy = mods.find((other) => other.workshopId === need.workshopId);
      found.push({
        ...base,
        id: `MissingRequired:${mod.dlcName}:${need.workshopId}`.toLowerCase(),
        check: "missingRequired",
        mods: [ref(mod)],
        target: copy?.title ?? need.title,
        targetInstalled: Boolean(copy),
        fixes: [
          copy
            ? { kind: "turnOn", key: copy.key, title: copy.title }
            : { kind: "workshop", workshopId: need.workshopId, title: need.title },
        ],
      });
    }
  }
  const replaced = new Map<string, Mod[]>();
  for (const mod of on)
    for (const { baseClass } of mod.overrides)
      replaced.set(baseClass, [...(replaced.get(baseClass) ?? []), mod]);
  for (const [baseClass, clashing] of replaced) {
    if (clashing.length < 2) continue;
    found.push({
      ...base,
      blocking: false,
      id: `ClassClash:${baseClass}`.toLowerCase(),
      check: "classClash",
      mods: clashing.map(ref),
      target: baseClass,
      fixes: clashing.map((mod) => ({ kind: "turnOff", key: mod.key, title: mod.title })),
    });
  }
  return found
    .map((finding) => ({ ...finding, ignored: state.ignored.has(finding.id) }))
    .sort((left, right) => Number(left.ignored) - Number(right.ignored));
}

function library(gameId: number): Library {
  const profile = state.profiles.find((each) => each.gameId === gameId && each.active);
  if (profile)
    profile.mods = modsOf(gameId)
      .filter((mod) => mod.enabled)
      .map((mod) => mod.dlcName);
  return {
    gameId,
    mods: structuredClone(modsOf(gameId)).sort(
      (left, right) =>
        Number(SEEDS.some((seed) => seed.dlcName === right.dlcName)) -
        Number(SEEDS.some((seed) => seed.dlcName === left.dlcName)),
    ),
    findings: findingsOf(gameId),
    profile: { id: profile?.id ?? 0, name: profile?.name ?? "Default" },
    running: state.running,
    crash: state.crashed
      ? {
          error:
            scenario === "crashed-unnamed"
              ? "World AVG_ProvingGrounds_A.TheWorld not cleaned up by garbage collection!"
              : "I/O failure operating on '..\\..\\XComGame\\CookedPCConsole\\CharTextures-a_XPACK_.tfc'",
          culprit: null,
          cause: scenario === "crashed-unnamed" ? null : "steamTextures",
          log: "C:\\Users\\Commander\\Documents\\My Games\\XCOM2 War of the Chosen\\XComGame\\Logs\\Launch.log",
        }
      : null,
    fix: structuredClone(state.fix),
  };
}

const CORE_MODS = ["X2WOTCCommunityHighlander", "DLC2CommunityHighlander"];

/** Turns on exactly the named mods, for one start of a guided fix. */
function enableOnly(gameId: number, names: string[]) {
  modsOf(gameId).forEach((mod) => (mod.enabled = names.includes(mod.dlcName)));
}

function noFixRunning() {
  if (state.fix) fail("invalid", "Another fix is still in progress. Finish or cancel it first.");
}

function nextRound(search: Extract<GuidedFix, { kind: "search" }>, gameId: number) {
  search.round += 1;
  const left = Math.ceil(Math.log2(Math.max(search.suspects.length, 1)));
  search.rounds = search.round + left - 1;
  search.testing =
    search.suspects.length === 1
      ? []
      : search.suspects.slice(0, Math.ceil(search.suspects.length / 2));
  if (search.suspects.length > 1) enableOnly(gameId, [...search.kept, ...search.testing]);
}

function startReset(gameId: number) {
  const saved = modsOf(gameId)
    .filter((mod) => mod.enabled)
    .map((mod) => mod.dlcName);
  enableOnly(gameId, []);
  state.fix = { kind: "reset", step: "noMods", saved, backup: "Config" };
  log(gameId, { kind: "settingsReset" });
}

/** Moves a reset on after the game closes, as the core does. */
function fixAfterSession(gameId: number) {
  const fix = state.fix;
  if (fix?.kind !== "reset") return;
  fix.step = ({ noMods: "options", options: "withMods", withMods: "done", done: "done" } as const)[
    fix.step
  ];
  if (fix.step === "withMods") enableOnly(gameId, fix.saved);
}

function log(gameId: number | null, change: Change, restore?: () => void): number {
  const id = state.nextId++;
  state.activity.unshift({
    id,
    gameId,
    at: Math.floor(Date.now() / 1000),
    change,
    canUndo: Boolean(restore),
    undone: false,
    backupId: null,
    restore,
  });
  return id;
}

function snapshotEnabled(gameId: number): () => void {
  const before = new Map(modsOf(gameId).map((mod) => [mod.key, mod.enabled]));
  return () => modsOf(gameId).forEach((mod) => (mod.enabled = before.get(mod.key) ?? mod.enabled));
}

function requireStopped(): void {
  if (state.running) fail("gameRunning", "XCOM 2 is running");
}

const listeners = new Set<(event: AppEvent) => void>();
const emit = (event: AppEvent) => listeners.forEach((listener) => listener(event));
const wait = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds));

const LONG_WAR = { dlcName: "LongWarOfTheChosen", title: "Long War of the Chosen" };

/** Sizes of the plans that were opened, and the ones asked to stop while installing. */
const planned = new Map<string, number>();
const stopped = new Set<string>();

async function unpack(token: string, keepArchive: boolean, check: boolean): Promise<void> {
  const total = planned.get(token) ?? 0;
  const parts = total > 1e9 ? 40 : 4;
  const steps: InstallStep[] = ["unpacking"];
  if (keepArchive) steps.push("keepingArchive");
  if (check) steps.push("checking");
  for (const step of steps) {
    for (let part = 0; part < parts; part += 1) {
      emit({ type: "install", token, step, done: (total * part) / parts, total });
      await wait(100);
      if (stopped.delete(token)) fail("cancelled", "stopped");
    }
  }
  emit({ type: "install", token, step: "finishing", done: 0, total: 0 });
}

const CORE: Omit<CoreModStatus, "installed" | "installedVersion" | "updateAvailable">[] = [
  {
    dlcName: "X2WOTCCommunityHighlander",
    name: "Community Highlander",
    summary: "The shared base most War of the Chosen mods build on",
    repo: "X2CommunityCore/X2WOTCCommunityHighlander",
    edition: "wotc",
    latest: {
      version: "1.32.0",
      publishedAt: "2026-11-07T16:56:00Z",
      assetName: "X2WOTCCommunityHighlander.zip",
      size: 13_400_000,
      url: "",
    },
    error: null,
  },
  {
    dlcName: "DLC2CommunityHighlander",
    name: "Highlander for Alien Hunters",
    summary: "For mods that change the Alien Hunters DLC",
    repo: "X2CommunityCore/X2WOTCCommunityHighlander",
    edition: "wotc",
    latest: {
      version: "1.32.0",
      publishedAt: "2026-11-07T16:56:00Z",
      assetName: "DLC2CommunityHighlander.zip",
      size: 638_000,
      url: "",
    },
    error: null,
  },
  {
    dlcName: "X2CommunityHighlander",
    name: "Community Highlander",
    summary: "The shared base many base game mods build on",
    repo: "X2CommunityCore/X2CommunityHighlander",
    edition: "base",
    latest: {
      version: "1.5p1",
      publishedAt: "2017-08-31T10:57:36Z",
      assetName: "X2CommunityHighlander1.5p1.zip",
      size: 12_100_000,
      url: "",
    },
    error: null,
  },
];

type Handlers = {
  [C in Command]: (
    args: Commands[C]["args"],
  ) => Commands[C]["reply"] | Promise<Commands[C]["reply"]>;
};

const handlers: Handlers = {
  boot: () => ({
    games: structuredClone(state.games),
    settings: { ...state.settings },
    version: __APP_VERSION__,
    logFile:
      "C:\\Users\\Commander\\AppData\\Local\\io.github.wsoltani.gatecrasher\\logs\\Gatecrasher.log",
  }),
  save_settings: ({ settings }) => {
    state.settings = { ...settings };
    return null;
  },
  usage_report: () => ({
    installId: "5d0c4f1e9a3b47c2b86e0f7a2d914c63",
    appVersion: __APP_VERSION__,
    games: state.games.map((each) => ({
      store: each.store,
      edition: each.edition,
      mods: (state.mods.get(each.id)?.length ?? 0) < 50 ? "20-49" : "50-99",
    })),
  }),
  report_usage: () => null,
  detect_installs: async () => {
    await wait(900);
    if (scenario === "mac") {
      const root = "/Users/me/Library/Application Support/Steam/steamapps/common/XCOM 2";
      return [
        {
          store: "steam",
          root,
          editions: ["base", "wotc"],
          workshopDir: null,
          prefix: null,
          dataDirs: { base: `${root}/XCOM2Data` },
          missingData: ["wotc"],
        },
      ];
    }
    return [
      {
        store: "epic",
        root: "C:\\Games\\XCOM2",
        editions: ["base", "wotc"],
        workshopDir: null,
        prefix: null,
        dataDirs: {},
        missingData: [],
      },
      {
        store: "steam",
        root: "D:\\SteamLibrary\\steamapps\\common\\XCOM 2",
        editions: ["base", "wotc"],
        workshopDir: "D:\\SteamLibrary\\steamapps\\workshop\\content\\268500",
        prefix: null,
        dataDirs: {},
        missingData: [],
      },
    ];
  },
  inspect_game_folder: ({ folder }) =>
    folder.toLowerCase().includes("xcom")
      ? {
          store: "other",
          root: folder,
          editions: ["wotc"],
          workshopDir: null,
          prefix: null,
          dataDirs: {},
          missingData: [],
        }
      : fail("notAGameFolder", "no exe", folder),
  add_install: ({ install }) => {
    for (const edition of install.editions) {
      if (state.games.some((each) => each.root === install.root && each.edition === edition))
        continue;
      const added = {
        ...game(state.nextId++, install.store, edition, install.root),
        dataDir: install.dataDirs[edition] ?? null,
      };
      state.games.push(added);
      const mods =
        state.games.length <= 2 && edition === "wotc"
          ? seedMods().filter((mod) => mod.dlcName !== "X2WOTCCommunityHighlander")
          : [];
      state.mods.set(added.id, mods);
    }
    return structuredClone(state.games);
  },
  remove_game: ({ gameId }) => {
    state.games = state.games.filter((each) => each.id !== gameId);
    return structuredClone(state.games);
  },
  mod_counts: () =>
    Object.fromEntries(
      state.games.map((each) => [
        each.id,
        { 1: 42, 2: 9, 3: 61, 4: 3 }[each.id] ?? modsOf(each.id).length,
      ]),
    ),
  game_folders: ({ gameId }) => {
    const found = gameOf(gameId);
    return {
      gameDir: found.edition === "wotc" ? `${found.root}\\XCom2-WarOfTheChosen` : found.root,
      exeFound: true,
      dataDir: found.dataDir,
      dataDirFound: found.dataDir !== null,
      configDir: found.configDir,
      configDirExists: true,
      modRoots: found.modRoots.map((root) => ({
        ...root,
        exists: found.id !== 2 || root.kind !== "default",
      })),
    };
  },
  inspect_data_folder: ({ folder }) =>
    /xcomgame$/i.test(folder)
      ? folder.replace(/[\\/]xcomgame$/i, "")
      : fail("invalid", `${folder} isn't a game data folder`),
  set_data_dir: ({ gameId, folder }) => Object.assign(gameOf(gameId), { dataDir: folder }),
  set_config_dir: ({ gameId, folder }) => Object.assign(gameOf(gameId), { configDir: folder }),
  add_mod_root: ({ gameId, folder }) => {
    const found = gameOf(gameId);
    found.modRoots.push({ path: folder, kind: "custom" });
    return found;
  },
  remove_mod_root: ({ gameId, folder }) => {
    const found = gameOf(gameId);
    found.modRoots = found.modRoots.filter((root) => root.path !== folder);
    return found;
  },
  create_mod_root: () => null,
  set_write_method: ({ gameId, method }) => Object.assign(gameOf(gameId), { writeMethod: method }),
  set_launch: ({ gameId, method, options }) =>
    Object.assign(gameOf(gameId), { launchMethod: method, launchOptions: options }),
  test_writing: async ({ gameId }) => {
    await wait(500);
    const found = gameOf(gameId);
    return {
      user: { file: `${found.configDir}\\XComModOptions.ini`, error: null },
      default: {
        file: `${found.root}\\XComGame\\Config\\DefaultModOptions.ini`,
        error:
          found.store === "steam"
            ? null
            : { kind: "accessDenied", message: "denied", subject: "DefaultModOptions.ini" },
      },
    };
  },
  finish_setup: () => {
    for (const each of state.games) {
      if (!state.profiles.some((profile) => profile.gameId === each.id)) {
        state.profiles.push({
          id: state.nextId++,
          gameId: each.id,
          name: "Default",
          mods: [],
          active: true,
          createdAt: NOW,
          usedAt: NOW,
        });
      }
    }
    state.settings.setupDone = true;
    state.settings.usageDataShown = true;
    state.settings.activeGame ??=
      state.games.find((each) => each.edition === "wotc")?.id ?? state.games[0]?.id ?? null;
    return { ...state.settings };
  },
  library: async ({ gameId }) => {
    if (scenario === "slow") await wait(60_000);
    return library(gameId);
  },
  set_enabled: ({ gameId, keys, enabled }) => {
    requireStopped();
    const restore = snapshotEnabled(gameId);
    const changed = modsOf(gameId).filter((mod) => keys.includes(mod.key));
    changed.forEach((mod) => (mod.enabled = enabled));
    const mods = changed.map((mod) => mod.title);
    const activityId = log(gameId, { kind: enabled ? "turnedOn" : "turnedOff", mods }, restore);
    return { library: library(gameId), activityId };
  },
  remove_mods: ({ gameId, keys }) => {
    requireStopped();
    const all = modsOf(gameId);
    const removed = all.filter((mod) => keys.includes(mod.key));
    state.mods.set(
      gameId,
      all.filter((mod) => !keys.includes(mod.key)),
    );
    const entries = removed.map<State["recycled"][number]>((mod) => ({
      id: state.nextId++,
      gameId,
      dlcName: mod.dlcName,
      title: mod.title,
      original: mod.folder,
      stored: `recycle\\${mod.dlcName}`,
      size: mod.size,
      removedAt: Math.floor(Date.now() / 1000),
      mod,
    }));
    state.recycled.unshift(...entries);
    const activityId = log(
      gameId,
      { kind: "removed", mods: removed.map((mod) => mod.title) },
      () => {
        state.mods.set(gameId, [...modsOf(gameId), ...removed]);
        state.recycled = state.recycled.filter((item) => !entries.includes(item));
      },
    );
    return { library: library(gameId), activityId };
  },
  apply_fix: async ({ gameId, fix }) => {
    if (fix.kind === "turnOn" || fix.kind === "turnOff")
      return handlers.set_enabled({ gameId, keys: [fix.key], enabled: fix.kind === "turnOn" });
    if (fix.kind === "epicPatch") {
      await wait(1500);
      state.epicPatched = true;
      log(gameId, { kind: "epicPatched" });
    }
    if (fix.kind === "patchTextures") {
      const total = 2_400_000_000;
      for (let part = 0; part <= 30; part += 1) {
        emit({ type: "patch", key: fix.key, done: (total * part) / 30, total });
        await wait(100);
      }
      modsOf(gameId)
        .filter((mod) => mod.key === fix.key)
        .forEach((mod) => (mod.misplacedTextures = 0));
      log(gameId, { kind: "texturesPatched", mods: [fix.title] });
    }
    return { library: library(gameId), activityId: null };
  },
  ignore_finding: ({ gameId, finding, ignored }) => {
    if (ignored) state.ignored.add(finding);
    else state.ignored.delete(finding);
    return library(gameId);
  },
  set_mod_tags: ({ gameId, dlcName, tags }) => {
    modsOf(gameId)
      .filter((mod) => mod.dlcName === dlcName)
      .forEach((mod) => (mod.userTags = tags));
    return null;
  },
  set_mod_description: ({ gameId, dlcName, description }) => {
    modsOf(gameId)
      .filter((mod) => mod.dlcName === dlcName)
      .forEach((mod) => (mod.userDescription = description?.trim() || null));
    return null;
  },
  set_mod_broken: ({ gameId, dlcName, broken }) => {
    modsOf(gameId)
      .filter((mod) => mod.dlcName === dlcName)
      .forEach((mod) => (mod.broken = broken));
    return null;
  },
  undo: ({ activityId }) => {
    const entry = state.activity.find((each) => each.id === activityId);
    if (!entry?.restore || entry.undone)
      fail("invalid", "gone", "This change can’t be undone any more");
    entry.restore();
    entry.undone = true;
    entry.canUndo = false;
    return entry.gameId === null ? null : library(entry.gameId);
  },
  activity: ({ before, limit }) =>
    state.activity
      .filter((entry) => before === null || entry.id < before)
      .slice(0, limit)
      .map(({ restore, ...entry }) => entry),
  read_config: ({ key, file }) => {
    const id = `${key}/${file}`;
    const stored = state.configs.get(id) ?? { text: SAMPLE_CONFIG, original: SAMPLE_CONFIG };
    state.configs.set(id, stored);
    return { text: stored.text, canRestore: stored.text !== stored.original };
  },
  write_config: ({ gameId, key, file, text }) => {
    requireStopped();
    const id = `${key}/${file}`;
    const stored = state.configs.get(id) ?? { text: SAMPLE_CONFIG, original: SAMPLE_CONFIG };
    state.configs.set(id, { ...stored, text });
    log(gameId, {
      kind: "configSaved",
      file,
      title: modsOf(gameId).find((mod) => mod.key === key)?.title ?? "",
    });
    return { text, canRestore: true };
  },
  restore_config: ({ key, file }) => {
    const id = `${key}/${file}`;
    const stored = state.configs.get(id) ?? { text: SAMPLE_CONFIG, original: SAMPLE_CONFIG };
    state.configs.set(id, { ...stored, text: stored.original });
    return { text: stored.original, canRestore: false };
  },
  inspect_install: async ({ gameId, source }) => {
    await wait(400);
    const name = source.split(/[\\/]/).pop() ?? source;
    if (name.includes("empty")) fail("noMod", "no mod");
    if (name.includes("broken")) fail("archive", "bad archive");
    const second = name.includes("pack");
    const longWar = name.includes("long");
    const size = longWar ? 3_350_000_000 : 13_400_000;
    const token = `plan-${state.nextId++}`;
    planned.set(token, size + (second ? 1_200_000 : 0));
    if (longWar)
      return {
        token,
        sourceName: name,
        mods: [
          {
            dlcName: LONG_WAR.dlcName,
            title: LONG_WAR.title,
            size,
            requiresXpack: true,
            workshopId: 2683996590,
            archiveFolder: null,
            installed: modsOf(gameId).some((mod) => mod.dlcName === LONG_WAR.dlcName)
              ? LONG_WAR.title
              : null,
            otherGame: null,
            needs: [],
          },
        ],
      };
    return {
      token,
      sourceName: name,
      mods: [
        {
          dlcName: "X2WOTCCommunityHighlander",
          title: "X2 WOTC Community Highlander",
          size,
          requiresXpack: true,
          workshopId: 1134256495,
          archiveFolder: "1134256495_x2wotccommunityhighlander",
          installed: modsOf(gameId).some((mod) => mod.dlcName === "X2WOTCCommunityHighlander")
            ? "Community Highlander"
            : null,
          otherGame: null,
          needs: [],
        },
        ...(second
          ? [
              {
                dlcName: "EvacAllWotC",
                title: "Evac All",
                size: 1_200_000,
                requiresXpack: true,
                workshopId: 1127539414,
                archiveFolder: null,
                installed: null,
                otherGame: null,
                needs: ["ModConfigMenuX"],
              },
            ]
          : []),
      ],
    };
  },
  cancel_install: ({ token }) => {
    if (planned.has(token)) stopped.add(token);
    return null;
  },
  install: async ({ gameId, request }) => {
    requireStopped();
    stopped.delete(request.token);
    const epic = gameOf(gameId).store === "epic";
    await unpack(request.token, request.keepArchive, epic);
    await wait(200);
    planned.delete(request.token);
    const titleOf = (dlcName: string) =>
      dlcName === LONG_WAR.dlcName
        ? LONG_WAR.title
        : dlcName === "EvacAllWotC"
          ? "Evac All"
          : "Community Highlander";
    const titles = request.mods.map((choice) => titleOf(choice.dlcName));
    for (const choice of request.mods) {
      if (modsOf(gameId).some((mod) => mod.dlcName === choice.dlcName)) continue;
      const longWar = choice.dlcName === LONG_WAR.dlcName;
      const added = seedMod(
        {
          title: longWar ? LONG_WAR.title : "Evac All",
          dlcName: choice.dlcName,
          source: "workshop",
          on: request.turnOn,
          size: longWar ? 3.35e9 : 1.2e6,
          daysAgo: 0,
          category: "Gameplay",
        },
        3,
      );
      // Long War ships packages cooked against the Steam version's texture files.
      if (longWar && epic) Object.assign(added, { misplacedTextures: 1091, readPackages: 133 });
      state.mods.set(gameId, [...modsOf(gameId), added]);
    }
    state.waiting = state.waiting.filter((item) => item.workshopId !== 1127539414);
    return {
      library: library(gameId),
      activityId: log(gameId, { kind: "installed", mods: titles }),
    };
  },
  kept_archive: ({ dlcName }) =>
    `C:\\Users\\Commander\\AppData\\Roaming\\Gatecrasher\\archives\\${dlcName}.zip`,
  workshop_lookup: async ({ input }) => {
    const entries = input
      .split("\n")
      .map((entry) => entry.trim())
      .filter(Boolean);
    const bad = entries.find(
      (entry) => !/^\d+$/.test(entry) && !/steamcommunity\.com\/.*filedetails.*id=\d+/.test(entry),
    );
    if (bad !== undefined || entries.length === 0) fail("badLink", "bad link", bad ?? "");
    await wait(700);
    return entries.map(
      (entry) =>
        handlers.workshop_item({ workshopId: Number(/(\d+)\D*$/.exec(entry)?.[1]) }) as Lookup,
    );
  },
  workshop_item: ({ workshopId }) => {
    if (workshopId === 404) return { workshopId, item: null, problem: "notFound" };
    if (workshopId === 500) return { workshopId, item: null, problem: "notResponding" };
    if (workshopId === 429) return { workshopId, item: null, problem: "dailyLimit" };
    if (workshopId === 413) return { workshopId, item: null, problem: "tooBig" };
    const preparing = workshopId === 202;
    return {
      workshopId,
      problem: null,
      item: {
        workshopId,
        name:
          workshopId === 1134256495
            ? "X2WOTCCommunityHighlander v1.32.0"
            : `Workshop mod ${workshopId}`,
        size: "22 MB",
        image: null,
        url: preparing ? null : "https://ouo.io/m0rGdMu",
        queuePosition: preparing ? 3 : null,
      },
    };
  },
  waiting_list: () => [...state.waiting],
  add_waiting: ({ item, opened }) => {
    const now = Math.floor(Date.now() / 1000);
    const known = state.waiting.find((each) => each.workshopId === item.workshopId);
    if (known) known.openedAt = opened ? now : known.openedAt;
    else
      state.waiting.unshift({
        workshopId: item.workshopId,
        name: item.name,
        size: item.size,
        url: item.url,
        addedAt: now,
        openedAt: opened ? now : null,
      });
    return [...state.waiting];
  },
  forget_waiting: ({ workshopId }) =>
    (state.waiting = state.waiting.filter((item) => item.workshopId !== workshopId)),
  core_mods: async ({ gameId }) => {
    await wait(600);
    const found = gameOf(gameId);
    return CORE.filter((core) => core.edition === found.edition).map((core) => {
      const copy = modsOf(gameId).find((mod) => mod.dlcName === core.dlcName);
      return {
        ...core,
        installed: Boolean(copy),
        installedVersion: copy?.version ?? null,
        updateAvailable: Boolean(copy?.version),
      };
    });
  },
  download_core_mod: ({ dlcName }) => {
    const id = state.nextId++;
    const core = CORE.find((each) => each.dlcName === dlcName);
    const total = core?.latest?.size ?? 1;
    void (async () => {
      for (let step = 0; step <= 10; step++) {
        emit({
          type: "download",
          id,
          name: core?.name ?? dlcName,
          received: (total * step) / 10,
          total,
          state: { status: "running" },
        });
        await wait(250);
      }
      emit({
        type: "download",
        id,
        name: core?.name ?? dlcName,
        received: total,
        total,
        state: {
          status: "done",
          path: `C:\\downloads\\${core?.latest?.assetName}`,
          version: core?.latest?.version ?? "",
        },
      });
    })();
    return id;
  },
  cancel_download: () => null,
  profiles: ({ gameId }) => {
    library(gameId);
    return structuredClone(state.profiles.filter((profile) => profile.gameId === gameId));
  },
  create_profile: ({ gameId, name, copyCurrent }) => {
    if (
      state.profiles.some(
        (profile) =>
          profile.gameId === gameId && profile.name.toLowerCase() === name.trim().toLowerCase(),
      )
    ) {
      fail("invalid", "taken", `A profile named ${name.trim()} already exists`);
    }
    const created: Profile = {
      id: state.nextId++,
      gameId,
      name: name.trim(),
      mods: copyCurrent
        ? modsOf(gameId)
            .filter((mod) => mod.enabled)
            .map((mod) => mod.dlcName)
        : [],
      active: false,
      createdAt: Math.floor(Date.now() / 1000),
      usedAt: null,
    };
    state.profiles.push(created);
    return created;
  },
  rename_profile: ({ profileId, name }) => {
    const profile = state.profiles.find((each) => each.id === profileId);
    if (profile) profile.name = name.trim();
    return null;
  },
  duplicate_profile: ({ profileId }) => {
    const profile =
      state.profiles.find((each) => each.id === profileId) ??
      fail("notFound", "gone", "That profile");
    const copy = {
      ...profile,
      id: state.nextId++,
      name: `${profile.name} copy`,
      active: false,
      usedAt: null,
    };
    state.profiles.push(copy);
    return copy;
  },
  delete_profile: ({ profileId }) => {
    const profile =
      state.profiles.find((each) => each.id === profileId) ??
      fail("notFound", "gone", "That profile");
    state.profiles = state.profiles.filter((each) => each.id !== profileId);
    return log(profile.gameId, { kind: "profileDeleted", name: profile.name }, () =>
      state.profiles.push(profile),
    );
  },
  switch_profile: ({ profileId }) => {
    requireStopped();
    const target =
      state.profiles.find((each) => each.id === profileId) ??
      fail("notFound", "gone", "That profile");
    const previous = state.profiles.find((each) => each.gameId === target.gameId && each.active);
    const restoreEnabled = snapshotEnabled(target.gameId);
    library(target.gameId);
    modsOf(target.gameId).forEach((mod) => (mod.enabled = target.mods.includes(mod.dlcName)));
    state.profiles.forEach(
      (each) => each.gameId === target.gameId && (each.active = each.id === target.id),
    );
    target.usedAt = Math.floor(Date.now() / 1000);
    const activityId = log(
      target.gameId,
      { kind: "profileSwitched", from: previous?.name ?? "", to: target.name },
      () => {
        restoreEnabled();
        state.profiles.forEach(
          (each) => each.gameId === target.gameId && (each.active = each.id === previous?.id),
        );
      },
    );
    return { library: library(target.gameId), activityId };
  },
  export_profile: () => null,
  read_profile_file: ({ file }) =>
    file.includes("broken")
      ? fail("invalid", "bad file", "This isn’t a Gatecrasher profile file")
      : {
          gatecrasher: 1,
          name: "Squad Alpha",
          edition: "wotc",
          mods: [
            {
              dlcName: "X2WOTCCommunityHighlander",
              title: "Community Highlander",
              workshopId: 1134256495,
              installed: true,
            },
            {
              dlcName: "CovertInfiltration",
              title: "Covert Infiltration",
              workshopId: 2207278045,
              installed: true,
            },
            {
              dlcName: "WOTCIridarWeaponSkins",
              title: "Iridar's Weapon Skins",
              workshopId: 2363075446,
              installed: false,
            },
            {
              dlcName: "PrivateBuild",
              title: "A friend's private build",
              workshopId: null,
              installed: false,
            },
          ],
        },
  import_profile: ({ gameId }) => {
    const created: Profile = {
      id: state.nextId++,
      gameId,
      name: "Squad Alpha",
      mods: ["X2WOTCCommunityHighlander", "CovertInfiltration"],
      active: false,
      createdAt: Math.floor(Date.now() / 1000),
      usedAt: null,
    };
    state.profiles.push(created);
    return created;
  },
  play_state: () => ({ running: state.running, crash: library(1).crash }),
  launch_line_to_paste: ({ gameId }) => {
    const { store, launchOptions: options } = gameOf(gameId);
    if (store !== "epic" || scenario !== "old-epic") return null;
    const language = options.language ? [`-language=${options.language}`] : [];
    return [...options.flags, ...language, options.extra]
      .filter((argument) => argument && !/^-(review|noRedScreens)$/i.test(argument))
      .join(" ");
  },
  launch: ({ gameId }) => {
    emit({ type: "game", gameId, state: "starting" });
    void (async () => {
      await wait(2500);
      state.running = true;
      emit({ type: "game", gameId, state: "running" });
      await wait(8000);
      state.running = false;
      fixAfterSession(gameId);
      emit({ type: "game", gameId, state: "stopped" });
    })();
    return null;
  },
  reset_settings: ({ gameId }) => {
    requireStopped();
    noFixRunning();
    startReset(gameId);
    return library(gameId);
  },
  restore_settings: ({ gameId }) => {
    requireStopped();
    if (state.fix?.kind === "reset") enableOnly(gameId, state.fix.saved);
    state.fix = null;
    log(gameId, { kind: "settingsRestored" });
    return library(gameId);
  },
  verify_files: ({ gameId }) => {
    noFixRunning();
    state.fix = { kind: "verify", store: gameOf(gameId).store };
    return null;
  },
  files_verified: ({ gameId }) => {
    requireStopped();
    state.fix = null;
    startReset(gameId);
    return library(gameId);
  },
  find_problem_mod: ({ gameId }) => {
    requireStopped();
    noFixRunning();
    const saved = modsOf(gameId)
      .filter((mod) => mod.enabled)
      .map((mod) => mod.dlcName);
    const kept = saved.filter((name) => CORE_MODS.includes(name));
    const suspects = saved.filter((name) => !CORE_MODS.includes(name));
    if (suspects.length < 2)
      fail("invalid", "Turn on at least two mods besides the Highlander, then search again.");
    const search: GuidedFix = {
      kind: "search",
      saved,
      kept,
      suspects,
      testing: [],
      round: 0,
      rounds: 0,
      backup: "Saves",
    };
    nextRound(search, gameId);
    state.fix = search;
    return library(gameId);
  },
  answer_search: ({ gameId, stillHappens }) => {
    requireStopped();
    const search = state.fix;
    if (search?.kind !== "search") fail("invalid", "No search for a problem mod is in progress.");
    search.suspects = search.suspects.filter(
      (name) => search.testing.includes(name) === stillHappens,
    );
    nextRound(search, gameId);
    state.crashed = false;
    return library(gameId);
  },
  end_search: ({ gameId, turnOffFound }) => {
    requireStopped();
    const search = state.fix;
    if (search?.kind !== "search") fail("invalid", "No search for a problem mod is in progress.");
    const found = turnOffFound && search.suspects.length === 1 ? search.suspects[0] : undefined;
    enableOnly(
      gameId,
      search.saved.filter((name) => name !== found),
    );
    state.fix = null;
    const title = modsOf(gameId).find((mod) => mod.dlcName === found)?.title;
    const activityId = title ? log(gameId, { kind: "turnedOff", mods: [title] }) : null;
    return { library: library(gameId), activityId };
  },
  close_fix: ({ gameId }) => {
    state.fix = null;
    return library(gameId);
  },
  dismiss_crash: () => {
    state.crashed = false;
    return null;
  },
  storage_summary: () => ({
    archives: 31,
    archiveBytes: 1.4e9,
    recycled: state.recycled.map(({ mod, ...item }) => item),
    recycledBytes: state.recycled.reduce((sum, item) => sum + item.size, 0),
  }),
  clean_archives: () => ({
    ...(handlers.storage_summary() as Commands["storage_summary"]["reply"]),
    archives: 0,
    archiveBytes: 0,
  }),
  restore_recycled: ({ id }) => {
    const item = state.recycled.find((each) => each.id === id);
    if (item) {
      state.recycled = state.recycled.filter((each) => each !== item);
      if (item.gameId !== null) state.mods.set(item.gameId, [...modsOf(item.gameId), item.mod]);
    }
    return handlers.storage_summary();
  },
  empty_recycle: () => {
    state.recycled = [];
    return handlers.storage_summary();
  },
  backups: () => [...state.backups],
  restore_backup: () => null,
  diagnostics: () =>
    `Gatecrasher ${__APP_VERSION__}\nSystem: windows x86_64\n\nEpic Wotc\n  Game folder: C:\\Games\\XCOM2\\XCom2-WarOfTheChosen\n  Mods: 42 installed, 38 on`,
  open_log: () => null,
  open_path: () => null,
  reveal_path: () => null,
  open_url: ({ url }) => {
    console.info("open in browser:", url);
    return null;
  },
  open_workshop: ({ link, search, inSteam }) => {
    if (
      link !== null &&
      !/^\d+$/.test(link) &&
      !/steamcommunity\.com\/.*filedetails.*id=\d+/.test(link)
    )
      fail("badLink", "bad link", link);
    console.info(inSteam ? "open in Steam:" : "open in browser:", link ?? search ?? "Workshop");
    return null;
  },
  check_update: async () => {
    await wait(300);
    return scenario === "update"
      ? {
          version: "1.0.3",
          notes:
            "- Faster first scan of large mod folders\n- The Install dialog now shows the folder a mod will use\n- Fixed a crash when a .XComMod file had no title",
        }
      : null;
  },
  install_update: () => null,
};

if (state.activity.length === 0 && !firstRun && !emptyGames) {
  log(1, { kind: "profileSwitched", from: "Covert ops run", to: "Default" });
  log(
    1,
    { kind: "turnedOff", mods: Array.from({ length: 12 }, (_, index) => `Mod ${index}`) },
    () => undefined,
  );
  log(1, { kind: "installed", mods: ["Yet Another F1"] });
}

export const mockBackend: Backend = {
  call: async (command, args) => {
    await wait(30);
    return (handlers[command] as (args: unknown) => never)(args);
  },
  listen: async (handler) => {
    listeners.add(handler);
    return () => listeners.delete(handler);
  },
  onFileDrop: async (handler) => {
    const over = (event: DragEvent) => {
      event.preventDefault();
      handler({ phase: "over", paths: [] });
    };
    const leave = (event: DragEvent) =>
      event.relatedTarget === null && handler({ phase: "leave", paths: [] });
    const drop = (event: DragEvent) => {
      event.preventDefault();
      handler({
        phase: "drop",
        paths: Array.from(event.dataTransfer?.files ?? []).map((file) => file.name),
      });
    };
    window.addEventListener("dragover", over);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", over);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    };
  },
  pickFile: async ({ extensions }) =>
    extensions?.includes("gcprofile")
      ? "C:\\Users\\Commander\\Desktop\\Squad Alpha.gcprofile"
      : "C:\\Users\\Commander\\Desktop\\1134256495_highlander.zip",
  pickFolder: async () => "D:\\Games\\XCOM2",
  pickSaveFile: async ({ name }) => `C:\\Users\\Commander\\Desktop\\${name}`,
  imageUrl: (path) => path,
};
