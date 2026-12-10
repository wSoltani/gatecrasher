<img src="docs/gatecrasher-banner.jpg" alt="Gatecrasher, a mod manager for XCOM 2 and War of the Chosen" width="100%" />

# Gatecrasher

Gatecrasher is a mod manager for XCOM 2 and War of the Chosen on Windows. It works with copies
of the game from Steam, Epic and GOG.

## Why it exists

The Alternative Mod Launcher (AML) is the mod manager most XCOM 2 players use, and it needs
Steam. Players who own the game on Epic or GOG have no Workshop, no subscriptions, and had to
copy mod folders and edit config files by hand. Gatecrasher gives them the same tools Steam
players have, and it works for Steam copies too.

## What it does

- Finds your copies of the game and manages the base game and War of the Chosen separately.
- Turns mods on and off, and removes them with an undo.
- Installs mods from a `.zip`, `.7z` or `.rar` file or a folder, by drag and drop or a file
  picker.
- Gets Workshop mods without Steam. You paste a Workshop link, Gatecrasher asks GGNetwork for a
  download link and opens it in your browser, and you drop the downloaded zip on the window.
- Opens Nexus Mods in your browser. You download there and drop the file on the window.
- Downloads the Community Highlander from its GitHub releases, and patches it for the Epic
  version of War of the Chosen, which can't load it otherwise. The patch is made from your own
  game files.
- Checks for missing required mods, mods for the wrong game, duplicates, class override clashes
  and run order cycles, and offers a fix where there is one.
- Saves sets of mods as profiles, and exports and imports them as files.
- Edits a mod's config files as settings or as text, and backs up each file before changing it.
- Launches the game with your launch options, directly or through the store.
- Updates itself from this repository's releases.

## What it touches on your PC

- Gatecrasher reads and writes only the game's own folders: the game folder, its mod folders
  and its config folder in `Documents\My Games`. It never watches your Downloads folder or any
  other folder.
- Its own data (the mod database, backups, kept archives and removed mods) is in the app data
  folder `io.github.wsoltani.gatecrasher`, never inside the game folders.
- It contacts three services, and only when you ask: GGNetwork (`api.ggntw.com`) to look up a
  Workshop link, GitHub to download the Community Highlander, and GitHub to check for a new
  version of Gatecrasher. It has no Nexus or Steam sign-in.

## Status

Version 1.0.0-beta.1 is the first complete build. No installer has been published yet.

- The core logic has automated tests. The app has not yet been tested by players.
- The Epic copy is the one the maintainer owns and tests. Steam and GOG support follows the
  same rules but needs testers who own those copies.

## Build it yourself

You need [Node.js](https://nodejs.org), [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and
the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
pnpm install
pnpm tauri dev
```

`pnpm tauri dev` opens the app with live reload. To build the Windows installer, run
`pnpm tauri build` on Windows. The installer is written to
`target/release/bundle/nsis`.

### Work on the interface without the game

```sh
pnpm dev
```

This serves the interface at `http://localhost:1420` with a stand-in for the Rust core and a
sample library, so every screen works in a browser. Add `?mock=first-run` to the address to see
the setup steps. The other starting states are listed at the top of `src/lib/mock.ts`. A page
with every control is at `#/kit`.

### Check your changes

| Command                                                 | What it checks                                                              |
| ------------------------------------------------------- | --------------------------------------------------------------------------- |
| `pnpm lint`                                             | ESLint rules                                                                |
| `pnpm typecheck`                                        | TypeScript types                                                            |
| `pnpm test`                                             | Interface tests                                                             |
| `pnpm check:tauri`                                      | The Tauri JavaScript packages and Rust crates are on the same minor version |
| `pnpm format`                                           | Formats the interface code with Prettier                                    |
| `cargo fmt --all`                                       | Formats the Rust code                                                       |
| `cargo clippy --workspace --all-targets -- -D warnings` | Rust lints                                                                  |
| `cargo test --workspace`                                | Core tests                                                                  |

The Rust commands compile the app crate, which embeds the built interface, so run `pnpm build`
once before them. CI runs all of these on every pull request.

## How the code is laid out

| Path                | What is there                                                                                                                               |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core`       | All game logic, with no dependency on Tauri: finding installs, reading mods, config files, installing, checks, profiles, launching, storage |
| `src-tauri`         | The desktop app: a thin layer that exposes the core to the window as commands, plus the updater                                             |
| `src`               | The interface: React, Tailwind and Base UI components, with Phosphor icons                                                                  |
| `src/components/ui` | The shared controls. Screens use these and don't style their own                                                                            |
| `src/lib/mock.ts`   | The stand-in core used in the browser and in tests                                                                                          |

## Release a version

1. Set the new version in `package.json` and in `Cargo.toml` (`[workspace.package]`).
2. Add a `## <version>` section to `CHANGELOG.md`. The app shows these notes before it updates.
3. Commit, then push a tag named `v<version>`, for example `v1.0.0`.

The release workflow builds the installer, signs the update and publishes the release. A tag
with a suffix, such as `v1.1.0-beta.1`, is published as a pre-release and reaches only people
who chose the beta channel in Settings.

The workflow needs the repository secret `TAURI_SIGNING_PRIVATE_KEY`, the private half of the
update signing key. The public half is in `src-tauri/tauri.conf.json`. The app only installs
updates signed with that key, so keep a copy of the private key somewhere safe: without it, no
installed copy can be updated.

## Contribute

Bug reports and pull requests are welcome. For a bug, open Settings, go to Logs and support,
choose Copy diagnostics, and paste the result into the issue.

In a pull request, say what changed and why, and run the checks listed under
[Check your changes](#check-your-changes) first. Code comments are for things the code can't say
itself.

## Credits and licence

Gatecrasher builds on the work of the
[Alternative Mod Launcher](https://github.com/X2CommunityCore/xcom2-launcher) and the
[X2 Community Highlander](https://github.com/X2CommunityCore/X2WOTCCommunityHighlander) teams.

It is free software under the [GNU General Public License v3.0](LICENSE). It is not affiliated
with Firaxis Games, 2K, Valve, Epic Games, GOG, Nexus Mods or GGNetwork.
