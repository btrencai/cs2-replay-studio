# Rust 后端迁移工作记录

- 方案原文：[../rust-migration.md](../rust-migration.md)
- 当前阶段：**6 · 验证回放**（verifyLayout + ReplaySession::render 已通）
- 分支：`rust-migration`，基于 `1305dab38b6bef7247ebd3dd4ea36f61e8356468`

| 阶段 | 状态 |
| --- | --- |
| 0 冻结基线 | 已交付，样本清单等外部样本（[baseline.md](baseline.md)） |
| 1 建立 Rust 库 | 已交付（[stage-1.md](stage-1.md)） |
| 2 读写 DEM 容器 | 已交付只读扫描 + round-trip（[stage-2.md](stage-2.md)） |
| 3 恢复实体状态 | 已交付只读实体解码 + length table 核对（[stage-3.md](stage-3.md)） |
| 4 复现装备归属 | 已交付：inspect 玩家/own 与 Go 基线 6/6 一致（[stage-4.md](stage-4.md)） |
| 5 生成回放 | 已交付：write_demo 与 Go 导出逐字节一致（[stage-5.md](stage-5.md)） |
| 6 验证回放 | 进行中：verifyLayout/verify_demo + render 已验证（[stage-6.md](stage-6.md)） |
| 7 接入桌面 | 未开始 |
| 8 完成切换 | 未开始 |

## 本目录文件

| 文件 | 用途 |
| --- | --- |
| [baseline.md](baseline.md) | 冻结版本、源码度量、工具链快照与阶段 0 待补清单 |
| [comparison-paths.md](comparison-paths.md) | 两条对比路径及对比报告字段草案 |
| [stage-1.md](stage-1.md) | 阶段 1 进度：工作区、replay-core 骨架 |
| [stage-2.md](stage-2.md) | 阶段 2 进度：wire 原语、container 只读扫描与 round-trip |
| [stage-3.md](stage-3.md) | 阶段 3 进度：schema 类型解析、量化浮点 |
| [stage-4.md](stage-4.md) | 阶段 4 进度：inspect 玩家识别与 own 装备 |
| [stage-5.md](stage-5.md) | 阶段 5 进度：写入路径 write_demo 与 Go 基线一致 |
| [stage-6.md](stage-6.md) | 阶段 6 进度：verifyLayout / ReplaySession::render / 贴纸对比 |
| [`scripts/migration/`](../../scripts/migration/README.md) | 基线复核与文件对比工具 |
