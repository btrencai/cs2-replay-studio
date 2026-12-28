# 阶段 3 · 恢复实体状态（进行中）

## 已完成（schema 层第一块）

- `schema/field_type.rs`：Go `field_type.go` 的正则解析还原（`baseType`、
  泛型 `CUtlVector<...>`、`*` 指针、`[N]` 数组 count、`MAX_ITEM_STOCKS` 等）。
  `POINTER_TYPES` 列表同 Go `parser.go`。
- `schema/quantized.rs`：`quantizedfloat.go` 的完整移植（flags 校验、roundup/rounddown、
  encode zero、整数编码、乘数表、quantize、decode）。
- 测试：`tests/quantized.rs` 3 个 + `field_type` 单元测试 1 个，通过。

## 已完成（entity 层第一块）

- `entity/huffman.rs`：Go `huffman.go` 的移植。40 个 op 权重表 → 建树（等权时
  value 大的优先，与 Go container/heap 的 Less 一致）→ 前序压平为 `HuffNode` →
  10 位 peek LUT（`FPHUFF_LEAF_MARKER|~op` / consumed）。
- `entity/field_path.rs`：Go `field_path.go` 的 40 个字段路径操作全部移植
  （`apply(op, r, fp)`），`read_field_paths` 用 peek LUT + per-bit walk 解码，
  `FieldPath` 含 `path: [i32;7]`、`last`、`done`。
- 测试：`tests/huffman_path.rs` 2 个（40 叶、LUT 全填充），通过。

## 待做（阶段 3 主体）

- [ ] `schema/field.rs`：`field` 模型、polyTypes、polySerializerID、`setModel` 分支
- [ ] `schema/serializer.rs`：`serializer`、fieldIndexes、字段名冲突消歧 (`resolveFieldNameCollisions`)
- [ ] `schema/parser.rs`：`Parser::ParsePacket`（CSVCMsg_FlattenedSerializer → 模型）
- [ ] `schema/decoder.rs`：`field_decoder.go` 的全部 decoder 工厂（float/vector/qangle/...）
- [ ] `entity/`：`field_path`（40 op 码表）、`huffman`（建树+ peek LUT）、
      `field_state`、`entity`（读字段、collection 更新）、`budget`、`updates`（OnPacketEntities）
- [ ] 与 Go 的逐包对照（先只读、不写）
