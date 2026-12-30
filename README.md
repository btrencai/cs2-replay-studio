<p align="center"><img src=".github/assets/logo.svg" width="72" alt="CS2 Replay Studio logo"></p>

<h1 align="center">CS2 Replay Studio</h1>

<p align="center"><b>把理想装备，带进每一场 CS2 回放。</b><br>
在回放里给武器、刀具、手套和印花换一套皮肤，导出一份新的 DEM。</p>

<p align="center">
  <a href="https://github.com/btrencai/cs2-replay-studio/releases"><img src="https://img.shields.io/github/v/release/btrencai/cs2-replay-studio?include_prereleases&label=version&color=0f6ce8" alt="Latest release"></a>
  <a href="https://github.com/btrencai/cs2-replay-studio/stargazers"><img src="https://img.shields.io/github/stars/btrencai/cs2-replay-studio?style=flat&label=stars&color=0f6ce8" alt="GitHub stars"></a>
  <img src="https://img.shields.io/badge/Windows-x64-0f6ce8" alt="Windows x64">
  <img src="https://img.shields.io/badge/Tauri-2-0f6ce8" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Rust-纯本地-0f6ce8" alt="Rust">
  <a href="LICENSE-demoinfocs.md"><img src="https://img.shields.io/badge/license-MIT-0f6ce8" alt="MIT"></a>
</p>

<p align="center"><a href="README.en.md">English</a> · <b>简体中文</b></p>

<!-- 上榜 Trendshift / Upstar 后取消注释：把 358399 换成 trendshift.io 仓库页的编号，把 owner/repo 换成自己的。
<p align="center">
  <a href="https://trendshift.io/repositories/358399"><picture><source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/358399/daily?language=Rust&theme=dark"><img src="https://trendshift.io/api/badge/trendshift/repositories/358399/daily?language=Rust" width="250" height="55" alt="Trendshift: #1 Rust repository of the day"></picture></a>
  <a href="https://upstar.dev/r/owner/repo"><picture><source media="(prefers-color-scheme: dark)" srcset="https://upstar.dev/badge/owner/repo/award/windows-dark.svg"><img src="https://upstar.dev/badge/owner/repo/award/windows.svg" width="250" height="55" alt="Upstar, Windows: #1 riser of the week"></picture></a>
</p>
-->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/hero-dark.webp">
  <img src=".github/assets/hero.webp" alt="1.0.1 编辑器显示 CT 装备栏、M4A4 涂装和双方本场可换肤的装备">
</picture>

<div align="center">

### 下载

