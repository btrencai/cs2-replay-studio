# 阶段 6 · 验证回放（进行中）

## 已完成

- `verify/layout.rs`：Go `verifyLayout` 的移植——只按实体头 + `serialized_entities`
  长度表推进游标，对照常规解码的 `FieldSpan` (begin/nbits/id)，生成每帧结构摘要；
  `header_digest` 汇总 sha256。
- `verify/run.rs`：`verify_demo(data) -> DemoShape`（重走帧流，每个 entity packet 跑
  `verify_layout`；shape 字段：end_tick/frames/full/entities/packets/lengths/headers/digest）。
- `ReplaySession::open`：现在真正解析（inspect_info + verify_demo），存 `shape`。
- `ReplaySession::render`：write_demo → inspect_info 复核 → `verify_demo` 形状比对
  → 通过才返回 `VerifiedDemo`。
- 贴纸端到端对比：`StickerPolicy::Replace`（单枚）与 `Clear` 两种都与 Go 一致。

## 本轮新增（round 6）

- `rewrite/apply.rs`：`apply_items` 现在接收 `packet`（Go `nPackets`）和 `assertions`，
  每次实际写入后 push 一条 `Assertion { packet, ent, changes }`（Go `review`）。
- `demo::WriteWalkResult` 增加 `assertions`；`write_demo` 返回它；`WalkCtx.packets`
  按 Go 的 `nPackets` 计数（checkSpans 时 +1）。
- `verify/changes.rs`：`verify_assertions(out, assertions)` —— Go `auditChanges` 的移植：
  从头再走一遍候选输出（全新 Schema/EntityStore），按相同 packet 计数，对照
  `Changes`：`F` 比 float32 位模式、属性列表字段比 `nvec`、其余比 `num`。全部消费完毕才算通过。
- `ReplaySession::render` 在 verify_demo 之后调用 `verify_assertions`。
- 新测试（均 `#[ignore]`，需 `REPLAY_CORE_DEMO`）：
  - `verify_changes.rs`：AK / 贴纸 / 手套+刀+AK 三组 —— 断言 2 / 2 / 6 条，audit 通过
  - `export_stability.rs`：A/B/A 稳定（第 1、3 次相同；B 与 A 不同；输入不变）
  - `bidirectional.rs`：Rust 读 Go 导出的 `inspect_info` 通过；Go `source2.exe` 读
    Rust 输出经 `demo_info.py` 也通过

## 本机实测

- `verify_demo(original)` 通过：frames=6209 packets=6175 lengths=24336 headers=24514
  entities=24514 full=2 end_tick=6173。
- written 输出 `verify_demo` 的 shape 与原文件相等（digest 相同）。
- 贴纸：`2,7,707,417,0.008,1|4,4963,0.1,-36` 与 `…|`（Clear）均与 Go 导出一致
  （1,441,808 / 1,441,698 字节）。
- `ReplaySession::open`+`render` 冒烟通过：输出 1,441,698 字节。
- auditChanges 逐项回读：AK→2 断言、贴纸→2、combo→6，全部通过。

## 待做（阶段 6 余项）

- [ ] 实机 CS2 播放/跳转验收（需游戏，无法在此环境）
- [ ] 30 人基线样本（本地不可得）
- [ ] 其他地图 / 掉落拾取样本
