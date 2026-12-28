# 阶段 3 · 恢复实体状态（进行中，只读解码已通）

## 已完成

- `schema/field_type.rs`：Go `field_type.go` 的正则解析还原（`baseType`、
  泛型 `CUtlVector<...>`、`*` 指针、`[N]` 数组 count、`MAX_ITEM_STOCKS` 等）。
  `POINTER_TYPES` 列表同 Go `parser.go`。
- `schema/quantized.rs`：`quantizedfloat.go` 的完整移植。
- `schema/decoder.rs`：`field_decoder.go` 的 decoder 工厂（float/vector/qangle/
  fixedWidth/fixed64/string/binaryBlock/ammo/component/…，PolyPtr 走特判）。
- `schema/model.rs`：`Field`/`Serializer`/`ServerClass`/`Schema` 用 arena 索引表示；
  `set_model` 五种 model；`type_factory_decoder`/`type_decoder` 完整表。
- `schema/parser.rs`：`parse_flattened_serializer`（CSVCMsg_FlattenedSerializer）；
  `on_server_info`/`on_demo_class_info`；`max_poly_id`；`resolve_field_name_collisions`。
- `entity/huffman.rs`（40 权重 → Huffman → 10-bit peek LUT）、
  `entity/field_path.rs`（40 op + `read_field_paths`）。
- `entity/field_state.rs`：`FieldState` 树 (`Slot` 枚举)、`set`/`get`/`ensure_collection`
  /`slots`。
- `entity/state.rs`：`Entity`/`EntityStore`、`get_decoder_and_collection`、
  `read_fields`、`read_creation`（含 instance baseline 解码）、
  `on_packet_entities`（15-field 头/命令 0/1/2/3、PVS bit）。
- `demo/walk.rs`：完整只读 walk（frame→send tables→class info→string tables→
  server info→packet entities）；`check_spans` 对照长度表。

## 本机实测（6 个 de_mirage 样本，全部通过）

```
ak47_test_01.dem frames=6209  packets=18775 entity_packets=6175 full_snapshots=2 spans=24336
ak47_test_02.dem frames=8243  packets=24806 entity_packets=8209 full_snapshots=3 spans=34153
ak47_test_03.dem frames=7343  packets=22208 entity_packets=7309 full_snapshots=2 spans=30702
M4_test_01.dem   frames=7626  packets=22995 entity_packets=7592 full_snapshots=2 spans=30994
M4_test_02.dem   frames=7605  packets=22999 entity_packets=7571 full_snapshots=2 spans=31845
M4_test_03.dem   frames=7464  packets=22698 entity_packets=7430 full_snapshots=2 spans=31508
```
schema: 278 serializers / 1630 fields / 1 poly field（m_pGameModeRules）。每个 packet 的
entity 长度表（`serialized_entities`）与 `read_fields` 实耗位长逐项一致（`check_spans`）。

## 待做（阶段 3 余项）

- [ ] entity budget（限制常量已定义，尚未接入 `spendSlots` 检查）
- [ ] `verifyLayout`（独立 layout 校验：第二次只走长度表遍历）→ 阶段 6
- [ ] 玩家/装备归属（阶段 4）：CCSPlayerController / CCSPlayerPawn 的 steamID、阵营、
      m_AttributeManager、原主（Own）、掉落拾取
- [ ] 与 Go 的逐包对照（需要 Go 侧逐包 trace；先只读、不写）
- [ ] `m_flSimulationTime` 等特殊 decoder 的语义已在 float factory 中处理 (simtime)
