# UI 设计改进 · 简洁风改版

参考：用户提供的「CS 工具箱」截图（849×682，浅色、卡片式、留白充足）。
本阶段只改视觉与信息层级，**不改功能、不改数据格式、不改前端 API**。

## 一、参考样式拆解（从截图取色）

| 角色 | 颜色 |
| --- | --- |
| 页面底色 | `#F3F3F3` |
| 面板/卡片 | `#F8F8F8` |
| 条目/内嵌卡 | `#F0F0F0` |
| 分隔线 | `#E7E7E7` |
| 主文字 | `#18181B` |
| 次文字 | `#6F7278` |
| 强调色（选中/主按钮） | `#1777FF` |

特征：浅灰底 → 大圆角面板 → 浅灰内嵌条目的三级层次；几乎无阴影（最多 1px 轻投影）；
1px 很淡的描边；区块标题带小图标；标题 16–18px 加粗，说明文字 12–13px 灰色；
大量留白（16–24px）；一幅画面只有一个蓝色强调。

## 二、设计原则（本次改版）

1. **浅色优先**：默认主题改为 light；深色保留但同样收敛为中性灰 + 蓝强调（去掉紫色大面积渐变）。
2. **卡片化**：页面底 → 面板 → 条目三层，圆角 12–16px，描边 1px 极淡。
3. **克制用色**：`--primary/--hot/--tint` 统一为 `#1777FF`；暖/冷色只用于阵营 T/CT 的语义色。
4. **弱化装饰**：去掉舞台区的紫色径向渐变与点阵纹理，改纯浅灰；去掉重阴影与渐变按钮。
5. **字级**：主文字 15–16px、辅助 12–13px、标题 1.1–1.3em，字重 600–700。
6. **不改布局骨架**：现有「顶栏 / 三栏（装备列表·涂装画廊·外观设置）/ 底栏」保持，
   只调整间距、圆角、边界与表面色。

## 三、落地方式

- 新增 `frontend/clean.css`，在 `main.tsx` 中最晚引入（覆盖 `style.css` / `panels.css` 的视觉值，不动结构）。
- `frontend/model.ts` 的 `initial().theme` 由 `dark` 改为 `light`（新用户默认看到简洁浅色）。
- `frontend/index.html` 的首帧背景改 `#F3F3F3`。

## 四、验收

- `bun run check` / `bun run test` / `bun run build` 全过。
- 1440×900 的 headless 截图：浅色、圆角卡片、蓝强调、无紫色渐变。
- 全部交互不变（class 名与 DOM 未改）。

## 五、本轮已落地

- `frontend/clean.css`（新）——上表 token + 卡片化覆盖；`main.tsx` 最后引入。
- `frontend/model.ts`：`initial().theme` → `light`。
- `frontend/index.html`：首帧背景 `#F3F3F3`。
- 截图：改版前 `ui-redesign-before.png`（原紫色深色）、改版后
  `ui-redesign-after.png`（浅色简洁）、`ui-redesign-after-dark.png`（深色同款）、
  `ui-redesign-after-rail.png`（含左侧图标 rail）。
- round 2：`main.tsx` 增加左侧 icon rail（`nav.rail`，36×36 圆角按钮，复用现有
  `open/show("library")/show("save")/undo/theme/folder(false)` 动作），
  `clean.css` 的 `.panes` 改为 46px + 三栏；截图 `ui-redesign-after-rail.png`。
- 验证：`bun run check`、`bun run test`（6 pass）、`bun run build` 均通过。

## 六、后续（未做）

- ~~左侧图标窄栏~~ 已做（round 2）。
- 关于/设置弹窗的卡片化重构。
- 可访问性对照度复核。

## 七、对比度复核（WCAG AA）

| 组合 | 对比度 |
| --- | ---: |
| 主文字 #18181B / 页面 #F3F3F3 | 15.97 |
| 次文字 #6F7278 / 面板 #F8F8F8 | 4.54 |
| 弱文字 #6E727A / 面板 #F8F8F8 | 4.54 |
| 白字 #FFFFFF / 主蓝 #0F6CE8 | 4.85 |

