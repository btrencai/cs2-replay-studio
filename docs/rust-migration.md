# CS2 Replay Studio 后端全量迁移到 Rust 的实施方案

基于 [公开仓库的 1305dab 提交](https://github.com/btrencai/cs2-replay-studio/tree/1305dab38b6bef7247ebd3dd4ea36f61e8356468) 编写。本文描述待实施的工作，所有新增模块、命令和目标均为设计。现有发布版继续可用。

## 1　实施结论

**把 Source 2 回放读写做成独立的 Rust 库 `replay-core`，由现有 Tauri 程序直接调用。** 保留 React、TypeScript、Vite、Bun、Tauri 2、当前界面和配置格式。迁移期间用已验证的 Go 版作对照。Rust 版先通过只读识别，再通过写入、回读和游戏内播放，最后移除 Go 构建与运行依赖。

完成时，用户仍然双击 `回放换肤桌面版.exe`，选择回放、玩家和搭配，导出新的 DEM 与同名 JSON。客户端无需释放或启动 `source2.exe`。首次克隆也能在没有 Go 的 Windows x64 环境里构建。GitHub 语言占比自然随源码变化，验收依据是程序行为与构建依赖。

这次不调整界面布局、主题、武器目录或配置版本，不引入 HTTP 后端、数据库或云服务。编辑仍然只作用于本地离线回放。对未支持的版本或结构维持明确报错，不扩大支持范围。

### 当前规模和容易低估的工作

- 基线有 26 个 Go 文件。去掉生成的 `replay.pb.go` 后共 5,010 行，包含两个测试文件。去掉测试后是 4,924 行，按 Git 文件的物理行计算。
- [codec/main.go](https://github.com/btrencai/cs2-replay-studio/blob/1305dab38b6bef7247ebd3dd4ea36f61e8356468/codec/main.go) 负责管道协议。真正要迁移的是 [internal/sendtables](https://github.com/btrencai/cs2-replay-studio/tree/1305dab38b6bef7247ebd3dd4ea36f61e8356468/internal/sendtables) 里的实体、字段路径、装备规则和写后校验。现有 [Rust 桥接层](https://github.com/btrencai/cs2-replay-studio/blob/1305dab38b6bef7247ebd3dd4ea36f61e8356468/src-tauri/src/codec.rs) 会把 Go 程序嵌入 EXE，导入时再解出并启动。
- 清理前后已经比较过 3 场、30 个玩家的导出。3 场均为 `de_dust2`，覆盖补丁号 14201、14202。原对照脚本直接向 Go 核心发编辑请求，绕过了桌面端 `Plan::prepare`。这批结果适合做核心基线，仍需补上完整桌面路径和其他地图的测试。
- 现有真实回放测试验证导出后能再次导入，并比较地图、补丁号和玩家数。它没有验证每件武器、实体边界和 CS2 实际播放。详见 [src-tauri/src/tests.rs](https://github.com/btrencai/cs2-replay-studio/blob/1305dab38b6bef7247ebd3dd4ea36f61e8356468/src-tauri/src/tests.rs)。

## 2　分阶段交付

单人熟悉 Rust 和现有代码、能复用当前样本及构建环境时，预估 **27–44 人日**。这是排期参考，另计等待新样本和匹配游戏版本的时间。优先完成第 0–4 阶段，再按首次真实回放对比结果修订余下估算。

| 阶段 | 交付物 | 通过条件 | 估算人日 |
| --- | --- | --- | ---: |
| 0　冻结基线 | 固定版本的 Go 对照程序、可复现的样本清单、两条对比路径 | 同一输入重跑稳定，能指出首个差异的位置 | 2–3 |
| 1　建立 Rust 库 | Cargo 工作区、类型、错误和进度接口、协议生成流程 | 新库可独立测试，现有桌面版照常构建 | 2–3 |
| 2　读写 DEM 容器 | 帧、位流、Snappy、Protobuf 局部替换、偏移重算 | 只读扫描匹配，不改任何字段的容器往返逐字节一致 | 3–5 |
| 3　恢复实体状态 | SendTables、字段路径、解码器、基线、增量与完整快照 | 逐包比较实体头、长度表、位位置，首个错位可定位 | 5–8 |
| 4　复现装备归属 | 玩家、阵营、自有装备、掉落和捡起跟踪 | 3 场全部玩家的身份、两方装备与掉落事件匹配 | 3–5 |
| 5　生成回放 | 武器、刀、手套、印花、字段重排、结算和索引 | 候选文件可由旧版重新解析，未修改数据无意外变化 | 4–7 |
| 6　验证回放 | 独立布局校验、修改项回读、双向对比、实机验收记录 | 必测用例通过，无未解释差异，关键场景能播放和跳转 | 4–6 |
| 7　接入桌面 | Rust 直接调用、原有命令与进度、异常与资源测试 | 完整桌面流程通过，候选版可在无 Go 环境运行与构建 | 2–4 |
| 8　完成切换 | 删除 Go 源码及桥接逻辑、更新构建脚本、许可与文档 | 从干净检出完成构建，复测候选版，能回到基线版 | 2–3 |

**两个主要决策点**　阶段 4 没有完成时，正式客户端继续走现有流程。阶段 6 和 7 发现播放或归属异常时，保留基线版，定位并修复第一个出现差异的包。迁移阶段避免一次导出先跑 Rust、失败后自动用 Go 重试，否则问题会被掩盖。

## 3　目标架构

```text
React + TypeScript + Vite
        │   既有 Tauri 命令与 stage 事件
        ▼
Tauri 桌面程序
        ├── files.rs       导入、解压、配置存取、导出
        ├── inventory.rs   Steam 库发现、VPK 图片预览
        ├── plan.rs        校验涂装、模板、印花和阵营，生成强类型修改项
        └── codec.rs       只保留文件名、会话、进度映射与中文错误
                   │   普通 Rust 函数调用
                   ▼
              replay-core
        ├── 读取容器 → 恢复实体 → 收集自有装备与掉落信息
        ├── 从原始数据重放 → 计算修改 → 生成候选字节
        └── 独立检查布局 → 逐项回读 → 交付已验证结果
```

### 目录与依赖

在 `src-tauri/Cargo.toml` 原有包上增加工作区，成员为 `crates/replay-core`，桌面包通过本地路径依赖该库。沿用 `src-tauri/Cargo.lock` 和现有发行配置。根目录的 `.gitignore` 使用允许列表，放在 `src-tauri/` 下可避免漏提交新库。工作区测试显式指定 `--workspace`，详见 [Cargo 工作区说明](https://doc.rust-lang.org/cargo/reference/workspaces.html)。

```text
src-tauri/
  Cargo.toml
  Cargo.lock
  build.rs
  src/
    main.rs  codec.rs  files.rs  inventory.rs  plan.rs  tests.rs
  crates/replay-core/
    Cargo.toml
    proto/replay.proto
    src/
      lib.rs  session.rs  types.rs  error.rs  limits.rs
      wire/       bits.rs  varint.rs  protobuf.rs  snappy.rs  generated.rs
      demo/       frame.rs  packet.rs  baseline.rs  index.rs
      schema/     class.rs  field.rs  serializer.rs  decoder.rs  quantized.rs
      entity/     state.rs  path.rs  huffman.rs  updates.rs  budget.rs
      loadout/    ownership.rs  observe.rs  attributes.rs  weapon.rs  gloves.rs
      rewrite/    delta.rs  path_writer.rs  packet.rs  end_match.rs
      verify/     layout.rs  changes.rs  summary.rs
    tests/        fixture.rs  round_trip.rs  invalid_input.rs
scripts/          本地回归对比与协议再生成工具
docs/             迁移方案、验收清单
```

- 位流与字段路径沿用当前算法。变长整数、位序、字段路径和量化浮点各自有测试。用 [`snap::raw`](https://docs.rs/snap/latest/snap/raw/index.html) 处理 DEM 中的 Snappy 原始块。ZIP 和 BZip2 仍由 `files.rs` 处理，库存纹理继续使用原有 LZ4 路径。
- 将 `internal/msg/replay.proto` 作为协议来源，保留字段号、proto2 可选值与默认值。迁移期间约定单一真源，Go 退场时移到新库并去掉 Go 专用选项。建议用 [`prost-build`](https://docs.rs/prost-build/latest/prost_build/) 和固定版本的 `protoc` 在维护协议时生成 Rust 绑定，生成文件入库。普通构建只依赖 `prost`，无需安装 `protoc`。CI 单独校验重新生成后没有差异。
- 原始字节和强类型视图并存。绑定用于读取已知字段，写入时依据原始 wire 区间仅替换目标字段。保留未知字段、重复项次序、未设置与显式零的区别，尤其是结算数据。协议解释见 [Protobuf 编码](https://protobuf.dev/programming-guides/encoding/) 和 [序列化稳定性说明](https://protobuf.dev/programming-guides/serialization-not-canonical/)。
- `sha2` 继续用于源回放键和实体头摘要。移除旧 EXE 的摘要校验时，将实际需要的依赖移入核心库。核心库不依赖 Tauri、窗口、游戏目录或网络。测试只需内存字节和本地样本。

## 4　接口与数据约定

### 保持用户工作流

| 接口或数据 | 必须保留的行为 |
| --- | --- |
| `import_match({path})` | 支持拖放、启动参数和文件选择。取消返回 `null`。成功返回 `{file, info:{key, map, patch, players}}` |
| `players` | `id` 是十进制字符串，`name` 是显示名称，`own` 保留 2 和 3 两个阵营的有序装备列表。重名用 ID 区分 |
| `export_match({key, player, plan})` | 先检查当前会话和所选玩家。成功仍返回 `{file, count}`，`count` 延续有效配置项数量的含义，不能改成修改的实体次数 |
| `stage` | 保留 `{label, progress}`。导入显示读取、识别，导出显示写入、回读、保存。进度单调递增，前端在成功、取消和失败时都退出忙碌状态 |
| 其余命令 | `bootstrap`、`save_settings`、`share_plan`、`load_plan`、`open_folder` 保持名称、参数和结果 |
| 配置与界面 | v3 配置、旧数组导入、T/CT 独立搭配、主题、收藏、草稿、最近玩家、快捷键和预览不变。不得将版本号升级作为迁移前置条件 |
| 文件 | 保留 `.dem`、`.dem.bz2`、单回放 ZIP、`profiles/studio.json`、`replays/*.dem` 与同名 JSON。沿用已有输出命名和复制播放命令的行为 |

接口以 [frontend/model.ts](https://github.com/btrencai/cs2-replay-studio/blob/1305dab38b6bef7247ebd3dd4ea36f61e8356468/frontend/model.ts)、[frontend/main.tsx](https://github.com/btrencai/cs2-replay-studio/blob/1305dab38b6bef7247ebd3dd4ea36f61e8356468/frontend/main.tsx) 和 [src-tauri/src/main.rs](https://github.com/btrencai/cs2-replay-studio/blob/1305dab38b6bef7247ebd3dd4ea36f61e8356468/src-tauri/src/main.rs) 为准。前端保持原有 JSON，转换集中在 Rust 端。

### 建议的库接口

下列是签名草案，供实现时锁定职责。`ReplaySession` 持有通过校验的输入与检查结果。`VerifiedDemo` 的构造器仅在核验成功的路径可用。

```text
impl ReplaySession {
    pub fn open(
        source: Vec<u8>,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Self, ReplayError>;

    pub fn info(&self) -> &ReplayInfo;

    pub fn render(
        &self,
        player: SteamId,
        edits: &[Edit],
        progress: &mut dyn FnMut(Progress),
    ) -> Result<VerifiedDemo, ReplayError>;
}
```

- `Session::open` 把 `files::input` 得到的 `Vec<u8>` 所有权直接移动进核心。会话只读持有源文件、摘要、装备和掉落索引。每次导出新建解析上下文，下一次仍以原文件为准。导入 B 失败时，原会话 A 可继续使用。
- `Plan::prepare` 由 `Result<Vec<Value>>` 改为 `Result<Vec<Edit>>`。桌面端保留现有目录、装备有效性与阵营筛选。核心再按当时实际持有者判断。测试对照工具单独把 `Edit` 转成旧协议 JSON，生产版不再经过 JSON 管道。
- `SteamId(u64)`、`ResourceId(u64)`、`SubclassId(u32)`、`ItemId(u16)` 分开表示。阵营使用固定值 `T=2`、`CT=3`。资源 ID 不经过 JavaScript 浮点数，Steam ID 在界面边界始终为字符串。资源值大于有符号 64 位上限的刀型应单独测试。
- `Selection` 包含涂装、模板、磨损、模型、资源、子类、枪身和印花。`body` 允许负值表示不改。外部输入沿用 `f64` 校验，写入按 Go 原有 `float32` 语义转换。`StickerPolicy` 明确区分 `Keep`、`Clear`、`Replace(Vec<Sticker>)`，分别承接 `null`、`[]` 和非空数组。
- 将 `gate`、`src`、`shape`、`palette`、`pathsNow`、`playing`、`hands`、`awaitingClear`、`assertions` 等 Go 全局变量拆到会话、单次解析及单包临时状态。核心不设跨回放的可变全局。不可变 Huffman 表可共享。
- 保留桌面端单任务限制。解析、写入和检查继续用 [Tauri 的阻塞任务接口](https://docs.rs/tauri/latest/tauri/async_runtime/fn.spawn_blocking.html) 在后台运行。长耗时计算期间避免持有会话锁，可用独立忙碌标志和 `Arc<ReplaySession>` 快照。成功才替换会话，所有退出路径释放忙碌标志。

## 5　逐模块迁移清单

表中省略了 `internal/sendtables/` 前缀。每行都能单独提交和验证。先移植行为，再按性能结果调整实现。

| 现有 Go 源码 | Rust 归属 | 迁移重点 |
| --- | --- | --- |
| `codec/main.go` | `src-tauri/src/codec.rs` 及过渡期对照程序 | 最终删除长度前缀、命令行 JSON、子进程与手动 GC。保留输入上限、进度和错误语义 |
| `internal/msg/doc.go`、`replay.proto`、`replay.pb.go` | `proto/`、`wire/generated.rs` | 从定义生成绑定，校验字段号和可选值。删除 Go 生成文件及生成指令 |
| `reader.go`、`offline.go` 的位读写 | `wire/bits.rs`、`varint.rs` | 低位先读，跨字节、非对齐复制、UBitVar、普通与有符号变长整数、长度检查 |
| `offline.go` 的帧与包逻辑 | `demo/`、`wire/protobuf.rs`、`wire/snappy.rs` | 文件头、两次扫描、压缩、偏移、消息分发和局部字段替换 |
| `parser.go`、`class.go`、`serializer.go`、`field.go`、`field_type.go` | `schema/` | 类型与名称解析、同名冲突、动态字段、指针与多态、按版本读取真实字段路径 |
| `field_decoder.go`、`quantizedfloat.go` | `schema/decoder.rs`、`quantized.rs` | 整数、浮点、量化、向量与角度、数组、指针、集合和特殊编码 |
| `field_path.go`、`huffman.go` | `entity/path.rs`、`huffman.rs` | 40 个操作的码表、同权重排序、操作 39 终止、路径和位数回读 |
| `entity.go`、`field_state.go` | `entity/updates.rs`、`state.rs`、`budget.rs` | 创建、更新、离开、删除、重入、基线、集合扩缩和内存预算 |
| `studio.go`、`ownership.go`、`change.go` | `session.rs`、`loadout/observe.rs`、`ownership.rs` | 会话键、玩家与角色关联、阵营、跟踪字段、掉落和原主查询 |
| `edit.go`、`attributes.go` | `loadout/`、`rewrite/end_match.rs` | 枪械、刀、手套、原样恢复、动态属性与结算预览 |
| `paths_write.go`、`edit.go` 中的位流拼接 | `rewrite/delta.rs`、`path_writer.rs`、`packet.rs` | 字段排序、删除多余子项、区间复制、路径回读、重算每项位长 |
| `layout.go`、`studio.go` 的核验部分 | `verify/` | 独立遍历实体头、核对结构摘要、逐包回读每个变更项 |
| `panicf.go`、各处 `panic/recover` | `error.rs`、`limits.rs` | 将输入相关的失败改成可恢复的 `Result`，附带阶段、帧与实体定位 |
| `attributes_test.go`、`entity_test.go` | Rust 单元测试 | 保留原断言，增加删除重建、串号变化、印花清空与保留等用例 |

## 6　最容易导致回放损坏的实现细节

### A　容器和快照

1. 验证 `PBDEMS2\0`、最小 17 字节、16 字节固定头、偏移 8 的信息位置与偏移 12 的可选索引位置。保留 tick 的有符号解释，校验长度与偏移后才能切片。
2. 先扫描完整快照收集 `instancebaseline`，再按帧顺序读取。保留命令低 6 位与压缩标记 `0x40`。处理第 1、4、5、6、7、8、13 类帧和尾部 2、15。未修改帧原样复制。重压缩后按实际新位置更新头内偏移。
3. 处理消息 40（服务端信息）、55（实体包）和 375（结算预览）。普通数据包通过字段 3 读取消息流。完整快照还包含字段 1 的表与字段 2 的嵌套包。重写时逐层更新长度，不给无关消息重新编码。
4. 对第 13 类完整快照，使用独立实体解析状态，继承相应的表与类基线。不得把快照中的实体、临时装备或掉落跟踪带入连续增量。覆盖从头播放与直接跳到快照两种路径。

### B　实体身份和位边界

1. 创建头的序列号读 17 位。引用句柄用低 14 位作索引、再比对序列号低 10 位。处理无效句柄、缺失值与序列不符。内部采用带世代的实体标识，区分同一位置上的不同对象，不能仅用整数索引关联装备历史。
2. 命令 0 更新，1 离开可见集并保留状态，2 创建或重入，3 删除并标记失效。活跃、同类、同序列号的重入需保留逻辑身份，重新从基线恢复字段。删除后重建、换类或换序列号应分配新身份。保留原有 PVS 跳过规则。
3. 对每个有属性数据的实体记录 `(packet, index, start_bit, bit_len)`。实体消息字段 7 是位流，字段 13 是长度表。新增或删除字段后同时更新这两处。逐项比对、消耗完整长度表，尾部只允许 0–7 位填充。
4. 路径按数值序列排序，不按字符串排序。字段列表没变时可以复制原路径位。变更后重新编码，写入终止操作，再用读取器确认路径、数量和消耗位数。未改的属性值直接复制原始位段，避免二次量化。
5. 对曾出现的 `CopyExistingEntity: missing client entity 285`，把 285 当作故障样本的定位线索。记录首个偏离的 tick、包、索引、命令、序列号及位位置。向前追溯上一处完整快照和创建事件。所有实体走同一规则，不能硬编码跳过 285。现有资料不足以断定这次历史报错的唯一原因。

### C　换肤规则和恢复

| 场景 | 预期行为 |
| --- | --- |
| 目标玩家当前持有自己的枪或刀 | 原主高低 32 位拼成的 XUID、当前持有者、所选玩家三者匹配，且当前阵营启用该项时才应用 |
| 捡到队友或对方武器、原主未知 | 保留原武器。不可用当前持有者补猜原主 |
| 自有武器丢弃、他人拾起、本人捡回 | 复现原版按包追踪的掉落记录，恢复原物品 ID、品质、模型、网格和完整属性。对空属性的掉落，保留基线临时恢复和下一次更新清空逻辑。本人捡回后重新按当前阵营判断 |
| 换边与重生 | 用事件发生时的阵营。优先角色阵营，必要时查询控制器。T 与 CT 两套配置互不继承 |
| 刀具 | 默认刀 42、59 与已支持刀型统一为内部槽位 42。仅应用当前阵营所选刀，联动定义编号、子类、64 位模型资源、品质和物品 ID |
| 手套 | 走角色与默认控制器双向绑定，内部槽位 5030。处理手部网格、身体组、初始化及变更标记。未知手部模型明确提示保留原手套 |
| 印花 | 区分保留、清空、替换。最多五槽，ID 和槽位按整数位模式存入属性，旋转和磨损按数值浮点处理。缩短属性列表时删去越界子路径，保留计数器等无关属性 |
| 结算预览 | 消息 375 按玩家 XUID、阵营、装备匹配，仅更新原版负责的涂装、模板、磨损、刀具与手套元数据。保留其他玩家和未涉及的印花、挂件等信息 |
| 无有效修改 | 全部保留、所选玩家无对应装备或整场没有可写入的自有装备时，给出原有提示且不发布文件 |

### D　检查通过后才允许写盘

`Inspect → Write → Verify` 是三次职责独立的处理。读入时生成结构摘要和原主索引，写入时生成候选字节与变更清单。核验从候选字节重新解析，不复用写入器缓存的实体状态。

- 一条检查路径只按实体头与长度表推进游标，对照常规字段解码器取得的起止位。另一条路径解析实际属性并逐项比较写入意图。不能只让写入器验证自己的输出。
- 比对结尾 tick、帧数、完整快照实体包数、实体更新数、包数、长度项数、实体头序列摘要。摘要输入要包括 tick、命令、更新数、实体索引和操作，创建时还有类、序列号、基线标签。旧 Go 与 Rust 对比时必须采用相同字节表示。
- 逐项核对 `(包序、实体、字段路径、期望值)`。浮点按位、数组按长度和元素核对。修改记录必须全部消费。补验结算预览、未选玩家和捡来武器，避免只验证目标皮肤出现。
- 验证失败只返回错误。成功后再走 `files::publish` 新建 DEM 和 JSON，同名冲突不覆盖，失败清理由本次调用新建的文件。原始回放、既有输出和旧配置都不得变动。

## 7　回归测试与验收

### 先建立可信的对照

1. 以完整提交 `1305dab38b6bef7247ebd3dd4ea36f61e8356468` 的源码构建旧版，在本地单独存放旧 EXE、编解码器和版本信息。不从正在迁移的分支动态生成基准。
2. 每个用例记录匿名编号、源文件摘要、地图、补丁、玩家代号、双方配置与期望结果。原玩家信息和文件路径只保存在本机。对照结果按源摘要和玩家 ID 关联，不按界面的行号关联。
3. 把现有对照脚本的思路整理为不含个人路径的工具。第一条路径把同一组底层修改传给 Go 和 Rust，保留此前 30 个用例。第二条从合法 v3 配置经过 `Plan::prepare` 到 `Session::render`，检查桌面端最终送给核心的项目。分别报告配置过滤、归属判断和编码差异。
4. 旧版标准输出只能直接提供玩家信息、阶段、错误与文件。要取得逐包数据，用单独的测试构建在 `verifyLayout`、`observe`、`applyItems`、`auditChanges` 处写入本地跟踪文件，保持标准输出协议不变。先确认加了跟踪的旧版导出和冻结版相同。
5. 双向回读。Go 读取 Rust 产物，Rust 读取 Go 产物。再检查 Rust 连续导出 A、B、A，第一次与第三次 A 必须相同，B 不能受到 A 的影响。输入字节在整个过程中保持不变。

### 文件不同如何判断

| 对比级别 | 对比内容 | 判定 |
| --- | --- | --- |
| 1　文件 | 长度、SHA-256、首个不同字节 | 相同是最强的直接对照，仍需测试游戏播放。不同则进入下一层 |
| 2　帧和消息 | 解压后命令、tick、消息顺序、原始字段、未知字段、未改区间、尾部位置 | 只允许已解释的压缩或编码差异及相应长度、偏移变化。未改帧对原始输入逐字节一致 |
| 3　实体和字段 | 头序列、长度表、字段路径、目标值、非目标值、角色与归属切换 | 缺实体、操作变化、未授权字段变化、路径错位或未解释差异均阻止切换 |
| 4　CS2 播放 | 加载、正常播放、快进、倒退、切换视角、换边和结算 | 在匹配版本客户端实测，记录版本、场景和结果。程序内回读不能替代该步骤 |

Go 与 Rust 的 Snappy 实现可能得到不同压缩字节。同一消息也可能有多种 Protobuf 编码。若文件哈希不同，报告必须列出哪些帧不同、哪一层首次不同、原因和后续检查结果。不能仅凭“可以重新导入”判定通过。

### 测试矩阵

| 组别 | 最少覆盖 | 通过标准 |
| --- | --- | --- |
| 单元 | 非对齐读写、越界、变长整数、40 个路径操作、量化浮点、名称冲突、多态、集合缩短、序列号复用 | 有固定输入与预期值，读写互测并与 Go 样例交叉验证 |
| 配置 | 旧数组到 v3、两阵营、全部保留、非法涂装、模板 0 和 1000、磨损上下限、重复槽位、印花 0 和 5 枚、旋转 ±180° | 合法结果与原版一致，非法数据有明确错误，配置不被改写 |
| 原始样本 | 3 场、30 人、两个补丁号，同一份底层修改和同一组桌面配置各测一轮 | 所有核心基线匹配，桌面路径记录每人可改项与预期拒绝原因 |
| 扩展样本 | 建议补两张非沙二地图，优先包含换边、丢枪、拾取、重生和完整快照的比赛 | 按实际命中事件计数。没发生的场景标为未覆盖，使用人工构造的最小样例补测，另列实机待测项 |
| 边界与坏输入 | 截断、损坏索引、压缩长度异常、缺实体、缺长度表、异常字段深度、重复包、错误模型、空文件、多场 ZIP | 返回可定位错误，不崩溃、不产生回放，下一次可正常导入 |
| 桌面 | 无 Steam 库、中文路径、拖放、切换玩家、关闭重开、明暗主题、旧配置、输出重名、只读目录、连续导出 | 文件和状态符合原契约，失败后可再次操作。无本地图库时将贴图实测标记为跳过 |
| 实机 | 已知问题场次优先。分别测试单枪、刀、手套、五印花和组合方案。在换边、拾取、死亡等节点前后来回拖动进度，观察目标玩家和拾取者 | 无 `CopyExistingEntity` 或其他致命错误。持有关系变化后皮肤正确，无模型丢失、串肤或卡死 |

已有的 6 个前端测试、6 个 Rust 测试和 2 个 Go 测试逐项保留或移植。`real_replay_round_trip` 需要提供真实回放才会运行。`local_inventory` 在找不到库存时会提前返回，测试报告应单列实际是否验证过图片。历史问题原文件不可获得时，明确标记该用例待实测。

### 进程边界与资源消耗

原来子进程退出时，桌面程序还能报告通信失败。改为进程内库后，解析崩溃或内存耗尽会直接影响桌面。以下项目在切换前验证。

- 保持原始和解压后输入最多 768 MiB、单帧 Snappy 解压最多 96 MiB、输出最多 900 MiB。先检查声明长度和剩余数据，使用受检加乘和可失败的缓冲区扩容，在追加字节前阻止超限。新格式错误应通过 `Result` 返回。
- 保留字段索引上限 `1 << 16`、单个属性列表读取最多 256 项、每份字段定义表新增的多态字段最多 64 个、全场累计多态槽位 ID 最多 4096 个。保留在用状态、累计分配和基线解码量三类预算。Rust 类型大小和容器容量另行测量，Go 的槽位估算不可直接等同于 Rust 字节数。
- 对截断、随机位翻转、过长 varint、极端集合长度与深层嵌套做本地小样本随机测试。将发现的问题缩小为不含个人数据的固定用例。任何外来文件引发的未处理 panic、锁失效、持续增长或退出都要修复后再切换。
- 统一错误包含阶段、tick、包序、实体和字段的可用信息。用户看到可执行的中文提示，调试记录默认不输出真实姓名、Steam ID、回放正文或绝对路径。
- 同一台 Windows x64 电脑、同一组输入、Release 模式，预热一次再测五次取中位数。导入、写入、回读、保存分别计时。内存比较包含旧客户端和 Go 子进程的合计值。另测十次连续导出后是否持续增长。
- 建议以导入和导出中位耗时不超过旧版 1.15 倍、峰值内存不超过旧版合计 1.10 倍为初始观察线。阶段 0 先测基线，超线查明原因再决定是否接受。这些是建议指标，当前没有 Rust 核心性能实测。

## 8　接入、发布和回退

### 文件级切换顺序

| 顺序 | 文件 | 改动与检查 |
| --- | --- | --- |
| 1 | `src-tauri/Cargo.toml`、`Cargo.lock` | 增加工作区与核心库，锁定依赖。保留 Tauri 主程序为默认目标。核心测试可独立运行 |
| 2 | `src-tauri/src/plan.rs`、`tests.rs` | 引入强类型编辑项。过渡期用适配器转换给旧版，测试断言改为直接检查类型、位值和语义 |
| 3 | `src-tauri/src/codec.rs`、`main.rs` | 删除 `include_bytes!`、`unpack`、`Child`、管道收发与子进程释放。调用 Rust 会话，保持文件名、事件和七个命令不变。保留打开文件夹的 `explorer.exe` 功能 |
| 4 | `src-tauri/build.rs`、`build.ps1` | 删除 `binaries/source2.exe` 监视和 Go 环境设置、探测、测试、构建步骤，保留 `tauri_build::build()`、Bun、Vite、Rust、测试、便携 EXE 与 `-Dev`、`-TestOnly`、`-Demo`、`-Online` |
| 5 | `files.rs`、`inventory.rs`、`frontend/` | 以兼容性回归为主。跨边界字段转换放在适配层，维持现有路径、预览和配置行为 |
| 6 | `codec/`、`internal/`、`go.mod`、`go.sum` | 确认 .proto 和测试已经迁入，旧版本可独立恢复，再删除旧实现。移除只服务于 Go 的生成命令及临时适配器 |
| 7 | `.gitignore`、`README.md`、`assets/licenses.txt` | 清理旧 Go 跟踪规则。保留对回放、配置和生成物的忽略。更新构建要求、第三方依赖和协议来源。保留 `LICENSE-demoinfocs.md` 与移植所依据代码的归属说明 |

旧版缓存里的 `source2-*.exe` 可能仍存在，验收以新程序不再创建、读取或启动它为准。升级无需清空用户应用缓存、配置库或回放目录。

### Git 和测试执行

- 从基线建立独立迁移分支，按阶段提交。只读读取器、写入器、校验器、Tauri 切换、旧实现删除分开审查。`main` 在候选版通过前保留可用版本。旧版 EXE 及校验值保留在本机供回退。
- 强类型接口与新核心可先共存，旧版对照器只由测试工具调用。阶段 7 完成后，即使工作目录还留有 Go 源文件，正式编译路径也应与它们完全脱钩。阶段 8 合并后再进行一次全新检出验证。
- 公共 CI 用 Windows x64 执行格式检查、静态检查、前端测试、Rust 工作区测试、合成回放测试和便携 EXE 构建。若新增 `.github/workflows/`，同步调整 `.gitignore` 的根目录允许列表。真实比赛、玩家映射、跟踪日志和带身份信息的测试结果只保留本地。
- 保留独立的协议生成检查。普通构建不依赖 Go 或 `protoc`。若使用生成工具，维护命令及工具版本写进 README，协议变更必须连同生成文件和样例一起审查。

以下命令用于迁移后的项目根目录。新核心和工作区命令在第 1 阶段落地，`build.ps1` 在第 7 阶段改为测试整个工作区。`-Demo` 的路径为示例。

```powershell
# 只测试核心库
cargo test --manifest-path src-tauri/Cargo.toml -p replay-core --locked

# 检查工作区格式
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check

# 构建前端并运行前端、核心、桌面测试
.\build.ps1 -TestOnly
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets --locked

# 在有样本的本机运行真实回放往返
.\build.ps1 -TestOnly -Demo 'D:\Replays\match.dem'

# 干净环境下重新构建正式 EXE
.\build.ps1
```

### 回退规则

| 触发条件 | 处理方式 |
| --- | --- |
| 只读识别结果不一致 | 保持旧版，按首个不一致包排查基线、字段字典、实体身份与阵营 |
| 候选文件结构或回读失败 | 终止发布本次 DEM，不覆盖输入。保留匿名诊断，缩小为固定回归用例 |
| CS2 加载或跳转报错、别人武器被误改 | 暂停候选版发布，使用基线版重新从原始 DEM 导出。先让失败样本复现，再按首次偏差修复 |
| 正式版上线后出现回归 | 先恢复已验证的旧 EXE。代码用回退提交恢复切换前的可构建版本，保留公开历史。v3 配置仍可使用，无需数据降级 |

### 最终验收清单

- [ ] 3 场、30 人底层对照完成，核心与桌面端结果分列，所有差异有解释。
- [ ] 原主、当前持有者、阵营、掉落恢复、武器、刀、手套、印花和结算验证通过。
- [ ] 损坏输入、导出失败和重复导入不会破坏当前可用会话、原 DEM、配置和既有输出。
- [ ] 真实 CS2 客户端通过加载、播放和跨快照跳转。没有实测的场景单独记录。
- [ ] 干净 Windows 环境未安装 Go、项目内也没有 `.work`、旧 `source2.exe` 或游戏资源时，可以完成普通构建。
- [ ] 最终 EXE 在没有旧缓存的环境导入、导出成功，未释放或运行 Go 编解码器。
- [ ] 当前分支无 Go 源文件、模块、生成指令和构建步骤。文档、许可、锁文件、合成测试及回退版信息齐备。

**建议的第一批工作**　先交付本地对照工具、基线记录、Rust 库骨架和可无损往返的 DEM 容器。这个节点能验证测试方法、依赖和构建路径，现有用户仍可正常使用 Go 版。随后集中处理最难验证的实体重入与完整快照，再推进换肤写入。
