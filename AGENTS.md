# AGENTS.md

本文件是本仓库对所有 AI 编码 / 版本管理 Agent 的统一工作规则。请优先遵循本文件，并遵循现有技术栈与代码风格（React + TypeScript + Vite + Bun，Tauri 2 + Rust workspace，Windows NSIS 安装包）。

优先级从高到低：

1. 保护现有代码、用户文件与数据。
2. 保证功能正确，并用真实测试与构建结果验证。
3. 保证开发过程可追溯、可恢复。
4. 保持流程轻量极简，不为管理流程而管理。

## 1. 开始任务前的检查

- 确认所在仓库与远程：`origin` 应为 `https://github.com/btrencai/cs2-replay-studio.git`。
- 先运行只读检查：`git status -sb`、`git branch -vv`、`git fetch --prune origin`、`git log -1 --oneline`。
- 本地 `main` 落后远程时，用 `git pull --ff-only origin main` 安全快进。
- 发现工作区存在**非自己产生的未提交改动**或分支异常分叉时，不要覆盖、暂存、合并或重置；先向用户说明情况。

## 2. 分支管理：极简主干开发

- **只维护一个长期分支 `main`**，保持 `main` 随时可编译、可运行。不建 `develop` 或 `release` 分支，不建永久版本分支，也不保留多余的 `autorelease` 分支。
- **日常小改**（文案、样式、文档、小修复、单人快速迭代）：允许直接在 `main` 上开发、测试并提交。
- **较大改动**（新功能、核心回放解析/写入逻辑、较大重构）：从最新 `main` 拉临时分支，合并回 `main` 后及时删除临时分支：
  - `feat/<kebab-case>`：新功能
  - `fix/<kebab-case>`：问题修复
  - `refactor/<kebab-case>`：重构
  - `docs/<kebab-case>`：文档
  - `experiment/<kebab-case>`：实验方案
- 一个临时分支只处理一个独立任务，合并完成后顺手清理本地和远程临时分支（未经用户确认，不删除用户正在使用的分支）。
- 本地与远程分支应尽量保持一致，不遗留无用的本地分支或过期远程跟踪引用（可执行 `git fetch --prune`）。

## 3. 提交规范（Conventional Commits）

- 格式：`type(scope): description`（`scope` 可省略）。
- **提交说明用英文**，跟随仓库已有提交风格（例如 `fix(ui): preserve draft state`、`ci(release): switch to tag-triggered release workflow`）。
- 常用类型：`feat`、`fix`、`perf`、`refactor`、`docs`、`test`、`build`、`ci`、`chore`、`revert`。
- 每次提交范围逻辑完整、单一明确；禁止用 `update`、`final` 等模糊描述。
- **精确暂存文件**（`git add -- <具体文件>`），不盲目 `git add .`。提交前检查 `git status` 与 `git diff`。
- 不提交密钥、个人数据、回放文件、本地配置库、缓存或构建产物（`.work/`、`target/`、安装包等）。
- 普通提交**不修改正式版本号、不创建 Tag、不发 Release**。

## 4. 版本号与发版（语义化 Tag 触发自动化）

### 规则

- 采用 SemVer，Tag 格式为 `v主版本.次版本.修订号`（如 `v0.1.1`）。
- 判断版本号看**上一发布 Tag 至候选提交的累计改动**，而不是只看最后一个提交：
  - `fix` / 向下兼容的修复 → 递增 Patch（`v0.1.0` → `v0.1.1`）
  - `feat` / 向下兼容的新功能 → 递增 Minor（`v0.1.1` → `v0.2.0`）
  - 破坏性变更（`BREAKING CHANGE`）→ 递增 Major（`v0.2.0` → `v1.0.0`）
  - `0.x.x` 阶段为项目早期非正式开发阶段；预发布测试版使用后缀，如 `v0.2.0-alpha.1`、`v0.2.0-beta.1`、`v0.2.0-rc.1`。
- **版本号来源是 Git Tag**：发版时 CI（`.github/workflows/release.yml`）会自动从 Tag 提取 `X.Y.Z`（去掉开头的 `v` 和 `-` 后的后缀）注入四处版本文件：
  `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`。
  因此发版前**不需要手动改版本文件**。若日常手动修改了版本号，必须保证这 4 处完全一致，否则 `frontend/version.test.js` 的版本一致性断言会失败。
- 如仓库使用 `CHANGELOG.md` 手动补充说明，内容应面向用户（新功能、修复、兼容性变化、已知问题），版本标题与实际 Tag 对应，不必给普通提交生成日志。GitHub Release 正文由 Actions 通过 `generate_release_notes: true` 自动生成，分组规则见 `.github/release.yml`（注意：分组按 **PR label** 匹配，直推 `main` 的提交没有 label 时归入 Other Changes）。

### 发版权限与标准步骤

