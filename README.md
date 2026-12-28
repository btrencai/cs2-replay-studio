# 映彩 · CS2 回放换肤桌面版

一个在 Windows x64 上运行的 CS2 回放编辑器。编辑器只读取回放和本地库存图片。导出生成新的 DEM 文件，不覆盖输入，也不会修改游戏目录。可在导入比赛前编辑搭配。

## 使用

1. 把 `映彩.exe` 放到可写的文件夹，双击打开。运行环境需要 WebView2。使用者无需安装编译环境。
2. 拖入一份 CS2 回放，或按 **Ctrl + O**。支持 `.dem`、`.dem.bz2` 和包含单场 DEM 或 DEM.BZ2 的 ZIP。输入和解压后文件均限制为 768 MiB。
3. 按名字或 Steam ID 选择玩家。列表中的 T 和 CT 数字分别表示此人在该阵营出现过的自有装备种类。工具栏可重新选择玩家。
4. 在左上切换匪方与警方。可筛选「本场自有」，也可提前配置其他场次会用到的装备。武器旁的圆点标出该玩家在本阵营实际拥有过的装备。
5. 选择涂装后调整磨损、模板和印花。选中「近战与手套」中的刀，在右侧切换刀型。选中手套后在中间按类型筛选。
6. 点击 **导出 DEM**。程序重新解析导出内容，通过结构与字段校验后，把回放和同名 JSON 写入 EXE 旁的 `replays` 目录。完成后可复制 `playdemo` 命令。

**只改某一把枪**　先在配置库选择「全部保留」，再切到目标阵营并点选那把枪的涂装。仅装备原主和当前持有者都匹配时，编辑器才替换武器。捡来的队友或对手武器保持原样。无法确认原主时跳过。手套按玩家角色归属处理。导出一次会处理双方的有效配置。

## 配置与预览

- **Ctrl + S** 保存一份包括两边装备的命名方案。**Ctrl + Z** 撤销最近一次装备修改。右下方按钮只复制当前装备，配置库可以整套复制。
- 主题、收藏、草稿、已命名方案和最近选择的玩家 ID 会保存到 `profiles/studio.json`。迁移到其他电脑时可带上 `profiles` 目录。分享搭配只需从配置库导出单个 JSON。
- 支持从配置库导入新版 JSON 和旧版数组配置。旧配置会应用到双方，缺失项目沿用原装备。可以直接导入以前在 `replays` 中生成的配套 JSON。
- 当前目录包含 35 种武器（含宙斯）、20 种刀型和 7 类共 89 款手套，合计 2,227 个涂装组合，另含 11,973 枚印花。该目录是随版本提供的本地快照。
- 枪械最多有五个印花位。默认保留原印花。添加印花后整把枪使用自定义列表，每个槽位可单独调整磨损和旋转角度。「清空」会移除全部印花，「恢复原样」会重新沿用回放里的印花。
- 中央展示本机库存静态图片。模板、磨损与印花不会实时叠加到预览图上。程序自动搜索 Steam 库，如未找到，可将环境变量 `CS2_GAME_DIR` 指向含 `pak01_dir.vpk` 的 `game\csgo` 目录再启动。
- 校验包含包头、实体顺序、长度表、快照结构和每个改写字段。游戏版本、回放协议和可用模型会变化，程序内通过校验仍需在对应版本的 CS2 中确认最终显示和拖动进度条后的播放效果。

## 开发与构建

在 Windows x64 上准备 Rust stable（MSVC）、Visual Studio C++ Build Tools 与 Windows SDK、Bun、Node.js 和 WebView2。使用 **Developer PowerShell for VS** 可直接加载 MSVC 和 SDK。首次构建需要联网下载依赖，版本由 `bun.lock` 和 `src-tauri/Cargo.lock` 固定。

在项目根目录运行下列 PowerShell 命令。正式构建会在根目录生成 `映彩.exe`。脚本优先复用本机 `.work` 中已有的工具链和缓存，首次克隆无需手动创建该目录。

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

默认测试使用生成的输入验证压缩包处理和错误分支。如果提供 `-Demo`，集成测试在内存中验证回放往返，不会覆盖传入文件。

Rust 版协议绑定的来源是 `src-tauri/crates/replay-core/proto/replay.proto`，已生成并入库
（`src-tauri/crates/replay-core/src/wire/generated.rs`）。普通构建只需 `prost`，不需要
`protoc`；修改 proto 后用 `REPLAY_CORE_REGEN_PROTO=1` 并设置 `PROTOC` 重新生成。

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

### 发布一个新版本

推送 `v` 开头的 Git 标签即可自动构建并创建 GitHub Release：

```powershell
git tag v1.0.0
git push origin v1.0.0
```

也可以在 GitHub 的 **Actions → Build and Release → Run workflow** 手动运行：填写 `tag` 会创建/更新该标签的 Release；留空则只构建并保留 workflow artifact，不发布。标签或手动填写的名称包含 `-`（如 `v1.0.0-beta.1`）时自动标记为预发布。

> 修改版本号时同步更新 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 与 `src-tauri/Cargo.lock` 后打标签；预发布版本建议使用 `v1.0.0-beta.1` 形式。
