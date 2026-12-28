# 阶段 2 · 读写 DEM 容器（进行中）

## 已完成（只读部分）

- `wire/bits.rs`：Go `reader` 的位读状态机移植（LSB 先行、`bitCount` 缓冲、
  peek/skip、`readBits`、`readVarUint32/Int32/Uint64`、`readBoolean`、`readUBitVar`、
  `readUBitVarFP`、`readString`、`readCoord`、`readAngle`、`readNormal`、`read3BitNormal`）；
  `bitsOut` 移植为 `Writer`（put/span/uvar）。
- `wire/protobuf.rs`：原始 wire 级 `get_pb` / `set_pb`（只替换目标 bytes 字段，
  保留未知字段与重复顺序）、`consume_varint/tag/bytes`、`read_varint`（Go `vi`）。
- `wire/snappy.rs`：`snap::raw` 解码（>96 MiB 拒绝）与编码。
- `demo/frame.rs`：`parse_header`（PBDEMS2、16 字节头、info/index 偏移校验）、
  `scan`（逐帧扫：cmd/tick/size 变长整数、`cmd & 63` 类型、`cmd & 64` 解压、
  Header/Info/Index 偏移校验）、`round_trip`（**不改字段时逐字节一致**）。
- `demo/packet.rs`：消息流计数/枚举（`getPB(body,3)` 后 UBitVar 类型 + varuint32 大小）。
- 测试：`tests/wire_bits.rs` 10 个、`tests/container_scan.rs`（`#[ignore]`，
  需 `REPLAY_CORE_DEMO`）1 个。

## 本机实测（6 个 de_mirage / patch 14201 样本）

- `scan` 的 map/patch 与基线 `source2.exe` 的 `demo_info.py` 输出一致。
- `round_trip(&demo) == demo` 六个全部逐字节相同。
- 例：`ak47_test_01.dem` → frames=6209 packets=18775 info_pos=1441495 index_pos=1439420。

## 未完成（阶段 2 余项）

- [ ] 首次扫描收集 `instancebaseline`（CDemoStringTables 第 13 类）与主循环的对应关系。
- [ ] 消息级改写：`replaceSpans`/局部 protobuf 替换后的长度、偏移重算（属阶段 5 写入）。
- [ ] 与 Go 的帧级逐包对比工具（需阶段 3 的实体解析才能比到实体级）。
- [ ] `CDemoStringTables` / `CDemoClassInfo` 等读表函数。