注：为过 AA，主蓝从截图取样的 #1777FF 调深为 #0F6CE8（白字对比 4.1→4.85），
弱文字由 #878A90 调深为 #6E727A；--hot 仍保留 #1777FF 用于焦点环。
## 八、round 3 · 弹窗卡片化

- `clean.css`：`.modal` 圆角 18px、`section` padding 1.3em 1.5em 1.5em、`h2` 1.2em。
- 截图 `ui-redesign-dialog.png`：配置库弹窗（CDP 点击后 capture）。
## 九、round 4 · 品牌与交互改进

- **改名**：`回放换肤` → **映彩**（副标 `CS2 回放换肤`）。`tauri.conf.json` productName/title、`index.html` title、`main.tsx` 品牌区、build.ps1 输出名 `映彩.exe`、README 同步。
- **Logo**：`frontend/Logo.tsx`（蓝渐变圆角方块 + 白色播放三角 + 黄/青两点）+ `frontend/logo.svg` favicon。
- **内置窗口控制**：`tauri.conf.json` `decorations: false`；header 右侧自绘 最小化/最大化/关闭（`.win-controls`），拖拽区 `startDragging`、双击最大化；capabilities 加 `core:window:allow-minimize/toggle-maximize/close/start-dragging`。
- **启动抽动**：窗口 `visible: false`，`main.rs` setup 里先按显示器 set_size + center，再 `win.show()`；背景色改 `#f3f3f3`（无深色一闪）。
- **字体/布局**：字体栈加 Segoe UI Variable Display、字号略降（--base/--small）、字距行高统一、stage 标题缩小。
- **空状态**：未导入回放时不显示三栏与编辑设置，中心显示 `Welcome` 卡片（大 Logo / 映彩 / 一句说明 / 「选择回放文件」主按钮 / 拖放与 Ctrl+O 提示 / 三条简述）。`match` 为空时 header 只留品牌、主题和窗口控制。
- 截图：`ui-redesign-welcome.png`（新空状态，含窗口控制）。

- 实机窗口截图：`ui-redesign-window.png`（自定义标题栏 + 窗口控制 + 欢迎页，1576×1049）。

## 十、round 5 · 全界面细节精修

- **视觉体系统一**：重写 `clean.css` 的最终视觉层，统一亮/暗色 token、控件圆角、边框、滚动条、卡片选中/悬停、状态栏与弹窗；响应式规则集中在末尾，避免被后加载的基础样式抵消。
- **欢迎页**：新增三步流程、文件格式与快捷键提示、隐私说明；小高度使用紧凑布局与滚动兜底。
- **编辑器**：装备分组显示数量，涂装结果数和收藏状态更明确；收藏星标在键盘焦点下可见，卡片焦点环改为内嵌，暗色主按钮使用深色文字保证对比度。
- **窗口与主题**：原生窗口最大化后显示还原图标和正确名称，浏览器预览不再显示无效窗口按钮；本地缓存主题用于减轻启动闪烁。
- **键盘与反馈**：修复弹窗自动聚焦及关闭后的焦点恢复；搜索首次 Esc 清空、再次 Esc 关闭；数字输入 Esc 只取消编辑；toast/error/进度补齐 live 语义。
- **配置与结果**：保存表单增加持久标签、字数与覆盖提示；配置库补充空状态、异步过期结果保护和删除后的焦点恢复；`count: 0` 的 DEM 也按回放处理并打开正确目录。
- **实现收敛**：顶栏改用原生按钮，保留完整 tooltip/键盘行为，生产主 JS 从约 668 KiB 降至约 588 KiB。
- **开发预览**：`npm run dev` 后访问 `http://127.0.0.1:1420/?preview=editor` 可加载不含真实回放的三栏编辑器；该入口仅在 development 生效。
- **验证**：TypeScript、Vite production build、Bun 6 项测试（134 条断言）通过；实测亮/暗欢迎页、小窗口三栏、保存表单、撤销、收藏、配置库、印花搜索与弹窗焦点。
- **截图**：`ui-refinement-welcome-light.png`、`ui-refinement-welcome-dark.png`、`ui-refinement-editor-compact.png` 均已裁去浏览器框架，仅保留应用内容。

