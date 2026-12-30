<p align="center"><img src=".github/assets/logo.svg" width="72" alt="CS2 Replay Studio logo"></p>

<h1 align="center">CS2 Replay Studio</h1>

<p align="center"><b>Bring the loadout you want into every CS2 replay.</b><br>
Reskin the weapons, knives, gloves and stickers in a replay, then export a new DEM.</p>

<p align="center">
  <a href="https://github.com/btrencai/cs2-replay-studio/releases"><img src="https://img.shields.io/github/v/release/btrencai/cs2-replay-studio?include_prereleases&label=version&color=0f6ce8" alt="Latest release"></a>
  <a href="https://github.com/btrencai/cs2-replay-studio/stargazers"><img src="https://img.shields.io/github/stars/btrencai/cs2-replay-studio?style=flat&label=stars&color=0f6ce8" alt="GitHub stars"></a>
  <img src="https://img.shields.io/badge/Windows-x64-0f6ce8" alt="Windows x64">
  <img src="https://img.shields.io/badge/Tauri-2-0f6ce8" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Rust-100%25%20local-0f6ce8" alt="Rust">
  <a href="LICENSE-demoinfocs.md"><img src="https://img.shields.io/badge/license-MIT-0f6ce8" alt="MIT"></a>
</p>

<p align="center"><a href="README.md">简体中文</a> · <b>English</b></p>

<!-- Uncomment once the repo has ranked on Trendshift / Upstar: swap 358399 for your trendshift.io repository id, owner/repo for the GitHub path.
<p align="center">
  <a href="https://trendshift.io/repositories/358399"><picture><source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/358399/daily?language=Rust&theme=dark"><img src="https://trendshift.io/api/badge/trendshift/repositories/358399/daily?language=Rust" width="250" height="55" alt="Trendshift: #1 Rust repository of the day"></picture></a>
  <a href="https://upstar.dev/r/owner/repo"><picture><source media="(prefers-color-scheme: dark)" srcset="https://upstar.dev/badge/owner/repo/award/windows-dark.svg"><img src="https://upstar.dev/badge/owner/repo/award/windows.svg" width="250" height="55" alt="Upstar, Windows: #1 riser of the week"></picture></a>
</p>
-->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/hero-dark.webp">
  <img src=".github/assets/hero.webp" alt="Version 1.0.1 showing the CT loadout, M4A4 finishes and editable items on both sides">
</picture>

<div align="center">

### Download

