<p align="center"><img src=".github/assets/logo.svg" width="72" alt="CS2 Replay Studio logo"></p>

<h1 align="center">CS2 Replay Studio</h1>

<p align="center"><b>Bring the loadout you want into every CS2 replay.</b><br>
Reskin the weapons, knives, gloves and stickers in a replay, then export a new DEM.</p>

<p align="center">
  <a href="https://github.com/btrencai/cs2-replay-studio/releases"><img src="https://img.shields.io/github/v/release/btrencai/cs2-replay-studio?label=version&color=0f6ce8" alt="Latest release"></a>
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

| | Windows x64 |
| --- | --- |
| **Portable** | [CS2ReplayStudio.exe](https://github.com/btrencai/cs2-replay-studio/releases/latest/download/CS2ReplayStudio.exe) |

A single portable exe — drop it in any writable folder and double-click. Needs Windows 10 1809 or later and WebView2.<br>
[v1.0.1 release notes](https://github.com/btrencai/cs2-replay-studio/releases/tag/v1.0.1) · [All releases](https://github.com/btrencai/cs2-replay-studio/releases) · [Build from source](#building-from-source)

</div>

> [!IMPORTANT]
> The editor <b>only reads replays</b> and never touches your source file or game folder: exporting writes a new DEM to the `replays` folder next to the exe, and the original replay stays as it was. Replay processing stays local. Manual update checks and release links contact GitHub.

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>35</h3>weapons<br><sub>Zeus included</sub></td>
    <td align="center" width="25%"><h3>20</h3>knife types · <b>89</b> gloves<br><sub>7 categories</sub></td>
    <td align="center" width="25%"><h3>2,227</h3>skin combos<br><sub>plus 11,973 stickers</sub></td>
    <td align="center" width="25%"><h3>0</h3>replay uploads<br><sub>local · open source</sub></td>
  </tr>
</table>

## What's new in 1.0.1

- **See each player's loadout.** Choose a player, switch between T and CT, and select a weapon directly. The FAMAS now appears on CT. Both the M4A4 and M4A1-S appear when the player equips both. Missing slots use team defaults.
- **Browse finishes faster.** Switch between thumbnails and a compact list next to the search box. Hover to preview and click to equip. The app remembers your preferred view. The screenshot above shows the list used when local inventory images are unavailable.
- **Review changes before export.** Click a change to return to the weapon on the correct side. Config-only items stay in your saved loadout and are excluded from the export count.

To upgrade, close the app and replace `CS2ReplayStudio.exe` in its current directory. Keep the `profiles` and `replays` folders.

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

1. Put `CS2ReplayStudio.exe` in a writable folder and double-click it. Needs WebView2; no build tools required.
2. Drop in a CS2 replay, or press **Ctrl + O**. Supports `.dem`, `.dem.bz2`, and ZIP files containing a single DEM / DEM.BZ2; input and unpacked size are capped at 768 MiB.
3. Pick a player by name or Steam ID. You can change player from the toolbar.
4. Switch between T and CT at the top left and select a weapon. A dash means the replay has no confirmed instance owned by this player. You can save a finish for that weapon in a config. The DEM export skips it.
5. Pick a skin and tune wear, pattern and stickers. Select the knife row to change the model on the right, or gloves to filter by type in the middle. Click a change to jump back to that item.
6. Click **Export DEM**. The app re-parses the result and validates it, then writes the replay and same-named JSON into the `replays` folder next to the exe and offers the `playdemo` command.

> Validation covers the file header, entity order, length tables, snapshot structure and every rewritten field. Game versions and the replay protocol change, so after it passes in-app you should still confirm the look and playback after seeking in a matching CS2 version.

Use the buttons beside the finish search field to switch between thumbnails and a compact list. The app remembers your choice. Hover over a finish to preview it, click to equip it, or press Esc to dismiss the preview. Without local game images, the gallery falls back to the list. The app finds your Steam library automatically; if not, point the `CS2_GAME_DIR` environment variable at the `game\csgo` folder that contains `pak01_dir.vpk` before starting.

## FAQ

<details>
<summary><b>Does exporting change my original replay or game folder?</b></summary>

No. The editor only reads the input replay and local inventory images; exporting writes a new DEM (with a same-named JSON) into the `replays` folder next to the exe. Your input is never overwritten and your game folder is never touched.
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

Editing and exporting work offline. Click the version number at the bottom left of the editor and choose Check for updates to query the latest stable GitHub release. Close the editor before replacing the portable EXE and keep the profiles and replays folders.
</details>

## Config and preview

- **Ctrl + S** saves a named config covering both sides. **Ctrl + Z** undoes the last gear change. The right pane lets you copy a shared item to the other side. The library can copy whole sets.
- Theme, gallery view, favorites, draft, named configs and the last chosen player ID are saved in `profiles/studio.json`; take the `profiles` folder to another PC.
- Import new-style JSON and old array-format configs from the library; old configs apply to both sides and missing items keep their original gear. You can also import the JSON that was generated alongside a replay in `replays`.
- Bundled: 35 weapons (Zeus included), 20 knife types, 7 categories with 89 gloves — 2,227 skin combos plus 11,973 stickers. All from a local snapshot shipped with the release.
- A gun has up to five sticker slots; selecting a new finish clears the original stickers. After adding one, each slot has its own wear and rotation. "Clear" removes all stickers; "Restore" goes back to the replay's originals.

## Building from source

On Windows x64 install Rust stable (MSVC), Visual Studio C++ Build Tools and Windows SDK, Bun, Node.js and WebView2. Use **Developer PowerShell for VS** to get the MSVC toolchain and SDK on PATH. The first build downloads dependencies; versions are pinned by `bun.lock` and `src-tauri/Cargo.lock`.

Run these PowerShell commands from the repo root. A release build writes `CS2ReplayStudio.exe` to the root; the script reuses any toolchain and cache already in `.work`, and a fresh clone needs no manual setup.

```powershell
# check, test and build the portable exe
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

| Folder | Responsibility |
| --- | --- |
| `frontend/` | React + TypeScript, HeroUI, Lucide and Vite. Three-pane UI, config migration, parameter editing, themes and local state |
| `src-tauri/src/` | Rust and Tauri 2. Desktop window, native file picker, archives, plan validation, side-aware gear filtering, inventory image decoding, session and export |
| `src-tauri/crates/replay-core/` | Pure-Rust Source 2 replay read/write library: DEM container, entity decoding, item ownership, skin writes and read-back validation. Called in-process by the desktop app |
| `assets/` | UI icons, weapon and sticker catalog, knife resource ids and third-party notices |
| `scripts/catalog.py` | Regenerates knife ids and the sticker catalog from local game item definitions and localized text |

The release build talks to Rust through Tauri IPC — no HTTP server or database for local use. In dev, Vite listens only on loopback. Git tracks only source, manifests, lockfiles and build material; replays, profiles, build outputs, game resources and local toolchains are excluded. The demoinfocs-derived code's license is in [LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) and [third-party notices](assets/licenses.txt).

## CI and releases

The repo ships [`.github/workflows/release.yml`](.github/workflows/release.yml). On a Windows runner it installs Bun, runs the frontend check and tests, `cargo fmt` and `cargo clippy` checks, builds the portable exe, runs the Rust tests and generates `SHA256SUMS.txt`.

Pushing to `main` runs build verification and keeps a workflow artifact without publishing a prerelease. Pushing a `v*` tag creates a Release:

```powershell
git tag v1.0.1
git push origin v1.0.1
```

You can also run **Actions → Build and Release → Run workflow** by hand: filling in `tag` creates/updates that tag's Release; leaving it empty only builds and keeps the workflow artifact. A tag or manually entered name containing `-` (e.g. `v1.0.1-beta.1`) is marked as a prerelease automatically.

> When bumping the version, update `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock` together, then tag. For a prerelease use the `v1.0.1-beta.1` form.

## License

[LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) · [third-party notices](assets/licenses.txt)
