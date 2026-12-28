# 导入分析 / 导出耗时排查

测试样本：`9221933720619191948_0.zip` 解压后的 `9221933720619191948_0.dem`
（126,209,664 字节，146,949 帧，10 名玩家）。Release 构建，同一台 Windows 主机。

## 结论：是代码问题（迁移后的重复整包遍历）

迁移后的 Rust 流程把原本同一次 walk 内的校验拆成了多次独立全量扫描：

- **导入 `ReplaySession::open`**：`inspect_info` 一次全量 walk（~17 s）后，又调用
  `verify_demo` 再全量 walk 一次（~27 s）→ 44.9 s。
- **导出 `ReplaySession::render`**：`write_demo`（~29 s）后依次
  `inspect_info`（~17.5 s，再开一遍）→ `verify_demo`（~26.5 s）→
  `verify_assertions`（~7.1 s）→ 80.3 s。

原来的 Go 版本 `Inspect` 只有 1 次 walk，`ExportReplay` 只有 write + layout
2 次 walk（`verifyLayout` 与 `auditChanges` 都在 layout walk 同一次里完成）。
迁移时把校验拆开了，所以不是机器慢，也不是用户文件大得快不了。

## 修复：把校验折进同一次 walk

- `on_packet_entities_with_end`：在现有实体解码返回里补出 `end_ent_bits`。
- `walk_inner`：每个实体包解码后立即调用 `verify_layout`，累加 `headers` 和
  `DemoShape` 的 digest（即 Go `verifyLayout` 同一趟）；`shape_from_stats`
  把 `WalkStats` 转成原来 `verify_demo` 的 `DemoShape`，与旧结果逐字段一致
  （已实测 `shape_equal=true`）。
- `inspect_info_audited`：同一次 walk 里按 packet 计数调用抽出的
  `audit_packet`，完成原 `verify_assertions` 的逐字段回读校验。
- `session.rs`：`open` 不再调用 `verify_demo`，改用 inspect walk 的
  `shape_from_stats`；`render` 用 `inspect_info_audited` 一次完成
  重开 + 形状比对 + 断言回读，删除后两趟 `verify_demo` / `verify_assertions`。

## 实测（同一份 126 MB 示例，release）

| 操作 | 优化前 | 优化后 | 降幅 |
| --- | ---: | ---: | ---: |
| 导入分析 `ReplaySession::open` | 44.9 s | 15.4 s | -66% |
| 导出 `ReplaySession::render` | 80.3 s | 44.6 s | -44% |

明细（优化后）：`open` = 一次融合 inspect walk；`render` = `write_demo`
27.7 s + 一次融合 `inspect_info_audited` ~16.8 s。`write_demo` 现在是最大项，
如需继续加速可再查其 traced 解码分配。

验证：`cargo test --workspace` 全过；在示例 demo 上 `session_smoke`、
`verify_changes` 的 ignored 用例全过，`inspect_skins` 读到 10 名玩家共 54 条
本场皮肤（`WornSkin { kit, seed, wear, stickers }`）。
