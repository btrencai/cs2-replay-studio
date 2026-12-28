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

## 本机实测

- `verify_demo(original)` 通过：frames=6209 packets=6175 lengths=24336 headers=24514
  entities=24514 full=2 end_tick=6173。
- written 输出 `verify_demo` 的 shape 与原文件相等（digest 相同）。
- 贴纸：`2,7,707,417,0.008,1|4,4963,0.1,-36` 与 `…|`（Clear）均与 Go 导出一致
  （1,441,808 / 1,441,698 字节）。
- `ReplaySession::open`+`render` 冒烟通过：输出 1,441,698 字节。

## 待做（阶段 6 余项）

- [ ] `auditChanges` 等价物：逐项回读修改值（现在只做 inspect 复核 + 形状比对）
- [ ] 双向对比（Go 读 Rust 产物 / Rust 读 Go 产物）自动化
- [ ] 实机 CS2 播放/跳转验收（需游戏，无法在此环境）
- [ ] 连续导出 A/B/A 稳定性（第一次与第三次 A 相同）
