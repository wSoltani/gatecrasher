import { fileName, list, plural } from "./format";
import { isMac } from "./platform";
import type { Change, Check, ErrorReport, Finding, Fix, Mod, WorkshopProblem } from "./types";

const KNOWN_NAMES: Record<string, string> = {
  x2wotccommunityhighlander: "Community Highlander",
  x2communityhighlander: "Community Highlander",
  dlc2communityhighlander: "Highlander for Alien Hunters",
  modconfigmenu: "Mod Config Menu",
};

/** A mod's title when it is installed, else the best name known for its DLC name. */
export function nameOf(dlcName: string, mods: Mod[] = []): string {
  const lowered = dlcName.toLowerCase();
  return (
    mods.find((mod) => mod.dlcName.toLowerCase() === lowered)?.title ??
    KNOWN_NAMES[lowered] ??
    dlcName
  );
}

const titles = (finding: Finding) => finding.mods.map((mod) => mod.title);

/** One finding as a sentence for the Checks screen and the pre-launch dialog. */
export function findingText(finding: Finding): string {
  const names = titles(finding);
  const target = finding.target ? nameOf(finding.target) : "";
  const count = names.length;
  switch (finding.check) {
    case "epicPatch":
      return "The Community Highlander isn’t patched for the Epic version of the game";
    case "alienHunters":
      return `The Community Highlander needs its Alien Hunters part, which ${finding.targetInstalled ? "is off" : "isn’t installed"}`;
    case "steamTextures":
      return `${names[0]} is built for the Steam version’s texture files`;
    case "unreadPackages":
      return `Gatecrasher couldn’t read some of ${names[0]}’s package files`;
    case "highlander": {
      const who = count === 1 ? `${names[0]} needs` : `${plural(count, "mod")} need`;
      return `${who} the ${target}, which ${finding.targetInstalled ? "is off" : "isn’t installed"}`;
    }
    case "missingRequired":
      return `${names[0]} needs ${target}, which ${finding.targetInstalled ? "is off" : "isn’t installed"}`;
    case "incompatible":
      return `${list(names)} can’t run together`;
    case "wrongGame":
      return `${names[0]} is built for War of the Chosen but is on in the base game`;
    case "duplicate":
      return `${count === 2 ? "Two" : count} copies of ${finding.target}`;
    case "classClash":
      return `${list(names)} ${count === 2 ? "both" : "all"} replace ${finding.target}`;
    case "runOrderCycle":
      return `${list(names)} each ask to run after another`;
    case "missingFlag":
      return count === 1
        ? `${names[0]} lacks RequiresXPACK=true`
        : `${plural(count, "mod")} in War of the Chosen lack RequiresXPACK=true`;
  }
}

/** The short problem line under a mod's name in the list. */
export function rowProblem(finding: Finding, mod: Mod): string {
  const others = finding.mods.filter((other) => other.key !== mod.key).map((other) => other.title);
  const target = finding.target ? nameOf(finding.target) : "";
  switch (finding.check) {
    case "epicPatch":
      return "Not patched for Epic";
    case "alienHunters":
      return "Needs its Alien Hunters part";
    case "steamTextures":
      return "Built for Steam’s texture files";
    case "unreadPackages":
      return "Has package files Gatecrasher couldn’t read";
    case "highlander":
      return `Needs ${target}`;
    case "missingRequired":
      return `Needs ${target}, which ${finding.targetInstalled ? "is off" : "isn’t installed"}`;
    case "incompatible":
      return `Can’t run with ${list(others)}`;
    case "wrongGame":
      return "Built for War of the Chosen";
    case "duplicate":
      return "Installed twice";
    case "classClash":
      return `Clashes with ${list(others)}`;
    case "runOrderCycle":
      return `Run order loops with ${list(others)}`;
    case "missingFlag":
      return "Lacks RequiresXPACK=true";
  }
}

/** The extra line under a finding that needs one. */
export function findingDetail(finding: Finding, mods: Mod[]): string | null {
  switch (finding.check) {
    case "epicPatch":
      return "Without the patch the game stops while loading. Gatecrasher makes it from your game’s own files.";
    case "alienHunters":
      return "Your game has the Alien Hunters DLC. Without this part the Highlander reports errors at the main menu.";
    case "steamTextures":
      return STEAM_TEXTURES;
    case "unreadPackages": {
      const mod = mods.find((each) => each.key === finding.mods[0]?.key);
      return mod ? unreadDetail(mod) : null;
    }
    case "classClash":
      return "Only one of them can take effect. Turn one off.";
    case "runOrderCycle": {
      const rules = finding.order.map(
        ([first, second]) => `${nameOf(second, mods)} runs after ${nameOf(first, mods)}.`,
      );
      return `${rules.join(" ")} Ask the authors, or turn one of them off.`;
    }
    case "duplicate": {
      const copies = finding.mods.map((copy) => {
        const found = mods.find((mod) => mod.key === copy.key);
        return found?.version
          ? `${found.folder} (${found.version})`
          : (found?.folder ?? copy.title);
      });
      return `Copies in ${list(copies)}.`;
    }
    case "missingFlag":
      return "Without it, the game may load them in the base game too.";
    default:
      return null;
  }
}

