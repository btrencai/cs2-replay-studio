# 阶段 7 · 接入桌面（已交付）

## 已完成

- `src-tauri/src/codec.rs`：彻底重写为进程内 `replay_core::ReplaySession` 包装。
  删除了 `include_bytes!("../binaries/source2.exe")`、`unpack`、`Child`/管道/子进程。
  `Session::open(bytes, file, progress)` / `Session::render(&self, player, changes: Vec<replay_core::Edit>, progress)`。
  仍保留 `codec::Player` / `codec::Info` 的 JSON 形状（serde 与前端契约）。
- `src-tauri/src/plan.rs`：`Plan::prepare` 返回 `Vec<replay_core::Edit>`（强类型），
  `Selection`/`StickerPolicy::{Keep,Clear,Replace}` 直接构造；不再经过 JSON Value。
- `src-tauri/src/main.rs`：`import_match` 调 `Session::open(input, filename, ...)`；
  `export_match` 的 `session.render(&player, changes, ...)` 不变。七个命令名/参数不变。
- `src-tauri/build.rs`：删除 `binaries/source2.exe` 的 rerun-if-changed。
- `build.ps1`：删除 go 环境设置、工具探测、`go test`、`go build`；rust 测试改为
  `--workspace`。
- `src-tauri/Cargo.toml`：删掉不再使用的 `sha2` 依赖；删掉 stage 1 的
  `lints.cargo unused_dependencies = allow`（现在所有依赖都在用）。
  replay-core Cargo.toml 也删掉同样的 lints 项。
- `src-tauri/src/tests.rs`：两个 plan 测试改为断言强类型 `Edit`；`real_replay_round_trip`
  改用新 Session 签名。

## 验证

- `cargo test --workspace` 全绿（replay-core 70+ 用例 + 桌面 5 pass / 1 ignored）。
- `build.ps1 -TestOnly` 通过（无 Go 步骤）；`build.ps1` 全量构建成功，生成
  `回放换肤桌面版.exe`（13,721,088 字节，sha256 0f734ae4…，比旧版 16.86MB 小 —— 未嵌入 source2.exe）。
- 新 EXE 内不含 `source2` 字符串。
- 带 `REPLAY_STUDIO_DEMO` 的 `real_replay_round_trip` 通过。
