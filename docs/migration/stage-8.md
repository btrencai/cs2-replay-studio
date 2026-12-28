# 阶段 8 · 完成切换（进行中）

## 已完成

- 删除 Go 源码与模块：`codec/`、`internal/`、`go.mod`、`go.sum`（26 个 .go 文件）。
- `.gitignore`：移除 Go 白名单条目（`!/*.go`、`!/go.mod`、`!/go.sum`、`!/internal/`、
  `!/codec/`）和 `src-tauri/binaries/`。
- `README.md`：构建要求去掉 Go 1.27；协议绑定说明改为 `replay-core/proto/replay.proto`
  （`REPLAY_CORE_REGEN_PROTO=1` + `PROTOC` 重新生成）；代码结构改为 `replay-core` 描述。
- `scripts/migration/demo_info.py`：默认 baseline 路径改到 `.work/baseline/source2.exe`
  （旧 Go 树已删，基线程序只剩本地副本）。
- `build.ps1`：无 Go 步骤；`cargo test --workspace`。
- 删掉本地遗留的 `src-tauri/binaries/source2.exe`。

## 验证

- `cargo test --workspace` 全绿；`build.ps1 -TestOnly` 通过；`build.ps1` 全量成功，
  产出 `回放换肤桌面版.exe` 13,721,088 字节（旧版 16,861,696）。
- 新 EXE 里搜不到 `source2`。
- `git status` 干净；`main` 未动；基线提交 `1305dab` 仍可恢复旧版。

## 待做（阶段 8 余项）

- [ ] 全新检出的干净环境验证（当前 `.work` 里有本地工具链/缓存的）
- [ ] `LICENSE-demoinfocs.md` / `assets/licenses.txt` 的归属说明按方案核对
- [ ] 清理 `Cargo.lock` 里的 go 相关（无）
- [ ] 回退说明：保留 base 版 EXE 与源码（`.work/baseline/`）
