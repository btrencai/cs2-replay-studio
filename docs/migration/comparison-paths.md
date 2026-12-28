# 阶段 0 · 两条对比路径

方案 §7 的“先建立可信的对照”。两条路径分开报告，不能让一条的结果掩盖另一条。

## 路径 A：核心层（底层 Edit 对照）

- 输入：同一份回放字节 + 玩家 SteamId + **同一组 `Edit`**（不经过 `Plan::prepare`）。
- Go 侧：旧 codec 的编辑请求 JSON，经 stdin/stdout 管道。
- Rust 侧：`ReplaySession::render(player, edits)`。
- 目的：隔离编解码与写入实现本身的差异。
- 已有 30 个用例属于这条路径的基线（3 场 `de_dust2`，补丁 14201 / 14202）。

## 路径 B：桌面层（v3 配置 → Plan::prepare → 核心）

- 输入：同一份合法 v3 配置 + 同一玩家。
- Go 侧：旧 `Plan::prepare` → 旧 Edit JSON → 旧 codec。
- Rust 侧：`Plan::prepare` → `Edit[]` → `ReplaySession::render`。
- 目的：检查桌面端最终送给核心的项目，分别报告 **配置过滤差异、归属判断差异、编码差异**。

## 对比级别（方案 §7）

| 级别 | 对比内容 | 判定 |
| --- | --- | --- |
| 1 文件 | 长度、SHA-256、首个不同字节 | 相同最强；不同进入下一层 |
| 2 帧和消息 | 解压后命令、tick、消息顺序、原始字段、未知字段、未改区间 | 只允许已解释的压缩/编码差异及相关长度、偏移变化 |
| 3 实体和字段 | 头序列、长度表、字段路径、目标值、非目标值、归属切换 | 未解释差异阻止切换 |
| 4 CS2 播放 | 加载、播放、快进、倒退、切视角、换边、结算 | 匹配版本客户端实测记录 |

## 对比报告字段（草案，schema `migration-compare-v1`）

```json
{
  "schema": "migration-compare-v1",
  "case_id": "c001",
  "path": "core",
  "go": {"ok": true, "bytes": 123, "sha256": "…"},
  "rust": {"ok": true, "bytes": 123, "sha256": "…"},
  "same": false,
  "first_diff": {
    "level": 1,
    "offset": 4096,
    "go_hex": "1f8b…",
    "rust_hex": "1f8c…",
    "frame": null,
    "tick": null,
    "message": null,
    "entity": null,
    "field_path": null
  }
}
```

首个差异必须能定位到下列任一层级的最细可用位置：
`offset` → `frame index` → `tick / message` → `entity index / command / sequence` → `field path`。

## 样本清单（`cases.local.json`，不进版本库）

字段草案见 [`scripts/migration/case_manifest.example.json`](../../scripts/migration/case_manifest.example.json)：
`id`（匿名编号）、`source_sha256`、`map`、`patch`、`player`（玩家代号）、
`config`（合法 v3，双方配置）、`expected`（期望结果）。原玩家信息和路径只留在本机。

## 稳定性（阶段 0 通过条件）

同一输入、同一路径重跑 ≥2 次，输出摘要一致；不一致时用 `scripts/migration/diff_files.py`
给出首个不同字节并在报告中说明原因。