- **推 `main` 不会触发发版**，只会触发 `.github/workflows/ci.yml` 运行检查。
- **只有推送 `v*` 开头的 Tag 才会触发构建与 GitHub Release 发布。**
- 普通代码开发授权不等于发版授权：**只有用户明确提出发版并确认版本号时，Agent 才执行打 Tag 和推送 Tag。**
- 发版前确保：在已同步的 `main` 上、工作区干净、目标提交已推送到 `origin/main`、该 Tag 在本地与远程均不存在。

标准发版命令（3 步）：

```bash
# 0. 确认本地 main 与远程一致（工作区须干净）
git pull --ff-only origin main

# 1. 确保代码已提交并推送到 main
git push origin main

# 2. 打新版本标签（测试版例如 v0.2.0-beta.1）
git tag v0.1.1

# 3. 推送标签，自动触发 GitHub Actions 构建并发布
git push origin v0.1.1
```

### 发布结果与自更新约定

- Tag 名含 `-`（如 `v0.2.0-beta.1`）时，Release 自动标记为 **Pre-release** 且不设为 Latest。
- Tag 名不含 `-` 时发布为正式版并设为 Latest。
- **应用内自更新只推送正式版**（查询 `releases/latest` 且忽略 `draft`/`prerelease`），Pre-release 不会被推送给普通用户。

## 5. 本项目的硬性技术与安全约束（修改构建/更新/版本时必读）

1. **自更新资产约定不可破坏**：
   - Release 必须包含名为 **`CS2ReplayStudio-Setup.exe`** 的安装包和 **`SHA256SUMS.txt`** 哈希清单。缺少 `SHA256SUMS.txt` 时客户端拒绝自动安装。
   - 客户端下载域名校验仅允许官方仓库 Release 资产地址，不要改动为外部链接或随意改名。
2. **客户端当前版本取自 `Cargo.toml` 编译版本**：代码中用 `env!("CARGO_PKG_VERSION")` 与远端正式版 Tag 比较；Tag 与包内版本不一致会导致无限提示更新或永不提示更新（CI 已通过注入保证一致）。
3. **版本一致性测试**：`frontend/version.test.js` 断言 `tauri.conf.json`、`Cargo.toml` 版本与 `package.json` 的 `version` 相等；若 CI 设置了 `RELEASE_TAG`，Tag 去掉 `v` 和 `-` 后缀后的部分必须等于 `package.json` 版本（所以测试版 Tag 如 `v0.2.0-beta.1` 在构建时注入的版本号也是 `0.2.0`）。
4. **回放数据安全红线**：编辑器只读原始 `.dem` 回放，从不修改原文件或 CS2 游戏目录；换肤导出写入新的 DEM 文件。任何代码改动都不得破坏这一承诺。

## 6. 测试与验证

每次提交、合并或汇报完成前，运行与改动范围匹配的真实检查，绝不伪造测试结果：

- **前端检查与测试**（安装依赖后 `bun install --frozen-lockfile`）：
  - `bun run check`（等价于 `tsc --noEmit`）
  - `bun run test`（等价于 `bun test frontend`）
  - 若本机环境 PATH 中没有 `bun`，有 `node_modules` 时可先运行 `node node_modules/typescript/bin/tsc --noEmit` 做类型检查，并明确说明 Bun 测试交由 CI 验证（`main` 的 CI 和 Tag 发版 CI 都会完整执行 Bun 测试）。
- **Rust 检查与测试**：
  - `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`
  - `cargo clippy --workspace --all-targets --locked --manifest-path src-tauri/Cargo.toml -- -D warnings`
  - `cargo test --locked --workspace --manifest-path src-tauri/Cargo.toml`（发版 CI 还会运行 `--release` 测试）
- 有失败的检查不得宣称“通过”。

## 7. 高风险操作红线

未经用户**专项、明确授权**，严禁执行以下操作：

- `git reset --hard`
- `git push --force` / `git push --force-with-lease`
- `git clean -fd`
- `git branch -D` 强制删除包含未合并提交的分支
- 删除、移动或覆盖**已推送/已发布的远程 Tag 或 Release**（包括 `git push origin :refs/tags/...`、`gh release delete`）
- 改写已发布提交历史、变更仓库权限或分支保护设置

已发布的 Tag 与 Release 资产视为不可变。正式版发现问题时，发布新的 PATCH 版本修复，不要覆盖旧版本。若确需回退已合并代码，优先使用 `git revert` 保持历史可追溯。

操作失败时先停止并如实报告当前状态与影响，不用进一步的破坏性命令盲目补救。

## 8. 任务结束汇报格式

完成后简洁汇报以下内容（以真实 Git 状态和日志为准）：

1. 当前分支与 Commit SHA，本地与远程是否一致。
2. 新增、修改或修复的内容与主要文件。
3. 实际执行的测试/构建及结果（通过、失败或未执行及原因）。
4. GitHub 状态：推送情况、PR、临时分支清理、Tag 与 Release（按实际发生情况填写）。
5. 已知问题、兼容性影响与必要的回退方法；如已发版，附版本号和 Release 链接。
