# Contributing to Gatecrasher

Bug reports and pull requests are welcome. To report a bug, follow
[Bug reports](README.md#bug-reports) in the README.

## Set up

You need [Node.js](https://nodejs.org), [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and
the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
pnpm install
pnpm tauri dev
```

`pnpm tauri dev` opens the app with live reload. To build the Windows installer, run
`pnpm tauri build` on Windows. The installer is written to `target/release/bundle/nsis`. On
Linux, `pnpm tauri build --bundles appimage` writes the AppImage to
`target/release/bundle/appimage`. On a Mac, `pnpm tauri build --bundles app,dmg` writes the app
and disk image to `target/release/bundle`.

### Work on the interface without the game

```sh
pnpm dev
```

This serves the interface at `http://localhost:1420` with a stand-in for the Rust core and a
sample library, so every screen works in a browser. Add `?mock=first-run` to the address to see
the setup steps. The other starting states are listed at the top of `src/lib/mock.ts`. A page
with every control is at `#/kit`.

## Check your changes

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
once before them. On a pull request, CI runs the checks for the parts it changes.

## How the code is laid out

| Path                | What is there                                                                                                                               |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core`       | All game logic, with no dependency on Tauri: finding installs, reading mods, config files, installing, checks, profiles, launching, storage |
| `src-tauri`         | The desktop app: a thin layer that exposes the core to the window as commands, plus the updater                                             |
| `src`               | The interface: React, Tailwind and Base UI components, with Phosphor icons                                                                  |
| `src/components/ui` | The shared controls. Screens use these and don't style their own                                                                            |
| `src/lib/mock.ts`   | The stand-in core used in the browser and in tests                                                                                          |

## Pull requests

Say what changed and why, and run the checks above first. Code comments are for things the code
can't say itself.

## Release a version

For maintainers.

1. Add a `## <version>` section to `CHANGELOG.md`. The app shows these notes before it updates.
2. Run `pnpm release <version>`. It sets the version in `package.json`, `Cargo.toml` and
   `Cargo.lock` and checks that they match the changelog.
3. Commit on a branch named `chore/release-<version>` and merge it. CI skips a PR that only
   changes those four files.
4. Push a tag named `v<version>`, for example `v1.0.0`.

The release workflow builds the Windows installer, the Linux AppImage and the Mac app, signs the
updates and publishes the release. A tag
with a suffix, such as `v1.1.0-beta.1`, is published as a pre-release and reaches only people
on the Beta channel in Settings.

The workflow signs updates with the repository secret `TAURI_SIGNING_PRIVATE_KEY`. The public
key is in `src-tauri/tauri.conf.json`.