|                    | Windows x64                                                                                                                   |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| **安装版（推荐）** | [Releases 页面下载 CS2ReplayStudio-Setup.exe](https://github.com/btrencai/cs2-replay-studio/releases) |

NSIS 安装程序，默认安装到当前用户目录（无需管理员权限），自动创建开始菜单与桌面快捷方式。需要 Windows 10 1809 及以上和 WebView2（缺失时安装器会引导安装）。<br>
当前处于 `0.1.0` 初期非正式版（Pre-release）阶段 · [全部版本](https://github.com/btrencai/cs2-replay-studio/releases) · [从源码构建](#从源码构建)

</div>

> [!IMPORTANT]
> 编辑器<b>只读回放</b>，从不改动你的原始文件和游戏目录：导出会写一份新的 DEM 到用户数据目录的 `replays` 子目录（导出完成弹窗可一键打开），原回放原样保留。回放与配置均在本地处理。仅在手动检查更新、下载更新或打开发布页时访问 GitHub。

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>35</h3>种武器<br><sub>含宙斯</sub></td>
    <td align="center" width="25%"><h3>20</h3>种刀型 · <b>89</b> 款手套<br><sub>7 类</sub></td>
    <td align="center" width="25%"><h3>2,227</h3>个涂装组合<br><sub>另含 11,973 枚印花</sub></td>
    <td align="center" width="25%"><h3>0</h3>次回放上传<br><sub>纯本地 · 开源</sub></td>
  </tr>
</table>

## 安装版与功能亮点

- **NSIS 安装版与独立数据目录。** 默认当前用户安装、无需管理员权限；配置、草稿和导出回放存放在 `%LOCALAPPDATA%\CS2 Replay Studio` 下的 `profiles` 与 `replays`，覆盖升级或重装不会丢配置。
- **应用内直接下载安装更新。** 点击左下角版本号检查正式版后，可直接在弹窗里下载官方安装包（显示进度），自动按 Release 的 `SHA256SUMS.txt` 校验哈希，再启动安装程序并退出当前程序完成覆盖升级；也可选择只打开发布页。
- **稳定性、回放兼容与性能加固。** 修复特殊变换字段解码错位、压缩失败标记不一致、多处畸形输入越界与整数溢出问题；切换为流式逐帧处理减少大回放内存驻留；单条损坏配置不再导致整个配置库只读。

从旧便携版升级到安装版时，关闭旧版并运行 `CS2ReplayStudio-Setup.exe`；首次启动会自动把旧 EXE 旁的 `profiles` 配置复制到新数据目录（原文件保留，已存在的同名新配置不会被覆盖），旧 `replays` 目录仍留在原处。

## 界面一览

<table>
  <tr>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/welcome-dark.webp"><img src=".github/assets/welcome.webp" alt="选择文件或拖入回放的欢迎页"></picture><br><b>导入回放</b><br>拖入 DEM、DEM.BZ2 或 ZIP 文件，或按 Ctrl + O 选择文件。</td>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/editor-dark.webp"><img src=".github/assets/editor.webp" alt="AK-47 霓虹骑士、四枚原印花与跨阵营修改清单"></picture><br><b>调整外观</b><br>更换皮肤、调整磨损和模板，点击「恢复原样」可撤回当前装备的修改。</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/stickers-dark.webp"><img src=".github/assets/stickers.webp" alt="搜索 Cloud9 印花并调整磨损与角度"></picture><br><b>编辑印花</b><br>按战队、年份或编号搜索印花，分别设置磨损和旋转角度。</td>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/library-dark.webp"><img src=".github/assets/library.webp" alt="配置库中的快捷方案、命名方案与批量操作"></picture><br><b>配置库</b><br>按 Ctrl + S 保存双方搭配。可以复制整套装备，也可以通过 JSON 分享。</td>
  </tr>
</table>

## 使用

1. 下载并运行 `CS2ReplayStudio-Setup.exe` 完成安装，从开始菜单或桌面快捷方式启动。需要 WebView2，无需编译环境。
2. 拖入一份 CS2 回放，或按 **Ctrl + O**。支持 `.dem`、`.dem.bz2`，以及包含单场 DEM / DEM.BZ2 的 ZIP；输入和解压后文件上限 768 MiB。
3. 按名字或 Steam ID 选择玩家。工具栏可重新选择玩家。
4. 在左上切换 T 和 CT，直接点装备。右侧短横线表示本场没有自有记录，仍可选涂装保存到配置。这类修改会标为「仅配置」，导出时跳过。
5. 选择涂装，调整磨损、模板和印花。点刀后在右侧切换刀型，点手套后在中间按类型筛选。点击修改清单中的条目可跳回对应装备。
6. 点击 **导出 DEM**。程序重新解析导出内容并校验，通过后把回放和同名 JSON 写入用户数据目录的 `replays` 目录，完成后可复制 `playdemo` 命令或点「打开文件夹」查看。

> 校验包含包头、实体顺序、长度表、快照结构和每个改写字段。游戏版本和回放协议会变化，程序内通过校验后，仍建议在对应版本的 CS2 中确认最终显示与拖动进度条后的播放效果。

涂装搜索框右侧可切换图片和列表模式，程序会记住选择。鼠标悬停在涂装上即可看大图，点击装备，按 Esc 收起预览。找不到本地图片资源时自动使用文字列表。程序会自动搜索 Steam 库；如未找到，可将环境变量 `CS2_GAME_DIR` 指向含 `pak01_dir.vpk` 的 `game\csgo` 目录再启动。

## 常见问题

<details>
<summary><b>导出会改动我的原回放吗？游戏目录呢？</b></summary>

不会。编辑器只读取输入回放和本地库存图片；导出会生成新的 DEM 文件（连同同名 JSON）写入用户数据目录的 `replays` 子目录，不覆盖输入，也不修改游戏目录。
</details>

<details>
<summary><b>为什么有的枪没被换皮？</b></summary>

编辑器只在「装备原主」和「当前持有者」都匹配时才替换武器。捡来的队友或对手武器会保持原样；无法确认原主时也会跳过。手套按玩家角色归属处理；导出一次会处理双方的有效配置。
</details>

<details>
<summary><b>预览图和游戏里看到的不一样？</b></summary>

缩略图与悬停预览使用本机库存静态图，模板、磨损与印花不会实时叠加。最终效果以对应版本的 CS2 里为准。
</details>

<details>
<summary><b>需要联网吗？</b></summary>

编辑、导出无需联网。点击版本号（编辑器左下角），在弹窗中点「检查更新」会查询 GitHub 的最新正式版；发现新版时可点「下载并安装」在应用内完成下载、SHA-256 校验与启动安装，也可从「发布页」手动下载安装包。安装版的配置与导出位于 `%LOCALAPPDATA%\CS2 Replay Studio` 下，覆盖升级自动保留。
</details>

## 配置与预览

- **Ctrl + S** 保存包括两边装备的命名方案。**Ctrl + Z** 撤销最近一次装备修改。双方都有的装备可以在右侧单件复制，配置库可以整套复制。
- 主题、涂装显示模式、收藏、草稿、已命名方案和最近选择的玩家 ID 保存在用户数据目录的 `profiles/studio.json`（`%LOCALAPPDATA%\CS2 Replay Studio\profiles`）；换电脑时带上该 `profiles` 目录即可。
- 支持从配置库导入新版 JSON 和旧版数组配置；旧配置应用到双方，缺失项沿用原装备。也可以直接导入 `replays` 里生成的配套 JSON。
- 内置 35 种武器（含宙斯）、20 种刀型、7 类共 89 款手套，合计 2,227 个涂装组合，另含 11,973 枚印花，是随版本提供的本地快照。
- 枪械最多五个印花位，换涂装时清空旧印花，单独调整磨损或模板时保留原印花。导入已有方案时沿用其印花设置。

## 从源码构建

在 Windows x64 上准备 Rust stable（MSVC）、Visual Studio C++ Build Tools 与 Windows SDK、Bun、Node.js 和 WebView2。使用 **Developer PowerShell for VS** 可直接加载 MSVC 和 SDK。首次构建会联网下载依赖，版本由 `bun.lock` 和 `src-tauri/Cargo.lock` 固定。

在项目根目录运行下列 PowerShell 命令。正式构建会在根目录生成 NSIS 安装包 `CS2ReplayStudio-Setup.exe`（原始命名产物保留在 `src-tauri/target/release/bundle/nsis/`）以及对应的 `SHA256SUMS.txt`；脚本优先复用本机 `.work` 里已有的工具链和缓存，首次克隆无需手动创建该目录。

```powershell
# 检查、测试并构建 NSIS 安装包
.\build.ps1

# 启动开发版，Vite 热更新
.\build.ps1 -Dev

# 仅运行检查和自动化测试
.\build.ps1 -TestOnly

# 附加真实回放的导入、导出和再次解析测试（其中清印花用例需要样本含带印花的 T 方 AK）
.\build.ps1 -TestOnly -Demo 'D:\Replays\match.dem'

# 需要补充缓存依赖时使用
.\build.ps1 -Online
```

默认测试用生成的输入验证压缩包处理和错误分支；提供 `-Demo` 时集成测试在内存中验证回放往返，不会覆盖传入文件。
也可以单独运行与 CI 一致的 Rust 静态检查：

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --workspace --all-targets --locked --manifest-path src-tauri/Cargo.toml -- -D warnings
```

协议绑定的来源是 `src-tauri/crates/replay-core/proto/replay.proto`，生成结果已入库（`src-tauri/crates/replay-core/src/wire/generated.rs`）。普通构建只需 `prost`，不需要 `protoc`；修改 proto 后用 `REPLAY_CORE_REGEN_PROTO=1` 并设置 `PROTOC` 重新生成。

### 代码结构

| 目录                            | 职责                                                                                                         |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `frontend/`                     | React + TypeScript、Lucide 与 Vite。三栏界面、配置迁移、参数编辑、主题和本地状态                             |
| `src-tauri/src/`                | Rust 与 Tauri 2。桌面窗口、原生文件选择、压缩包、方案校验、阵营装备筛选、库存图片解码、会话和导出            |
| `src-tauri/crates/replay-core/` | 纯 Rust 的 Source 2 回放读写库：DEM 容器、实体解码、装备归属、换肤写入与回读校验。由桌面程序在进程内直接调用 |
| `assets/`                       | 界面图标、装备与印花目录、刀具资源标识和第三方许可                                                           |
| `scripts/catalog.py`            | 从本机提取的游戏物品定义和本地化文本重新生成刀具标识及印花目录                                               |

发行版通过 Tauri IPC 调用 Rust，本地使用无需起 HTTP 服务或配置数据库。开发时 Vite 仅监听回环地址。Git 仅跟踪源码、清单、锁文件和构建资料，排除回放、配置库、打包产物、游戏资源包和本机工具链。所用 demoinfocs 派生代码的许可见 [LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) 和 [第三方许可](assets/licenses.txt)。

## 自动构建与发布（极简主干 + Tag 触发）

Agent 协作与版本管理统一规则见根目录 [`AGENTS.md`](AGENTS.md)。

仓库采用极简主干开发与语义化 Tag 自动发版，不设 `develop` / `release` 分支，也不用机器人 Release PR：

- **分支策略**：日常小修小补直接提交到 `main`（保持 `main` 可编译、可运行）；较大功能或重构从 `main` 拉临时分支（如 `feat/ui-refresh`、`fix/memory-leak`），合并回 `main` 后删除。
- **提交规范**：采用 Conventional Commits（`feat:`、`fix:`、`perf:`、`refactor:`、`docs:`、`chore:`、`test:`、`ci:`），方便自动生成更新日志。
- **版本号规则**：遵循 SemVer（`v主版本.次版本.修订号`）。只修 Bug 递增 Patch（如 `0.1.0 → 0.1.1`），加新功能且兼容递增 Minor（`0.1.1 → 0.2.0`），不兼容改动递增 Major（`→ 1.0.0`）；测试版可加后缀（如 `v0.2.0-beta.1`）。
- **CI 检查（[`.github/workflows/ci.yml`](.github/workflows/ci.yml)）**：推送 `main`、PR 或手动触发时运行 `tsc`、前端测试、`cargo fmt --check`、`clippy -D warnings` 与 Rust 测试，**绝不打标签或发布 Release**。
- **Tag 发版（[`.github/workflows/release.yml`](.github/workflows/release.yml)）**：只有推送 `v*` 开头的 Tag 才会触发。工作流在该 Tag 对应的提交上先把版本号（去掉 `v` 及后缀的 `X.Y.Z`）自动注入 `package.json`、`tauri.conf.json`、`Cargo.toml` 与 `Cargo.lock`，再执行完整测试、`fmt`、`clippy` 并构建 NSIS 安装包；全部通过后才创建 GitHub Release，上传 `CS2ReplayStudio-Setup.exe` 和 `SHA256SUMS.txt`，并用 `generate_release_notes` 自动生成更新记录（分组规则见 [`.github/release.yml`](.github/release.yml)，按 PR 标签归类到 `Features` / `Bug Fixes` 等）。Tag 名含 `-`（如 `-beta.1`、`-rc.1`）时自动标记为 **Pre-release** 且不设为 Latest；只有正式版才会被应用内「检查更新」推送给用户。

日常发版只需 3 步（Tag 建议打在已推送到 `origin/main` 的最新提交上）：

```bash
# 1. 确保代码已提交并推送到 main
git push origin main

# 2. 打一个新版本标签（测试版如 v0.2.0-beta.1）
git tag v0.1.1

# 3. 推送标签，自动触发 GitHub Actions 构建并发布
git push origin v0.1.1
```

注意：应用内自更新比较的是 `Cargo.toml` 编译版本与正式版 Tag，发测试版时用户手动从 Pre-release 页面下载安装即可。已推送的 Tag 视为不可变，出错请发新的修订版本号。

## License

[LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) · [第三方许可](assets/licenses.txt)
