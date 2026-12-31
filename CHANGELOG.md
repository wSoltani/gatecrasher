# Changelog

The release workflow publishes the notes under a version's heading, and the app shows them
before it updates.

## 1.0.0-rc.4

Mac:

- Switching mods in Gatecrasher now changes the same file as the switches in the game's options window. Games you already added move over by themselves.
- Copy diagnostics copies to the clipboard.

All systems:

- Subscribed mods use the Workshop ID from their Steam folder, so Checks no longer looks for the wrong mod when a mod's own files name another ID.
- A Workshop page that fails to load no longer keeps the others from loading.
- Save logs, in Settings under Logs and support, saves the diagnostics and the log to a file you can attach to a bug report.
- Updates come from the Beta channel until 1.0.0, because the Stable channel has no release yet.

## 1.0.0-rc.3

Mac:

- The window is no longer blank on macOS versions before 13.3.
- The game name, profile name, menu labels and mod pictures show on older macOS versions.
- Gatecrasher needs macOS 12.3 or later.

## 1.0.0-rc.2

Checks has a new General fixes section:

- Reset settings moves the game's settings files into Gatecrasher's backups, and the game makes fresh ones at its next start. Your mods stay on, and you can undo the reset from Activity.
- Verify files opens Steam's file check, or XCOM 2 in GOG Galaxy. On other stores it names the launcher to verify the game in.
- Find the mod turns off half your mods at a time to track down the one causing a problem. After each launch you say whether the problem still happens. Your saves and character pool are backed up first, and Put my mods back ends the search at any time.
- When XCOM 2 crashes and the log doesn't name a mod, the crash bar offers Find the mod.

## 1.0.0-rc.1

Steam:

- The Workshop tab has a box for a Workshop link or ID. Open in Steam opens that mod's page in the Steam client, where you can subscribe to it.
- Browse the Workshop opens XCOM 2's Workshop in the Steam client. Mods you subscribe to show up when you click Rescan or switch back to Gatecrasher.
- Workshop pages open in the Steam client instead of your browser. If Steam doesn't open them, your browser does.
- In Checks, Find on Workshop opens the mod's page in Steam. Find all on Workshop no longer shows on Steam copies.

## 1.0.0-beta.9

Linux and Steam Deck (experimental, not yet tested on a real machine):

- Gatecrasher runs on Linux as an AppImage that updates itself. It manages the Windows version of XCOM 2 running through Proton in Steam, or through Heroic for Epic and GOG copies. On a Steam Deck it runs in Desktop Mode.
- Launch starts the game through Steam or Heroic with your launch options.
- For a game added before its first start, Gatecrasher switches to its real settings folder once the game makes it.

Mac (experimental, not yet tested on a real Mac):

- Gatecrasher runs on a Mac and manages Feral's Mac version of XCOM 2 and War of the Chosen from Steam. It writes the mod list to the file Feral's version reads, and starts the game.
- If Gatecrasher can't find where an edition keeps its mods, setup asks you to choose its xcomgame folder. You can change it later in Settings.
- The app isn't notarized by Apple. The first time you open it, allow it under System Settings > Privacy & Security > Open Anyway.

GOG:

- GOG copies installed with the offline installer are found too.
- The texture check runs on GOG copies. It finds nothing if their texture files match Steam's.
- The GOG launch method reads "Open XCOM 2 in GOG Galaxy", which is what it does.

Menus:

- The highlighted item in menus and dropdowns is clearly visible in both themes.

## 1.0.0-beta.8

Mods:

- Long mod names show in full in the details panel. Names written without spaces, like X2WOTCCommunityPromotionScreen, wrap where their words join.
- Mod names cut short in lists show the whole name when you point at them.
- You can write your own description for a mod with the pencil beside it. Gatecrasher keeps your text, so a mod update doesn't wipe it, and "Use the mod's description" brings the original back.

Crashes:

- The crash bar names a mod only when the crash lines point at it. It used to blame the Community Highlander for crashes it had nothing to do with.

Window:

- The drop area for zips starts below the window bar.

## 1.0.0-beta.7

Look:

- Warning and error icons are filled, and the text beside them has the normal text colour. Thin amber outlines and letters looked ragged on dark, most of all on displays scaled to 125%.
- The selected filter is filled and has no bright outline.

Epic:

