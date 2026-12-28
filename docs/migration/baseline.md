# 阶段 0 · 基线冻结记录

状态：已建立，待补齐本地构建与样本记录（2026-12-28）。

## 冻结版本

| 项 | 值 |
| --- | --- |
| 仓库 | https://github.com/btrencai/cs2-replay-studio.git |
| 基线提交 | `1305dab38b6bef7247ebd3dd4ea36f61e8356468` |
| 树对象 | `979b1022127f3df964878197c4f4ed14b0e27425` |
| 提交时间 | 2026-12-28T10:20:31+08:00 |
| 提交标题 | Initial release of CS2 Replay Studio for Windows |
| 迁移分支 | `rust-migration`（从基线提交新建） |
| 已跟踪文件数 | 67 |

基线提交不可变；迁移期间 `main` 不动，所有改动只进入 `rust-migration`。

## 源码度量（`scripts/migration/check_baseline.py` 可复核）

| 项 | 值 |
| --- | ---: |
| `*.go` 文件 | 26 |
| Go 总行数（含生成文件） | 6,502 |
| 去掉 `replay.pb.go` 后 | 5,010 行 / 25 文件 |
| 再去掉 `_test.go` 后 | 4,924 行 / 23 文件 |
| 前端测试 | 6（`frontend/model.test.js`） |
| Rust `#[test]` | 6 |
| Go `func Test...` | 2 |
| Tauri 命令 | 7 |

- Rust 测试：`local_inventory`、`model_ids`、`plan_uses_actual_side_and_original_inventory`、`reject_malformed_loadouts`、`raw_bzip_and_zip_use_the_same_data`、`real_replay_round_trip`（`#[ignore]`，需 `REPLAY_STUDIO_DEMO`）。
- Go 测试：`TestReplaceStickerAttributes`、`TestEntityReentry`。
- Tauri 命令：`bootstrap`、`save_settings`、`share_plan`、`open_folder`、`load_plan`、`import_match`、`export_match`。

## 本机工具链快照（2026-12-28）

初始状态：rustc 1.100.1、cargo 1.100.1、node v24.15.0、git 2.54.0.windows.1、
PowerShell 7.7.1、Windows 10.0.26100；go 与 bun 未安装，`.work` 不存在。

随后在 git 忽略的 `.work` 中本地引导（未改系统 PATH）：

- Go 1.27.5 官方 windows-amd64.zip（sha256 `d32fac0b088b92c35df5c230fd5e8a71f3b68c5196c5c53dd349cbcb989e1847`）→ `.work\go`
- Bun 1.5.0 → `.work\bun\package\bin\bun.exe`
- MSVC 14.44.35207 / Windows SDK 10.0.26100.0 目录联接 → `.work\win-build`

`build.ps1 -TestOnly` 全绿：前端 6 pass / 0 fail，Go `internal/sendtables` ok，
Rust 5 passed / 0 failed / 1 ignored（`real_replay_round_trip`）。

## 冻结的本机产物

记录：`.work\baseline\baseline-artifacts.local.json`（不进版本库）。

| 产物 | 大小 | SHA-256 |
| --- | ---: | --- |
| `src-tauri/binaries/source2.exe` | 5,207,552 | `a5d871cbfe5f0807fefab6af83a53cd411b8b507a1ff9658ac02d953c56c95f8` |
| `回放换肤桌面版.exe` | 16,861,696 | `bc42b381995a7983f6b5eeed78da3e06946e3db8f3873ba14f46a8d7076b8810` |

副本保存在 `.work\baseline\source2.exe`、`.work\baseline\replay-studio-baseline.exe`。

## 待补清单（阶段 0 通过条件）

- [x] 在独立目录构建 `1305dab` 的 `source2.exe`，记录 SHA-256（写入不进版本库的 `baseline-artifacts.local.json`）
- [x] 记录旧版 `回放换肤桌面版.exe` 与版本信息、SHA-256
- [ ] 建立匿名样本清单（`cases.local.json`，不进版本库）：编号、源文件 SHA-256、地图、补丁、玩家代号、双方配置、期望结果
- [ ] 两条对比路径跑通：核心层同一组 Edit；桌面层 v3 配置 → Plan::prepare → Session::render
- [ ] 同一输入重跑稳定，能给出首个差异位置

## 本地样本盘点（2026-12-28）

全盘（`C:\Users\admin` 与 `D:\`）只找到 6 个 demo：全部 `de_mirage`、补丁 14201、1 名玩家，
与方案所述 `de_dust2` / 3 场 / 30 人基线不是同一批。它们只能作扩展样本候选（非沙二地图），
**不能当作基线**。3 场 30 人的原始基线回放待提供。

## 隐私约定

真实玩家名、Steam ID、回放文件路径和正文留在本机，不进入仓库。仓库内只出现匿名编号和 SHA-256。