/** What a fix did, for the toast that offers Undo. */
export function fixDone(fix: Fix, finding: Pick<Finding, "target">): string {
  switch (fix.kind) {
    case "turnOn":
      return `Turned on ${fix.title}`;
    case "turnOff":
      return `Turned off ${fix.title}`;
    case "keepCopy":
      return `Kept one copy of ${finding.target ?? "the mod"}`;
    case "addFlag":
      return `Added RequiresXPACK=true to ${plural(fix.keys.length, "mod")}`;
    case "epicPatch":
      return EPIC_PATCHED;
    case "patchTextures":
      return `Patched the textures of ${fix.title}`;
    case "installCore":
    case "find":
    case "workshop":
      return "";
  }
}

const EPIC_PATCHED = "Patched the Community Highlander for Epic";

const NAMED_FILES = 3;

/** Which of a mod's package files could not be read, and what that leaves open. */
function unreadDetail(mod: Mod): string {
  const unread = mod.unreadPackages.map(fileName);
  const count = unread.length;
  const named = unread.slice(0, NAMED_FILES);
  if (count > NAMED_FILES) named.push(`${count - NAMED_FILES} more`);
  const they = count === 1 ? "it is" : "they are";
  return `${count} of its ${mod.readPackages + count} cooked package files: ${list(named)}. Gatecrasher can’t tell whether ${they} built for the Steam version’s texture files. If ${they}, the game stops when it loads ${count === 1 ? "that file" : "one"}.`;
}

/** Why a mod built for Steam's texture files needs a patch, and what the patch does. */
export const STEAM_TEXTURES =
  "Your copy of the game keeps the same textures at other places, so the game stops when this mod loads one. Gatecrasher corrects the mod from your game’s own files. The patched files take more disk space.";

export const CHECK_TITLES: Record<Check, string> = {
  epicPatch: "Epic patch",
  highlander: "Community Highlander",
  alienHunters: "Highlander for Alien Hunters",
  steamTextures: "Steam texture files",
  unreadPackages: "Unread package files",
  missingRequired: "Missing required mod",
  incompatible: "Incompatible mods",
  wrongGame: "Wrong game",
  duplicate: "Duplicate IDs",
  classClash: "Class-override clash",
  runOrderCycle: "Run-order cycle",
  missingFlag: "RequiresXPACK missing",
};

/** What a check says when it finds nothing. */
export function checkPassed(check: Check, mods: Mod[]): string {
  if (check !== "unreadPackages") return CHECK_PASSED[check];
  const read = mods.reduce((sum, mod) => sum + (mod.enabled ? mod.readPackages : 0), 0);
  if (read === 0) return CHECK_PASSED[check];
  return read === 1
    ? "The one cooked package file of your mods was read"
    : `All ${read} cooked package files of your mods were read`;
}

const CHECK_PASSED: Record<Check, string> = {
  epicPatch: "The Community Highlander isn’t missing its Epic patch",
  highlander: "No mod is missing the Community Highlander",
  alienHunters: "The Community Highlander isn’t missing its Alien Hunters part",
  steamTextures: "No mod is built for the Steam version’s texture files",
  unreadPackages: "No mod has package files Gatecrasher couldn’t read",
  missingRequired: "Required mods are on",
  incompatible: "No incompatible mods on",
  wrongGame: "Every mod on is for this game",
  duplicate: "No duplicate mod IDs",
  classClash: "No class-override clashes",
  runOrderCycle: "Run order has no cycles",
  missingFlag: "Every WotC mod has RequiresXPACK",
};

export function fixLabel(fix: Fix, finding?: Finding): string {
  switch (fix.kind) {
    case "turnOn":
      return `Turn on ${fix.title}`;
    case "turnOff":
      return `Turn off ${fix.title}`;
    case "installCore":
      return "Install from GitHub";
    case "find":
      return `Find ${nameOf(fix.name)}`;
    case "workshop":
      return `Find ${fix.title}`;
    case "keepCopy":
      return `Keep ${fileName(fix.folder)}`;
    case "addFlag":
      return fix.keys.length === 1
        ? "Add it"
        : `Add it to all ${finding?.mods.length ?? fix.keys.length}`;
    case "epicPatch":
    case "patchTextures":
      return "Patch it";
  }
}

function countOrName(mods: string[]): string {
  return mods.length === 1 ? (mods[0] ?? "") : plural(mods.length, "mod");
}