## 十一、round 6 · 本场装备皮肤

- **数据来源**：导入回放时从每个玩家所持装备的 econ 属性读取本场实际皮肤——属性 6 涂装、7 模板、8 磨损，113–136 为 5 个印花槽（槽位 / 印花 id / 磨损 / 旋转）。`Player.skins[2|3][itemId] = WornSkin`，每边只含该阵营自有的装备。
- **数据链路**：replay-core `WornSkin` / `attributes::worn_skin` → `observe::Inventory.skins` → `types::Player.skins` → codec serde → 前端 `WornSkin` / `wornSkin(player, side, key)`。
- **UI**：涂装画廊标题下显示「本场皮肤 · 磨损 · 模板 · 印花数」，对应涂装卡片带「本场」标；右侧「本场装备」卡片显示并支持「套用本场皮肤」。侧栏装备行带「本场」标，默认筛选「全部装备」（按阵营武器池）。
- **T / CT 分开**：切换阵营时按 `player.skins[side]` 取对应阵营的皮肤；若当前选中的装备不属于该阵营，自动选中该阵营第一件自有装备。玩家选择列表按 T、CT 各自显示装备数与皮肤数，不跨阵营合计。
- **M4A4 修复**：`CWeaponM4A1` 的 `m_OriginalOwnerXuidHigh` 为 -1，且前几条 `m_iAttributeDefinitionIndex` 为空——旧判定把 M4A4 当作非自有、并读不到皮肤。新增 `original_matches` 的低 32 位回退与缺失属性 id 顺序恢复后，renca1 的 CT M4A4（kit 1266 / seed 272.55 / wear 0.1292）可显示也可修改。示例 demo 现读到 10 名玩家共 57 条本场皮肤。
- **截图**：`ui-worn-skins.png`（T 匪方）、`ui-worn-skins-ct.png`（CT 警方）。
- **性能**：`docs/performance-report.md`（把重复的整包回读合并进同一次 walk：导入 44.9→15.4 s，导出 80.3→44.6 s）。

## 十二、round 7 · 保持原三栏布局 + 按阵营武器池

- 撤销上一轮的「本场装备」独立总览页，恢复原来的三栏编辑器布局。
- 侧栏默认筛选恢复为「全部装备」，但按阵营可用武器池过滤：T 匪方显示 AK-47、加利尔 AR、AWP、SSG 08 等，CT 警方显示 M4A1-S、M4A4、USP-S、AWP 等，不再出现 CT 看到 AK、T 看到 M4A1-S 的串阵营显示。
- 本场自有装备仍带「本场」标并显示本场皮肤；点选任意装备后仍可照原界面在涂装画廊换肤。
- **按玩家加载本场皮肤**：`applyWornSkins(draft, player)` 在导入及切换玩家时把该玩家两边自有装备的 WornSkin 写入草稿（kit/seed/wear/stickers）。主标题、画廊当前涂装和右侧本场装备会随玩家变化，不再所有玩家共用同一个预设皮肤。
- 截图：`ui-loadout-restored.png`（T 匪方，含加利尔 AR）、`ui-loadout-restored-ct.png`（CT 警方）。

- **刀具类型补全**：侧栏原「近战与手套 [42, 5030]」只显示一行当前刀（蝴蝶刀）。现拆为「刀具」（全部 20 个刀型 id）与「手套」两组；点选刀行同步 `team.knife`（导出槽位）并支持撤销；非当前刀不计入「参与换肤 / 保留原样」筛选；刀型下拉切换时校验涂装 kit/wear 属于该刀。`src-tauri/src/tests.rs` 新增 20 刀型导出映射测试。截图 `ui-knives-list.png`。
