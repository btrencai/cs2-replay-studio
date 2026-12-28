# 最终验收清单对照（截至 round 6）

方案 §7「最终验收清单」逐项状态。工作区与样本有限，标注未实测项。

| 验收项 | 状态 | 证据 |
| --- | --- | --- |
| 3 场 30 人底层对照，核心与桌面端结果分列 | **未做** | 本地只有 6 个 de_mirage、1 名玩家的样本（非基线）；30 人样本不可得 |
| 原主/持有者/阵营/掉落恢复/武器/刀/手套/印花/结算 验证 | 部分 | 单枪/刀/手套/贴纸 Replace+Clear 与 Go 导出逐字节一致；own 库存与 Go 一致；掉落恢复与结算预览(375)无样本验证 |
| 损坏输入/导出失败/重复导入不破坏会话 | 部分 | error_paths 测试：乱码/截断 → Err 不 panic；未知玩家 render 失败后会话仍可用（同输出）；未做损坏 DEM 全路径随机测试 |
| 真实 CS2 客户端加载/播放/跨快照跳转 | **未做** | 无游戏环境 |
| 无 Go、无 .work 的干净 Windows 环境构建 | 部分 | 干净 clone 的 replay-core 测试通过；本地无 go 的 `build.ps1 -TestOnly` 与全量构建通过（.work 有本地缓存） |
| 最终 EXE 无旧缓存导入导出成功，未释放/运行 Go codec | 部分 | 新 EXE 13,721,088 字节，不含 source2；`build.ps1` 成功。未做 GUI 级导入导出 |
| 无 Go 源文件/模块/生成指令/构建步骤 | 是 | git ls-files *.go = 0；build.ps1/README/.gitignore 已清理 |

## 已验证的关键等价（本机 6 个 de_mirage 样本）

- inspect（key/map/patch/players/own）== Go `source2.exe` 输出，6/6
- write_demo 输出 == Go 导出字节，6/6（单枪）+ 1 组合（手套+刀+AK）+ 贴纸 Replace/Clear
- verify_demo(original) 通过；written 的 shape == original
- auditChanges 回读（2/2/6 断言）通过
- A/B/A 稳定；双向读回（Rust 读 Go 导出，Go 读 Rust 导出）
- `cargo test --workspace` 全绿；`build.ps1 -TestOnly` 与 `build.ps1` 通过