/** A change as a past-tense result, for toasts and the Activity list. */
export function changeText(change: Change): string {
  switch (change.kind) {
    case "installed":
      return change.mods.length === 1
        ? `${change.mods[0]} installed`
        : `Installed ${plural(change.mods.length, "mod")}`;
    case "removed":
      return `Removed ${countOrName(change.mods)}`;
    case "restored":
      return `Restored ${countOrName(change.mods)}`;
    case "turnedOn":
      return `Turned on ${countOrName(change.mods)}`;
    case "turnedOff":
      return `Turned off ${countOrName(change.mods)}`;
    case "flagAdded":
      return `Added RequiresXPACK=true to ${countOrName(change.mods)}`;
    case "profileSwitched":
      return `Switched to ${change.to}`;
    case "profileDeleted":
      return `Deleted profile ${change.name}`;
    case "profileImported":
      return `Imported profile ${change.name}`;
    case "downloaded":
      return `Downloaded ${change.name}`;
    case "epicPatched":
      return EPIC_PATCHED;
    case "settingsReset":
      return "Reset the game’s settings";
    case "texturesPatched":
      return `Patched the textures of ${countOrName(change.mods)}`;
    case "duplicateResolved":
      return `Kept one copy of ${change.kept}`;
    case "configSaved":
      return `Saved ${fileName(change.file)} of ${change.title}`;
    case "configRestored":
      return `Restored ${fileName(change.file)} of ${change.title}`;
    case "backupRestored":
      return `Restored ${fileName(change.file)} from a backup`;
    case "recycleEmptied":
      return `Emptied the recycle area (${plural(change.mods, "mod")})`;
  }
}

export const WORKSHOP_PROBLEMS: Record<WorkshopProblem, string> = {
  notFound: "No Workshop item with this ID. Check the link.",
  otherGame: "This Workshop item isn’t an XCOM 2 mod. Check the link.",
  dailyLimit:
    "GGNetwork’s daily limit is reached. Try again tomorrow, or get the zip another way and drop it here.",
  needsAccount: "GGNetwork doesn’t have this mod ready. Get the zip another way and drop it here.",
  tooBig: "GGNetwork doesn’t offer this mod because it is too big.",
  refused: "GGNetwork doesn’t offer this mod.",
  adultContent: "GGNetwork doesn’t offer mods with adult content.",
  membersOnly: "GGNetwork offers this mod to its paying members only.",
  notResponding:
    "GGNetwork isn’t responding. Try again in a few minutes, or get the zip another way and drop it here.",
};

/** What happened and what to do next, for an error the core reported. */
export function errorText(report: ErrorReport): string {
  switch (report.kind) {
    case "accessDenied":
      return `Gatecrasher wasn’t allowed to change ${report.subject ?? "that file"}. Close programs using it, or check that it isn’t read-only.`;
    case "gameRunning":
      return isMac
        ? "XCOM 2 or its options window is open. Close it, then try again."
        : "XCOM 2 is running. Close the game, then try again.";
    case "archive":
      return "Gatecrasher can’t open this archive. It may be damaged or incomplete; download it again.";
    case "noMod":
      return "This archive has no XCOM 2 mod in it. Check that it holds a folder with a .XComMod file.";
    case "notAGameFolder":
      return isMac
        ? "No XCOM 2 app in this folder. Choose the game’s folder in Steam."
        : "No XCom2.exe in this folder. Choose the folder that contains Binaries.";
    case "badLink":
      return "That isn’t a Workshop link. Paste the mod’s Steam page link or its number, such as 1134256495.";
    case "network":
      return "Gatecrasher couldn’t reach the server. Check your connection and try again.";
    case "workshop":
      return WORKSHOP_PROBLEMS.notResponding;
    case "cancelled":
      return "Cancelled";
    case "notFound":
      return `${report.subject ?? "That"} was not found.`;
    case "invalid":
      return report.subject ?? report.message;
    case "epicPatchGame":
      return "Gatecrasher couldn’t read the game’s own files to make the patch. Verify the game in the Epic Games Launcher or GOG Galaxy, then try again.";
    case "epicPatchHighlander":
      return "This Community Highlander doesn’t fit Gatecrasher’s Epic patch. Install the Highlander again, or check for a Gatecrasher update.";
    case "io":
    case "internal":
      return `Something went wrong: ${report.message}`;
  }
}

export const USAGE = {
  notice:
    "Gatecrasher now sends usage data, once a day at most: a random install ID, its version, your store and game, and a range for how many mods you have. Nothing is sent until you choose.",
  summary:
    "Once a day at most, Gatecrasher sends a random install ID, its version, your store and game, and a range for how many mods you have. Never mod names, file paths or account names.",
  sent: "A random install ID, the app version, each game’s store and edition, and a range for how many mods it has",
  notSent:
    "Mod names, file paths, account names or anything you type. Your IP address isn’t stored.",
  when: "At most once a day, when Gatecrasher starts",
  turningOff: "Sends one last report saying it was turned off, and nothing after that",
};