|                             | Windows x64                                                                                                                   |
| --------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| **Installer (recommended)** | [Download CS2ReplayStudio-Setup.exe from Releases](https://github.com/btrencai/cs2-replay-studio/releases) |

NSIS installer, installs for the current user by default (no administrator rights needed) and creates Start Menu / desktop shortcuts. Needs Windows 10 1809 or later and WebView2 (the installer offers to download it if missing).<br>
Currently at initial `0.1.0` pre-release stage · [All releases](https://github.com/btrencai/cs2-replay-studio/releases) · [Build from source](#building-from-source)

</div>

> [!IMPORTANT]
> The editor <b>only reads replays</b> and never touches your source file or game folder: exporting writes a new DEM to the `replays` subfolder of the per-user data directory (the result dialog opens it directly), and the original replay stays as it was. Replay processing stays local. GitHub is contacted only for manual update checks, update downloads, or release links.

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>35</h3>weapons<br><sub>Zeus included</sub></td>
    <td align="center" width="25%"><h3>20</h3>knife types · <b>89</b> gloves<br><sub>7 categories</sub></td>
    <td align="center" width="25%"><h3>2,227</h3>skin combos<br><sub>plus 11,973 stickers</sub></td>
    <td align="center" width="25%"><h3>0</h3>replay uploads<br><sub>local · open source</sub></td>
  </tr>
</table>

## Installation & highlights

- **NSIS installer and per-user data folder.** Current-user install without admin rights. Configs, drafts and exported replays live under `%LOCALAPPDATA%\CS2 Replay Studio` (`profiles` and `replays`), surviving upgrades and reinstalls.
- **In-app installer updates.** Click the version badge to check for stable releases, then download the official NSIS installer right inside the app with live progress. It verifies the release's `SHA256SUMS.txt` hash, starts the installer and quits so files can be replaced; you can still open the release page manually.
- **Stability, compatibility and performance hardening.** Fixes CTransform bitstream desync, Snappy compression-flag mismatches and malformed-input overflows/slices; streams frames instead of buffering every decompressed frame; isolates corrupted saved configs instead of locking the whole library read-only.

Upgrading from the old portable build: close it and run `CS2ReplayStudio-Setup.exe`. On first launch, existing `profiles` files next to the old exe are copied into the new user data folder without overwriting anything there; old `replays` folders stay where they are.

## Screenshots

<table>
  <tr>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/welcome-dark.webp"><img src=".github/assets/welcome.webp" alt="Welcome screen with a file picker and drop target"></picture><br><b>Open a replay</b><br>Drop a DEM, DEM.BZ2 or ZIP file into the window, or press Ctrl + O.</td>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/editor-dark.webp"><img src=".github/assets/editor.webp" alt="AK-47 Neon Rider with four original stickers and a list of changes across teams"></picture><br><b>Customize a finish</b><br>Pick a skin, set wear and pattern, or restore the selected item to its original appearance.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/stickers-dark.webp"><img src=".github/assets/stickers.webp" alt="Cloud9 search results and sticker wear and rotation controls"></picture><br><b>Edit stickers</b><br>Search by team, year or ID. Adjust wear and rotation for each sticker.</td>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/library-dark.webp"><img src=".github/assets/library.webp" alt="Library with presets, saved loadouts and bulk actions"></picture><br><b>Save a loadout</b><br>Press Ctrl + S to save both sides. Copy a full set or share a JSON file.</td>
  </tr>
</table>

## Usage

1. Run `CS2ReplayStudio-Setup.exe` and launch the app from the Start Menu or desktop shortcut. Needs WebView2; no build tools required.
2. Drop in a CS2 replay, or press **Ctrl + O**. Supports `.dem`, `.dem.bz2`, and ZIP files containing a single DEM / DEM.BZ2; input and unpacked size are capped at 768 MiB.
3. Pick a player by name or Steam ID. You can change player from the toolbar.
4. Switch between T and CT at the top left and select a weapon. A dash means the replay has no confirmed instance owned by this player. You can save a finish for that weapon in a config. The DEM export skips it.
5. Pick a skin and tune wear, pattern and stickers. Select the knife row to change the model on the right, or gloves to filter by type in the middle. Click a change to jump back to that item.
6. Click **Export DEM**. The app re-parses the result and validates it, then writes the replay and same-named JSON into the per-user `replays` folder and offers the `playdemo` command or an **Open folder** button.

> Validation covers the file header, entity order, length tables, snapshot structure and every rewritten field. Game versions and the replay protocol change, so after it passes in-app you should still confirm the look and playback after seeking in a matching CS2 version.

Use the buttons beside the finish search field to switch between thumbnails and a compact list. The app remembers your choice. Hover over a finish to preview it, click to equip it, or press Esc to dismiss the preview. Without local game images, the gallery falls back to the list. The app finds your Steam library automatically; if not, point the `CS2_GAME_DIR` environment variable at the `game\csgo` folder that contains `pak01_dir.vpk` before starting.

## FAQ

<details>
<summary><b>Does exporting change my original replay or game folder?</b></summary>

No. The editor only reads the input replay and local inventory images; exporting writes a new DEM (with a same-named JSON) into the `replays` subfolder of the per-user data folder. Your input is never overwritten and your game folder is never touched.
</details>

<details>
<summary><b>Why was some gun not reskinned?</b></summary>

The editor replaces a weapon only when both the original owner and the current holder match. A weapon picked up from a teammate or opponent stays as it was; an unconfirmed owner is skipped too. Gloves follow the player's role; one export applies valid configs for both sides.
</details>

<details>
<summary><b>Why doesn't the preview match what I see in the game?</b></summary>

Thumbnails and hover previews use static images from your local inventory. Pattern, wear and stickers aren't composited live. What you see in the matching CS2 version is what counts.
</details>

<details>
<summary><b>Does it need the network?</b></summary>

Editing and exporting work offline. Click the version number at the bottom left of the editor and choose Check for updates to query the latest stable GitHub release. With a newer installer available, **Download and install** downloads it in-app, verifies SHA-256 and launches setup. Configs and exports live under `%LOCALAPPDATA%\CS2 Replay Studio` and survive in-place upgrades.
</details>

## Config and preview

- **Ctrl + S** saves a named config covering both sides. **Ctrl + Z** undoes the last gear change. The right pane lets you copy a shared item to the other side. The library can copy whole sets.
- Theme, gallery view, favorites, draft, named configs and the last chosen player ID are saved in `profiles/studio.json` under `%LOCALAPPDATA%\CS2 Replay Studio\profiles`; take that `profiles` folder to another PC.
- Import new-style JSON and old array-format configs from the library; old configs apply to both sides and missing items keep their original gear. You can also import the JSON that was generated alongside a replay in `replays`.
- Bundled: 35 weapons (Zeus included), 20 knife types, 7 categories with 89 gloves — 2,227 skin combos plus 11,973 stickers. All from a local snapshot shipped with the release.
- A gun has up to five sticker slots; selecting a new finish clears the original stickers. After adding one, each slot has its own wear and rotation. "Clear" removes all stickers; "Restore" goes back to the replay's originals.

## Building from source

On Windows x64 install Rust stable (MSVC), Visual Studio C++ Build Tools and Windows SDK, Bun, Node.js and WebView2. Use **Developer PowerShell for VS** to get the MSVC toolchain and SDK on PATH. The first build downloads dependencies; versions are pinned by `bun.lock` and `src-tauri/Cargo.lock`.

Run these PowerShell commands from the repo root. A release build writes the NSIS installer `CS2ReplayStudio-Setup.exe` and `SHA256SUMS.txt` to the root (the original named bundle stays in `src-tauri/target/release/bundle/nsis/`); the script reuses any toolchain and cache already in `.work`.

```powershell
# check, test and build the NSIS installer
.\build.ps1

# dev build with Vite hot reload
.\build.ps1 -Dev

# checks and automated tests only
.\build.ps1 -TestOnly

# plus import/export/re-parse tests against a real replay (replace the path)
.\build.ps1 -TestOnly -Demo 'D:\Replays\match.dem'

# when extra cached dependencies are needed
.\build.ps1 -Online
```

By default the tests use generated inputs for archive handling and error paths; with `-Demo` the integration test round-trips a replay in memory without overwriting the file you pass.

The protocol bindings come from `src-tauri/crates/replay-core/proto/replay.proto` and the generated code is committed (`src-tauri/crates/replay-core/src/wire/generated.rs`). A normal build only needs `prost`, not `protoc`; after editing the proto, regenerate with `REPLAY_CORE_REGEN_PROTO=1` and `PROTOC` set.

### Code layout

| Folder                          | Responsibility                                                                                                                                                           |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `frontend/`                     | React + TypeScript, Lucide and Vite. Three-pane UI, config migration, parameter editing, themes and local state                                                          |
| `src-tauri/src/`                | Rust and Tauri 2. Desktop window, native file picker, archives, plan validation, side-aware gear filtering, inventory image decoding, session and export                 |
| `src-tauri/crates/replay-core/` | Pure-Rust Source 2 replay read/write library: DEM container, entity decoding, item ownership, skin writes and read-back validation. Called in-process by the desktop app |
| `assets/`                       | UI icons, weapon and sticker catalog, knife resource ids and third-party notices                                                                                         |
| `scripts/catalog.py`            | Regenerates knife ids and the sticker catalog from local game item definitions and localized text                                                                        |

The release build talks to Rust through Tauri IPC — no HTTP server or database for local use. In dev, Vite listens only on loopback. Git tracks only source, manifests, lockfiles and build material; replays, profiles, build outputs, game resources and local toolchains are excluded. The demoinfocs-derived code's license is in [LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) and [third-party notices](assets/licenses.txt).

## CI and releases (minimal trunk + tag-triggered)

Releases use lightweight trunk-based development and SemVer Git tags — no `develop`/`release` branches and no bot Release PRs:

- **Branches**: small fixes and single-developer iteration go straight to `main` (kept buildable and runnable). Larger features or refactors use a short-lived branch (e.g. `feat/ui-refresh`, `fix/memory-leak`) merged back into `main` and deleted afterwards.
- **Commits**: Conventional Commits (`feat:`, `fix:`, `perf:`, `refactor:`, `docs:`, `chore:`, `test:`, `ci:`) feed generated release notes.
- **Versioning**: SemVer tags `vMAJOR.MINOR.PATCH` (`v0.1.1` for bug fixes, `v0.2.0` for backwards-compatible features, `v1.0.0` for breaking changes). Suffix pre-release tags as needed (e.g. `v0.2.0-beta.1`).
- **CI checks ([`.github/workflows/ci.yml`](.github/workflows/ci.yml))**: runs `tsc`, frontend tests, `cargo fmt --check`, `clippy -D warnings` and Rust tests on pushes to `main`, PRs and manual runs. Never tags or publishes.
- **Tag releases ([`.github/workflows/release.yml`](.github/workflows/release.yml))**: only pushing a `v*` tag triggers a release. The workflow syncs the tag's `X.Y.Z` version into `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` on that exact commit, runs all tests, `fmt` and `clippy`, builds the NSIS installer once, and only then creates a GitHub Release with `CS2ReplayStudio-Setup.exe`, `SHA256SUMS.txt` and auto-generated notes (label grouping in [`.github/release.yml`](.github/release.yml)). Tags containing `-` (e.g. `-beta.1`, `-rc.1`) are published as **Pre-release** and never set as Latest, so the in-app updater (stable-only) ignores them.

Releasing takes three commands (tag a commit that is already on `origin/main`):

```bash
# 1. Make sure your code is committed and pushed to main
git push origin main

# 2. Create a new version tag (e.g. v0.2.0-beta.1 for a beta)
git tag v0.1.1

# 3. Push the tag to trigger GitHub Actions build and release
git push origin v0.1.1
```

Pushed tags are immutable; fix bugs by publishing a new patch version instead of moving a tag.

## License

[LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) · [third-party notices](assets/licenses.txt)
