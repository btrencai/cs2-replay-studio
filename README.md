<p align="center"><img src=".github/assets/logo.svg" width="72" alt="CS2 Replay Studio logo"></p>

<h1 align="center">CS2 Replay Studio</h1>

<p align="center"><b>把理想装备，带进每一场 CS2 回放。</b><br>
在回放里给武器、刀具、手套和印花换一套皮肤，导出一份新的 DEM。</p>

<p align="center">
  <a href="https://github.com/btrencai/cs2-replay-studio/releases"><img src="https://img.shields.io/github/v/release/btrencai/cs2-replay-studio?label=version&color=0f6ce8" alt="Latest release"></a>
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
  <img src=".github/assets/hero.webp" alt="CS2 Replay Studio 编辑器：左侧装备列表，中间涂装画廊，右侧外观设置">
</picture>

<div align="center">

### 下载

| | Windows x64 |
| --- | --- |
| **便携版** | [CS2ReplayStudio.exe](https://github.com/btrencai/cs2-replay-studio/releases/latest/download/CS2ReplayStudio.exe) |

一个单文件 exe，放到任意可写的文件夹双击运行。需要 Windows 10 1809 及以上和 WebView2。<br>
[全部版本](https://github.com/btrencai/cs2-replay-studio/releases) · [从源码构建](#从源码构建)

</div>

> [!IMPORTANT]
> 编辑器<b>只读回放</b>，从不改动你的原始文件和游戏目录：导出会写一份新的 DEM 到程序旁的 `replays` 目录，原回放原样保留。回放与配置均在本地处理。仅在手动检查更新或打开发布页时访问 GitHub。

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>35</h3>种武器<br><sub>含宙斯</sub></td>
    <td align="center" width="25%"><h3>20</h3>种刀型 · <b>89</b> 款手套<br><sub>7 类</sub></td>
    <td align="center" width="25%"><h3>2,227</h3>个涂装组合<br><sub>另含 11,973 枚印花</sub></td>
    <td align="center" width="25%"><h3>0</h3>次回放上传<br><sub>纯本地 · 开源</sub></td>
  </tr>
</table>

## 为什么是 CS2 Replay Studio

- **按玩家还原本场装备。** 回放里的每一个玩家都能单独换装：切换匪方 / 警方，挑武器、刀具、手套、印花，调磨损、模板和旋转角度。
- **只改自己的装备。** 编辑器按装备原主归属来替换：原主和当前持有者都匹配时才动手，捡来的队友或对手武器保持原样；确认不了原主就跳过。
- **一份回放，一份新 DEM。** 导出时重新解析，通过包头、实体顺序、长度表、快照结构和逐字段校验，再把回放和同名 JSON 写进 `replays` 目录。
- **什么都不用装。** 一个便携 exe，点开就能用；编辑和导出均可离线完成。
- **想改哪把枪就改哪把。** 导入后所有装备默认保留，只导出主动修改的项目。

## 功能

<table>
  <tr>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/editor-dark.webp"><img src=".github/assets/editor.webp" alt="CS2 Replay Studio 编辑器界面，三栏布局"></picture><br><b>三栏编辑器</b><br>左侧装备列表，中间涂装画廊，右侧外观设置。换阵营、搜装备、对比涂装一步到位。</td>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/welcome-dark.webp"><img src=".github/assets/welcome.webp" alt="CS2 Replay Studio 欢迎页：选择回放文件，支持拖入 .dem、.dem.bz2、.zip"></picture><br><b>欢迎页</b><br>拖入回放，或按 Ctrl + O 选择。支持 .dem、.dem.bz2 和 zip。</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/library-dark.webp"><img src=".github/assets/library.webp" alt="配置库弹窗：快捷方案、我的配置、批量操作、导入导出 JSON"></picture><br><b>配置库</b><br>命名方案、快捷方案、批量复制、导入 / 导出 JSON。Ctrl + S 保存，Ctrl + Z 撤销。</td>
    <td width="50%" valign="top"><b>磨损 · 模板 · 印花</b><br>磨损滑块 + 精确输入，模板编号，最多五个印花位。每个印花位可单独调磨损和旋转角度；「清空」「恢复原样」一键切换。</td>
  </tr>
</table>

- **阵营独立**：匪方与警方各配一套。列表里的 T / CT 数字是该玩家在该阵营出现过的自有装备种类，左侧只显示本场自有装备，刀具合并为一个位置。
- **只改某一把枪**：切到目标阵营点选那把枪的涂装，其他武器保持原样。
- **印花**：枪械最多五个印花位，更换涂装会清空原印花。需要沿用时点击「恢复原印花」，也可以自行添加。
- **配置迁移**：主题、收藏、草稿、已命名方案和最近选择的玩家 ID 保存到 `profiles/studio.json`。从配置库导出单个 JSON 即可分享搭配，旧版数组配置也能导入。
- **主题**：浅色 / 深色两套，一键切换。

## 使用

1. 把 `CS2ReplayStudio.exe` 放到可写的文件夹，双击打开。需要 WebView2，无需编译环境。
2. 拖入一份 CS2 回放，或按 **Ctrl + O**。支持 `.dem`、`.dem.bz2`，以及包含单场 DEM / DEM.BZ2 的 ZIP；输入和解压后文件上限 768 MiB。
3. 按名字或 Steam ID 选择玩家。工具栏可重新选择玩家。
4. 在左上切换匪方与警方；默认查看「本场自有」，点击「显示全部装备」可浏览目录。皮肤无法识别时显示编号或原版提示。
5. 选择涂装，调整磨损、模板和印花。选中「近战与手套」里的刀可在右侧切换刀型；选中手套后在中间按类型筛选。
6. 点击 **导出 DEM**。程序重新解析导出内容并校验，通过后把回放和同名 JSON 写入 EXE 旁的 `replays` 目录，完成后可复制 `playdemo` 命令。

> 校验包含包头、实体顺序、长度表、快照结构和每个改写字段。游戏版本和回放协议会变化，程序内通过校验后，仍建议在对应版本的 CS2 中确认最终显示与拖动进度条后的播放效果。

未找到游戏资源时，涂装以文字列表显示。中央预览使用本机库存的静态图片（模板、磨损与印花不会实时叠加到预览图上）。程序会自动搜索 Steam 库；如未找到，可将环境变量 `CS2_GAME_DIR` 指向含 `pak01_dir.vpk` 的 `game\csgo` 目录再启动。

## 常见问题

<details>
<summary><b>导出会改动我的原回放吗？游戏目录呢？</b></summary>

不会。编辑器只读取输入回放和本地库存图片；导出会生成新的 DEM 文件（连同同名 JSON）写入 EXE 旁的 `replays` 目录，不覆盖输入，也不修改游戏目录。
</details>

<details>
<summary><b>为什么有的枪没被换皮？</b></summary>

编辑器只在「装备原主」和「当前持有者」都匹配时才替换武器。捡来的队友或对手武器会保持原样；无法确认原主时也会跳过。手套按玩家角色归属处理；导出一次会处理双方的有效配置。
</details>

<details>
<summary><b>预览图和游戏里看到的不一样？</b></summary>

中央展示的是本机库存静态图，模板、磨损与印花不会实时叠加。最终效果以对应版本的 CS2 里为准。
</details>

<details>
<summary><b>需要联网吗？</b></summary>

编辑、导出无需联网。点击底栏版本号，在弹窗中点「检查更新」会查询 GitHub 的最新正式版。可从「发布页」下载便携版，关闭旧版后替换 EXE，保留同目录的 `profiles` 和 `replays`。
</details>

## 配置与预览

- **Ctrl + S** 保存包括两边装备的命名方案。**Ctrl + Z** 撤销最近一次装备修改。右下角按钮只复制当前装备，配置库可以整套复制。
- 主题、收藏、草稿、已命名方案和最近选择的玩家 ID 保存在 `profiles/studio.json`；换电脑时带上 `profiles` 目录即可。
- 支持从配置库导入新版 JSON 和旧版数组配置；旧配置应用到双方，缺失项沿用原装备。也可以直接导入 `replays` 里生成的配套 JSON。
- 内置 35 种武器（含宙斯）、20 种刀型、7 类共 89 款手套，合计 2,227 个涂装组合，另含 11,973 枚印花，是随版本提供的本地快照。
- 枪械最多五个印花位，换涂装时清空旧印花，单独调整磨损或模板时保留原印花。导入已有方案时沿用其印花设置。

## 从源码构建

在 Windows x64 上准备 Rust stable（MSVC）、Visual Studio C++ Build Tools 与 Windows SDK、Bun、Node.js 和 WebView2。使用 **Developer PowerShell for VS** 可直接加载 MSVC 和 SDK。首次构建会联网下载依赖，版本由 `bun.lock` 和 `src-tauri/Cargo.lock` 固定。

在项目根目录运行下列 PowerShell 命令。正式构建会在根目录生成 `CS2ReplayStudio.exe`；脚本优先复用本机 `.work` 里已有的工具链和缓存，首次克隆无需手动创建该目录。

```powershell
# 检查、测试并构建便携 EXE
.\build.ps1

# 启动开发版，Vite 热更新
.\build.ps1 -Dev

# 仅运行检查和自动化测试
.\build.ps1 -TestOnly

# 附加真实回放的导入、导出和再次解析测试，示例路径替换为本机回放
.\build.ps1 -TestOnly -Demo 'D:\Replays\match.dem'

# 需要补充缓存依赖时使用
.\build.ps1 -Online
```

默认测试用生成的输入验证压缩包处理和错误分支；提供 `-Demo` 时集成测试在内存中验证回放往返，不会覆盖传入文件。

协议绑定的来源是 `src-tauri/crates/replay-core/proto/replay.proto`，生成结果已入库（`src-tauri/crates/replay-core/src/wire/generated.rs`）。普通构建只需 `prost`，不需要 `protoc`；修改 proto 后用 `REPLAY_CORE_REGEN_PROTO=1` 并设置 `PROTOC` 重新生成。

### 代码结构

| 目录 | 职责 |
| --- | --- |
| `frontend/` | React + TypeScript、HeroUI、Lucide 与 Vite。三栏界面、配置迁移、参数编辑、主题和本地状态 |
| `src-tauri/src/` | Rust 与 Tauri 2。桌面窗口、原生文件选择、压缩包、方案校验、阵营装备筛选、库存图片解码、会话和导出 |
| `src-tauri/crates/replay-core/` | 纯 Rust 的 Source 2 回放读写库：DEM 容器、实体解码、装备归属、换肤写入与回读校验。由桌面程序在进程内直接调用 |
| `assets/` | 界面图标、装备与印花目录、刀具资源标识和第三方许可 |
| `scripts/catalog.py` | 从本机提取的游戏物品定义和本地化文本重新生成刀具标识及印花目录 |

发行版通过 Tauri IPC 调用 Rust，本地使用无需起 HTTP 服务或配置数据库。开发时 Vite 仅监听回环地址。Git 仅跟踪源码、清单、锁文件和构建资料，排除回放、配置库、打包产物、游戏资源包和本机工具链。所用 demoinfocs 派生代码的许可见 [LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) 和 [第三方许可](assets/licenses.txt)。

## 自动构建与发布

仓库已配置 [`.github/workflows/release.yml`](.github/workflows/release.yml)。在 Windows runner 上自动执行 Bun 安装、前端检查与测试、便携 EXE 构建、Rust 测试，并生成 `SHA256SUMS.txt`。

推送到 `main` 会自动构建并发布一个预发布版本（标签形如 `v{run_number}-main.{attempt}`，不会覆盖正式版）。推送 `v` 开头的 Git 标签则创建正式发布：

```powershell
git tag v1.0.0
git push origin v1.0.0
```

也可以在 GitHub 的 **Actions → Build and Release → Run workflow** 手动运行：填写 `tag` 会创建 / 更新该标签的 Release；留空则只构建并保留 workflow artifact，不发布。正式标签或手动填写的名称包含 `-`（如 `v1.0.0-beta.1`）时自动标记为预发布。

> 修改版本号时同步更新 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 与 `src-tauri/Cargo.lock` 后打标签；预发布版本建议使用 `v1.0.0-beta.1` 形式。

## License

[LICENSE-demoinfocs.md](LICENSE-demoinfocs.md) · [第三方许可](assets/licenses.txt)
