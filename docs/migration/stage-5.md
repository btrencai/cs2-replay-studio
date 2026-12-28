# 阶段 5 · 生成回放（写入路径已通，与 Go 基线逐字节一致）

## 已完成

- `entity/path_write.rs`：Go `paths_write.go` 的路径 Huffman 写编码（`op` 码、
  `write_sint`/`write_small`/`write_fpint`/`write_step`）。round-trip 测试 2 个。
- `rewrite/delta.rs`：`SpecVal`/`Changes`（Go `specVal`/`changes` map）、`write_val`、
  `replace`（按变化重排字段、删多余子项、区间复制、路径回读校验）。
- `rewrite/edits.rs`：`WriteState`（palette/me/changed_any/playing/awaiting_clear/hands）、
  `pawn_edit`（手套）、`weapon_edit`（枪/刀，含 drop 恢复分支）、`restore_item`、`reset_mesh`。
- `loadout/attributes.rs`：`read_attributes`、`decorate`（贴纸/印花）、`attributes`。
- `rewrite/end_match.rs`：`end_items`（`CCSUsrMsg_EndOfMatchAllPlayersData` 结算预览）。
- `rewrite/apply.rs`：`apply_items`（Go `applyItems`：逐 delta → replace → 更新 spans）。
- `entity/state.rs`：`read_fields_traced`（捕获 `vlog` 位区间）、
  `on_packet_entities_traced`（写模式的 trace + watch → WriteDelta）。
- `demo/write_walk.rs`：Go `walk(in,"write")` + `stream.packet` 的完整写路径
  （帧重构、`replaceSpans`、`setPB(body,3)`、snappy 重压缩、info/index 偏移修正）。

## 本机实测（与 Go `source2.exe` 导出逐字节一致）

| 样本 | 编辑 | 输出长度 |
| --- | --- | ---: |
| ak47_test_01/02/03 | Team2 Item7 kit707 seed417 wear.008 body1 | 与 Go 相同 |
| M4_test_01/02/03 | Team2 Item16 kit695 seed417 wear.01 body1 | 与 Go 相同 |
| ak47_test_01 组合 | gloves 5030 + knife 515 + AK 7 | 1,442,046 = Go |

6/6 单枪用例 + 1 组合（手套+刀+AK）逐字节相等。

## 待做（阶段 5 余项）

- [ ] 贴纸（`StickerPolicy::Replace/Clear`）的端到端对比测试（decorate 已移植，未验证）
- [ ] 换枪/掉落的 drop 恢复分支端到端验证
- [ ] go `walk(data,"layout")` 二次校验移植 → 阶段 6
- [ ] 与 Go 的 per-packet trace 对比
- [ ] Render / Session::render 封装（把 write_demo 接入 ReplaySession）