- Checks no longer reports package files that older versions of the mod tools saved as files it couldn't read. They aren't cooked, so the texture check has nothing to look at in them.

## 1.0.0-beta.6

Usage data:

- Gatecrasher sends a short usage report when it starts, at most once a day: a random install ID, the app version, each game's store and edition, and a range for how many mods it has. It never sends mod names, file paths or account names.
- It's on by default, with a switch on the first setup screen and in Settings > Usage data. Turning it off sends one last report saying it was turned off, and nothing after that.
- If you already use Gatecrasher, it asks once before it sends anything.
- "See the report" in Settings > Usage data shows the report word for word.

Epic:

- Checks names the package files of a mod that it couldn't read. Such a file used to be skipped without a word, so a mod could pass the texture check with files nobody had looked at.
- When every file was read, Checks says how many.

## 1.0.0-beta.5

Workshop:

- When a mod can't be looked up, the Workshop tab says why. A mod that is too big to be offered used to show a "not responding" message with a Try again button.
- A mod that can't be looked up gets a "Look on Skymods" button. It opens the search for that mod in your browser, and the card then takes the zip you download.
- A lookup that found nothing can be dismissed.

Checks:

- "Find all on Workshop" looks up every missing required mod in one go.

Install:

- A big mod archive opens at once. The app used to unpack the whole archive before it showed what was in it.
- Installing unpacks the archive once, next to the game's mods. It used to unpack into the app's data folder first and then copy everything to the game's drive.
- The install dialog shows how much is done, and Cancel stops an install that is running. A stopped install leaves the game's mods as they were.

Epic:

- Checks finds mods that are built for the Steam version's texture files. The Epic version keeps the same textures at other places, so the game stops when such a mod loads one. "Patch it" corrects the mod from your game's own files.
- Installing a mod looks for this too and offers the patch when the install is done.
- A patched mod takes more disk space, because its patched files are no longer compressed.

## 1.0.0-beta.4

Launch:

- When you close the game's launcher without pressing Play, Launch is back within two seconds. It used to stay on "Starting" for 20.
- Launch starts nothing while the game or its launcher is already running, so the game can't be started twice.

Mods and checks:

- A mod you install shows what its Workshop page requires a few seconds later. Before, that could take a restart of Gatecrasher.
- The Workshop tab shows the picture of a mod you looked up. In beta.3 it showed the placeholder icon.

## 1.0.0-beta.3

Epic:

- Turning a mod on or off now takes effect on Epic. The game's own launcher keeps its own list of ticked mods and overwrote Gatecrasher's at every start. Gatecrasher now writes that list too, so the launcher shows and starts what Gatecrasher says.
- Launch no longer stays on "Starting" when you close the game's launcher without pressing Play.

Mods and checks:

- The Dependencies tab lists what a mod's Workshop page requires, and Checks ask for a required item that is off or not installed. Gatecrasher reads each mod's public Workshop page once, in the background.
- The Workshop tab shows the picture of a mod you looked up.

## 1.0.0-beta.2

Epic:

- The Community Highlander now works on the Epic version of War of the Chosen. Gatecrasher patches it after every install or update, from your own game files, for any Highlander release. If you installed the Highlander with beta.1, open Checks and choose Patch it.
- Finds games installed by the current Epic Games Launcher.
- Reads and writes the settings folder the Epic version uses (`Documents\My Games\XCOM2 Epic`). A game added with beta.1 is corrected on start.
- Launch options reach the game on Epic: Gatecrasher sets them in Epic's own launch options for the game.

Mods and checks:

- Checks ask for the Highlander's Alien Hunters part when the game has that DLC, and the setup installs it together with the Highlander.
- The setup offers the Community Highlander whenever it isn't installed.
- The Highlander check no longer claims the Highlander is installed when it isn't.
- The Core mods list says what each mod is for.

Window:

- The window has its own title bar with the logo and name. The sidebar no longer repeats them.
- Right click no longer shows the browser's menu. Text fields keep cut, copy and paste.
- Everything that can be clicked shows the pointer cursor, the switch slides, and focus rings are no longer cut off.

Updates:

- A beta build follows the Beta update channel by default.

## 1.0.0-beta.1

- First beta: install, check and launch mods for XCOM 2 and War of the Chosen on Steam, Epic and GOG.
