<img src="docs/gatecrasher-banner.jpg" alt="Gatecrasher, mod manager for XCOM 2" width="100%" />

[Gatecrasher](https://gatecrasher.wsoltani.com) is a mod manager for XCOM 2 and War of the
Chosen. Unlike the Alternative Mod Launcher (AML), it doesn't need Steam, so it also works with the
Epic and GOG versions.

[Download the latest release](https://github.com/wSoltani/gatecrasher/releases) (beta, for Windows, Linux and Mac)

<img src="docs/screenshot.png" alt="Gatecrasher's mod list, with on/off switches, two flagged problems and the selected mod's details on the right" width="100%" />

## Features

- Enable, disable and remove mods
- Install a mod by dragging its folder or its zip, 7z or rar file onto the window
- Paste a Steam Workshop link to open a download page in your browser, or the mod's page in the
  Steam client if you play on Steam
- Manage the mods you subscribe to on the Workshop (Steam)
- Open Nexus Mods in your browser, then drop in the file you downloaded
- Install the Community Highlander straight from its GitHub releases
- Use the Highlander on Epic. The official release doesn't load there
  ([X2WOTCCommunityHighlander#1142](https://github.com/X2CommunityCore/X2WOTCCommunityHighlander/issues/1142)),
  so Gatecrasher patches it from your own game files after each install or update
- Run mods made for the Steam version on Epic, like Long War of the Chosen. Gatecrasher patches
  them from your own game files
- Catch missing dependencies, including the required items on a mod's Workshop page, incompatible
  mods, mods for the wrong game, duplicates, class override conflicts and run order loops, with a
  fix offered where there is one
- Reset the game's settings, check its files through Steam or GOG Galaxy, or find the mod that's
  causing a problem
- Save profiles and share them as files
- Edit mod config files as a form or as text, with a backup taken before every change
- Keep separate mod lists for XCOM 2 and War of the Chosen
- Launch the game with your own launch options
- Updates itself

## Installing

Grab `Gatecrasher_<version>_x64-setup.exe` from
[Releases](https://github.com/wSoltani/gatecrasher/releases) and run it. The installer isn't
code-signed, so SmartScreen may block it. Click "More info", then "Run anyway".

On Linux and the Steam Deck (in Desktop Mode), grab `Gatecrasher_<version>_amd64.AppImage`,
allow it to run as a program (right-click > Properties > Permissions, or `chmod +x`) and open
it. It works with the Windows version of the game: Steam copies that run through Proton, and Epic
or GOG copies installed with [Heroic](https://heroicgameslauncher.com). It starts the game
through Steam or Heroic. Feral's native Linux version isn't supported. If the window stays blank,
start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

On a Mac, grab `Gatecrasher_<version>_universal.dmg` and drag Gatecrasher to Applications. It
isn't notarized by Apple, so the first time you open it, macOS blocks it: open System Settings >
Privacy & Security (System Preferences > Security & Privacy on macOS 12) and click "Open Anyway".
It needs macOS 12.3 or later, and works with Feral's Mac version of the game from Steam.

On first launch it looks for the game in Steam, Epic and GOG. If it doesn't find yours, point it
at the game folder.

It checks for updates when it starts. You can turn that off in Settings > Updates.

It also sends a short usage report when it starts, at most once a day: a random install ID, the
app version, your store and game, and a range for how many mods you have. It doesn't include mod
names, file paths or account names. Settings > Usage data turns it off and shows the report word
for word.

## Status

Gatecrasher is in beta. I play on Epic with War of the Chosen and test every build there. Steam,
GOG, Linux and Mac are supported but untested, so if you play on one of them and something
is broken, please open an issue.

## Bug reports

[Open an issue](https://github.com/wSoltani/gatecrasher/issues/new) with your store and what
happened. In Gatecrasher, Settings > Logs and support > Copy diagnostics copies your versions,
folders and recent errors so you can paste them in, and Save logs puts them in a file with the
whole log.

## Building

You'll need [Node.js](https://nodejs.org), [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and
the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri build
```

The installer ends up in `target/release/bundle/nsis`. On Linux, `pnpm tauri build --bundles
appimage` puts the AppImage in `target/release/bundle/appimage`. On a Mac, `pnpm tauri build
--bundles app,dmg` puts the app in `target/release/bundle/macos` and the disk image in
`target/release/bundle/dmg`. Dev setup, checks and the release process
are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

Built on the work of the [Alternative Mod Launcher](https://github.com/X2CommunityCore/xcom2-launcher)
and [X2 Community Highlander](https://github.com/X2CommunityCore/X2WOTCCommunityHighlander) teams.

GPL-3.0, see [LICENSE](LICENSE). Not affiliated with Firaxis Games, 2K, Valve, Epic Games, GOG or
Nexus Mods.
