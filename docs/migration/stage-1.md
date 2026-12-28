# 阶段 1 · 建立 Rust 库（进行中）

## 已完成

- `src-tauri/Cargo.toml` 增加 `[workspace] members = ["crates/replay-core"]`，
  桌面包通过 `replay-core = { path = "crates/replay-core" }` 依赖核心库。
  `resolver = "3"`。`.gitignore` 已允许 `src-tauri/`，新 crate 可正常跟踪。
- 新 crate `src-tauri/crates/replay-core/`（`replay-core 0.1.0`，edition 2021）：
  依赖 `prost 0.14`、`snap 1.1`、`sha2 0.10`；`build-dependencies` 有 `prost-build 0.14`。
- 骨架模块：`lib.rs`、`error.rs`、`limits.rs`、`types.rs`、`session.rs`、`wire/mod.rs`。
  - `Stage` / `ReplayError`（可恢复错误 + tick/packet/entity/field 定位）
  - `SteamId(u64)`、`Player`、`ReplayInfo`、`Progress`、`TEAM_T/TEAM_CT/KNIFE_SLOT/GLOVES_SLOT`
  - `Edit { team, item, selection }`、`Selection`、`Sticker`、`StickerPolicy`（Keep/Clear/Replace）
  - 限制常量：`MAX_INPUT` 768 MiB、`MAX_SNAPPY_FRAME` 96 MiB、`MAX_OUTPUT` 900 MiB、
    `MAX_FIELD_INDEX` 1<<16、`MAX_ATTRIBUTE_ITEMS` 256、`MAX_POLYMORPHIC_FIELDS` 64、
    `MAX_POLYMORPHIC_SLOTS` 4096
  - `wire::BitReader`（LSB 先行 read_bits）
  - `ReplaySession::open` 目前只校验 PBDEMS2 头并返回“阶段 2 实现”的错误；
    `render(player: SteamId, edits: &[Edit], progress) -> Result<VerifiedDemo>` 为阶段 5 占位
- 协议生成流程（阶段 1 交付）：
  - `internal/msg/replay.proto` 原文复制到 `crates/replay-core/proto/replay.proto`
    （含 `option go_package`，按方案在 Go 退场时再移除）。
  - `build.rs` 默认不做事：普通构建只编译已入库的 `src/wire/generated.rs`，不需要 protoc。
  - 重新生成：`REPLAY_CORE_REGEN_PROTO=1 PROTOC=<protoc> cargo check -p replay-core`，
    使用 protoc 37.1、prost-build 0.14.6；生成后自动 rustfmt，重跑字节稳定。
  - `src/wire/generated.rs` 记录 22 个 pub 类型（含嵌套）。
- 测试：`crates/replay-core/tests/skeleton.rs` 4 个，通过。
- `cargo fmt`（仅 replay-core）与 `cargo clippy --workspace --locked` 通过
  （基线 `inventory.rs` 有 1 个既有 clippy 警告，未动）。
- 桌面 crate 仍可编译：`cargo check -p replay-studio` 通过。
  核心与桌面两个 manifest 加了 `[lints.cargo] unused_dependencies = "allow"`：
  阶段 1 的依赖是提前声明（阶段 2 起使用 / 阶段 7 接入），先压掉警告。

## 未完成（阶段 1 余项）

- [ ] 进度接口在所有阶段的统一约定（label 词汇、阶段划分）。
- [ ] 用 `cargo fmt --all -- --check` 收尾：基线 `src-tauri/src/plan.rs` 本身不是 fmt-clean，
      阶段 2 改到该文件时一并格式化（不要带无关改动）。
