# 阶段 4 · 复现装备归属（只读识别已通）

## 已完成

- `schema/path_name.rs`：Go `serializer.getFieldPathForName` + `field.getFieldPathForName`
  （点号切分回退、`atoi4` 数字段、variable table 的 `0007.field` 形态）。
- `entity/lookup.rs`：`read_prop` / `num`（i64，与 Go 的 int 同宽，SteamID 需要 64 位）/
  `nvec`；`num` 缺省 -1（同 Go）。
- `loadout/ownership.rs`：`resolve`（句柄→实体，低 14 位索引 + 序列低 10 位比对）、
  `who`、`pawn_owner`、`side`、`original`（XUID）、`is_knife`、`synthetic`。
- `loadout/observe.rs`：Go `observe`（玩家库存 own、玩家名 `m_iszPlayerName`）、
  `watch`（含 create 分支）、`watched_class`、`get_name_for_field_path`；
  `ObserveState::players()` 排序规则同 Go（小写名，再 id）。
- `entity/state.rs`：`on_packet_entities` 增加 `ObserveHook` 回调（每条 field block
  上报 entity/created/paths，walk 端再 `watch` → `observe`）。
- `demo/walk.rs`：`inspect`、`inspect_info`（返回 `ReplayInfo{key,map,patch,players}`）。

## 本机实测（6 个样本，与 Go 基线 `source2.exe` 完全一致）

| 文件 | players | own2 | own3 |
| --- | --- | --- | --- |
| ak47_test_01/02/03 | 76561199094755545 renca1 | [4,7,59,5030] | [] |
| M4_test_01 | 76561199094755545 renca1 | [4,16,515,5030] | [7,61,515,5030] |
| M4_test_02/03 | 76561199094755545 renca1 | [4,16,515,5030] | [] |

key/map/patch 也与 Go 一致（de_mirage / 14201 / sha256）。

## 待做（阶段 4 余项 / 之后）

- [ ] 掉落和拾取（`loose`/`drops` 已在 observe 里按 Go 逻辑收集，尚未验证）
- [ ] 确认 `observe` 在 full snapshot 情况下的行为（`kind==13` 已绕过 loose）
- [ ] 与 Go 的逐包对照（阶段 4 已能完成 info 级对照，逐包仍需 trace）
