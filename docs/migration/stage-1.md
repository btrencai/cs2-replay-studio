# 阶段 1 · 建立 Rust 库（进行中）

## 已完成

- `src-tauri/Cargo.toml` 增加 `[workspace] members = ["crates/replay-core"]`，
  桌面包通过 `replay-core = { path = "crates/replay-core" }` 依赖核心库。
  `resolver = "3"`。`.gitignore` 已允许 `src-tauri/`，新 crate 可正常跟踪。
- 新 crate `src-tauri/crates/replay-core/`（`replay-core 0.1.0`，edition 2021）：
  依赖 `prost 0.14`、`snap 1.1`、`sha2 0.10`（阶段 2 起使用）。
- 骨架模块：`lib.rs`、`error.rs`、`limits.rs`、`types.rs`、`session.rs`、`wire/mod.rs`。
  - `Stage` / `ReplayError`（可恢复错误 + tick/packet/entity/field 定位）
  - `SteamId(u64)`、`Player`、`ReplayInfo`、`Progress`、`TEAM_T/TEAM_CT/KNIFE_SLOT/GLOVES_SLOT`
  - 限制常量（阶段 7 的预算值）：`MAX_INPUT` 768 MiB、`MAX_SNAPPY_FRAME` 96 MiB、
    `MAX_OUTPUT` 900 MiB、`MAX_FIELD_INDEX` 1<<16、`MAX_ATTRIBUTE_ITEMS` 256、
    `MAX_POLYMORPHIC_FIELDS` 64、`MAX_POLYMORPHIC_SLOTS` 4096
  - `wire::BitReader`（LSB 先行 read_bits）
  - `ReplaySession::open` 目前只校验 PBDEMS2 头并返回"阶段 2 实现"的错误
- 测试：`crates/replay-core/tests/skeleton.rs` 3 个，通过。
- 桌面 crate 仍可编译：`cargo check -p replay-studio` 通过
  （出现 `unused dependency replay-core` 警告，阶段 7 接入后消失）。

## 未完成（阶段 1 余项）

- [ ] 协议生成流程：把 `internal/msg/replay.proto` 迁到 `crates/replay-core/proto/`，
      用 `prost-build` + 固定 `protoc` 生成 `wire/generated.rs` 并入库；
      普通构建只依赖 `prost`。
- [ ] `Edit` / `Selection` / `StickerPolicy` 及 `ReplaySession::render` 签名。
- [ ] 进度接口在所有阶段的统一约定。
- [ ] `cargo fmt --all -- --check` 与 `cargo clippy --workspace --locked` 收尾。
