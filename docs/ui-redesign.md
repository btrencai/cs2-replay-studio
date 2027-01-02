# UI 现状与一致性说明（CS2 Replay Studio）

本文只描述当前界面结构与本轮（基于 `4e4d2fd` 审计报告的四轮修复）最终落地的视觉/交互基准。旧版历史截图已移入 `docs/archive/old-ui/`（`4e4d2fd` 之前的各轮旧版截图，**不是当前基准**）。

## 1. 设计基线

- **产品名与品牌**：CS2 Replay Studio；默认主题为浅色 `light`（`localStorage` 键 `yingcai-theme` 缓存上次选择防闪烁），保留深色 `dark`。强调色为品牌蓝系（`clean.css` 中浅色 `--primary: #1861da`、深色 `--primary: #69aaff`），暖/冷色仅用于 T/CT 阵营语义。
- **窗口骨架**：`--bar: 62px`（低高度 ≤700px 为 `54px`，≤640px 为 `auto` 允许顶栏换行不裁切）、`--foot: 0px`（无底部状态栏）、`--control: 30px`、`--row-h: 34px`（装备行固定舒适高度，列表内部滚动，不再按 17 行硬算）。
- **主题 token**：`.workspace[data-theme="light" | "dark"]` 统一提供表面色、文字、边框、`--green/--lime/--yellow/--orange/--danger` 语义色和 `--logo-*` Logo 色板。

## 2. CSS 层级与来源约定

按 `main.tsx` 引入顺序，每层职责单一：

1. `frontend/style.css`（层级 1 · 基础骨架）：默认变量初值、元素重置、按钮/输入基础样式、`.scroll` 与通用 flex/文本工具类、基础 grid 骨架。
2. `frontend/panels.css`（层级 2 · 组件结构）：Inspector、印花槽、弹窗、表单、配置库、结果页的内部排布与基础样式，不定义最终主题覆盖或 `.panes` 最终列宽。
3. `frontend/clean.css`（层级 3 · 最终视觉与响应式，最后加载）：唯一主题色 token、控件最终尺寸、桌面 `.panes` 列宽（`40px + 装备栏 + minmax(0,1fr) + 右栏`）与全部响应式断点的最终来源。

本轮已删除确认零引用的选择器规则（`.group`、`.weapon-name`、`.map`、`.divider`、`.filter-text`、`.keep-hint`、`.no-icons`、`.theme-end`、`.vacant`、`.add` 及 `panels.css` 旧 `.panes` 媒体列宽与 26px 主题按钮覆盖），保留动态生成的类（`side-2/3`、`swatch` 颜色变体、lucide 自动类）。

## 3. 各界面现状

### 欢迎页（未载入回放）

- 顶栏为品牌 Logo + 名称、主题切换、版本更新入口与原生窗口控制（仅 Tauri 内显示）。
- 居中 `.welcome-card`：「导入回放」标题与导入按钮（`.welcome-open`），下方三步中文流程（①选择玩家与装备 ②换涂装、调磨损与印花 ③导出新 DEM）及「只导出本场自有装备修改；原回放与游戏目录保持不变」说明；主按钮是唯一蓝色强调动作。
- **非 Tauri 浏览器预览**：卡片标题旁显示「界面预览」badge，导入按钮禁用且常显原因说明（附开发 `?preview=editor` 提示），不再伪装成可导入本地文件。
- **低高度兜底**：`.welcome` 设 `min-height: 0; overflow: auto`；`max-height: 600px` 压缩导入区高度，`max-height: 500px` 顶部对齐并去掉大底 padding，导入入口始终可看到或滚动到达。

### 顶栏与快捷 rail

- 载入回放后顶栏含：当前玩家按钮（切换玩家弹窗）、保存状态文本（失败为 danger）、撤销（Ctrl+Z）、主题切换、保存配置（Ctrl+S）、导出 DEM（`.export-wrap` 内常显「可导出修改 N 项」，0 项时显示「请先修改本场持有的装备，仅配置修改不计入」；按钮用 `aria-disabled` + `data-disabled` + 点击守卫而非不可聚焦的 `disabled`，`aria-describedby` 关联说明）。
- 左侧 rail（36px 圆角按钮）：导入回放改用 `FileUp` 图标（与目录 `FolderOpen` 区分），依次为切玩家、配置库，加分隔线 `.rail-divider` 后是打开回放目录，底部为版本更新；rail 按钮带 hover 与 `:focus-visible` 同样可见的自定义 tooltip（避免与原生 `title` 双弹）。窄屏按断点收起，不重复常驻。

### 三栏编辑器与窄屏响应式

- **左栏装备（`.sidebar`）**：T/CT 切换、`SearchBox` 装备搜索（本地 query 过滤名称/涂装名/枪名，显示「匹配 X / Y 件」，空结果有「清除筛选」按钮）；装备行固定 `var(--row-h)`（34px）在 `.gear-list` 内滚动；未 `keep` 显示「已改」徽标、本场未持有显示「仅配置」徽标，6px 蓝点仅作视觉辅助，`sr-only` 文本向读屏播报状态；选中行除底色外有 3px 左侧内嵌竖条与加粗字重（非仅靠颜色）。`React.memo` + 自定义比较器使拖动磨损滑杆时左栏不重复渲染。
- **中栏涂装（`.main`）**：
  - 标题下方固定紧凑 `.gallery-current`（高约 76px）：当前涂装小图（缺失或失败时降级为图标+名称文字）+ 涂装名/系列、编号、磨损范围及「本场 / 仅配置」徽标，不依赖悬停。
  - `.gallery-head` 下无本地图片时**常显**「未找到本地图片，已使用列表模式」说明与「重试」按钮（重试只读检查图标数并清理失败缓存，不覆盖内存草稿）。图片模式按钮在无图时禁用。
  - 网格模式用卡片图+名称；列表模式（`.gallery-list`）为**单列一行一款**，固定名称（省略号+完整 aria-label）、「本场」列、`#编号` 等宽 12px 列和右侧收藏列。单张图加载失败只隐藏该卡空图区并保留名称文字，绝不升级成整页占位。
  - 键盘：`.paint` 使用 roving tabindex（整个网格仅一个 Tab 停点），方向键按实际列数移动、Home/End 到首尾，Tab 进入同卡星标后再次 Tab 离开网格，方向键焦点移动复用现有浮层预览逻辑。
  - 悬停/焦点浮层 `.skin-preview` 延迟 210ms，宽度先 `Math.max(0, …)` 计算，CSS `width: min(var(--preview-w), calc(100vw - 20px))`、`height: var(--preview-h)`、`max-height: calc(100dvh - 20px)`；侧向空间不足 160px 或高度不足时不显示浮层，由 `.gallery-current` 兜底。
- **右栏（`.details`）**：`flex` 纵向约束、无 `100%-103px` 扣除；`.inspector`（`aria-label="外观设置"`）`flex: 1 1 auto; min-height: 0; max-height: none`，内部 `.settings` 独立滚动而底部「复制到…」按钮固定可达；下方「本场可换肤」「修改 N 项 · 可导出 M 项」两个 `.changes` 各有 `aria-labelledby` 稳定标题 id、`max-height: 30%` 和独立滚动 `.scroll`；两个清单按钮都有 `aria-current` 与选中样式。
  - 磨损等级 `<select>` 使用 `data-grade="0..4"` 映射 `--green/--lime/--yellow/--orange/--danger`（无内联色）；滑杆渐变按 0–1 绝对阈值裁到 `s.min/s.max`，两端常显真实 min/max。
  - 印花：已填槽保留详情行（编辑/移除按钮均 ≥32px），未填槽始终归入 `.empty-slots` 编号 1–5 的 30px 紧凑条，不改五槽语义；≥32×32 收藏星标与 ≥36×36 主图标按钮扩大透明命中区，焦点环内缩不被卡片裁切。
- **响应式断点**：
  - ≤1060px：压缩列宽与顶栏间距。
  - ≤900px：三列「rail + 装备栏 + 涂装栏」；`.details` 默认收起为右侧悬浮抽屉（App 本地 `inspectorOpen` state），`.gallery-head` 工具行入口按钮开合，抽屉有标题栏和关闭按钮。
  - ≤640px：rail 隐藏并收进顶栏 `.top-quick`（导入 `FileUp`、切玩家、配置库），顶栏 `--bar: auto` 允许换行且保留主题、保存、导出与窗口控制；装备栏移到顶部为紧凑横向滚动选择区（T/CT 分段、搜索框、横向武器卡）。

## 4. 反馈、弹窗、无障碍与性能

- **通知**：`notify(text, kind)` 分 `success` / `error`。成功带 `CheckCircle2`、2.3s 自动消失；错误带 `CircleAlert`、`.toast.error`、`role="alert"`（`aria-live="assertive"`）持续显示，提供关闭按钮并在下一次导入/导出/修改时清除，保存失败同时保留在顶栏 `.save-status`。
- **错误恢复弹窗**：按来源（`import` / `export` / `config` / `other`）显示中文可读摘要（`role="alert"`）与折叠的「技术细节」（原始报错）；提供「重试导入」（带路径时）/「重新选择文件」/「重试导出」真实重跑对应流程，未成功前绝不显示成功 toast。
- **统一确认 Modal**：移除所有 `window.confirm`。导入覆盖草稿弹「覆盖当前草稿确认」（按钮「继续编辑」默认聚焦 /「放弃并导入」）；关闭前保存失败的放弃确认通过 `closeGuard` 的异步 `confirmDiscard` 适配接入同一 `Modal`（「继续编辑」/「放弃保存并退出」，Esc 或遮罩点击一律不丢弃）。`Modal` 通过 `createPortal` 挂载到 `.workspace` 下（避开窄屏 `display: none` 抽屉导致 top-layer 弹窗 0×0 折叠，同时保留主题变量继承）。
- **更新检查**：状态区分 `info` / `success` / `error`；失败用 `role="alert"` 并附「仅更新检查需要网络，本地编辑不受影响」；按钮带 `aria-busy` 与 `.spin` 旋转图标，`prefers-reduced-motion` 下显式停止旋转。
- **强制对比度**：`@media (forced-colors: active)` 使用 `Highlight / HighlightText / ButtonBorder` 表达选中、边框与焦点环，配合原有 `aria-pressed` / `aria-current` 非颜色语义。
- **Logo 与 favicon**：`Logo.tsx` 的颜色改由 `--logo-bg/--logo-edge/--logo-primary/--logo-accent/--logo-mark` token 提供（品牌蓝主色、受控橙色辅助），`frontend/logo.svg` favicon 同步品牌蓝 `#2563EB` 配色。
- **性能与缓存**：`edits / available / source / options` 用 `useMemo`，装备与涂装搜索用 `useDeferredValue`，关键回调 `useCallback` 稳定，`Sidebar`（自定义比较）与 `Gallery` 用 `React.memo`。印花选择器去掉 `key={q}`，按印花 id 稳定 key 复用节点并在延迟查询变化时 `scrollTo(0,0)`。`Picture` 带 `decoding="async"` 与模块级会话内失败 asset `Set`（切换装备切回不再重发已知失败请求；手动重试 `clearFailedPictureCache()` 才清除）。

## 5. 四轮修复摘要（P0–P2）

- **Round 1（P0-1~6）**：固定紧凑当前涂装预览；≤900 / ≤640 断点与 Inspector 抽屉；右栏 flex 约束与独立滚动；带 `kind` 的错误 toast 不再伪装成功；导出 0 项原因常显与 `aria-describedby` 点击守卫；低高度 Welcome 滚动兜底。
- **Round 2（P1-1~8）**：`Picture` compact/text 降级与单图失败隐藏空 art、无图常显说明+重试；未填印花槽 `.empty-slots` 紧凑条；左栏装备搜索；真正单列列表模式；按绝对阈值裁切的磨损渐变与两端数值；「已改/仅配置」徽标与 sr-only；「修改 N 项 · 可导出 M 项」计数统一；涂装网格 roving tabindex 键盘导航。
- **Round 3（P1-9~17）**：≥32/≥36 点击目标；字号 ≥12px 与等宽编号；弹窗窄屏自适应（含 Modal portal 修复）；Welcome 三步流程；带来源摘要、折叠技术细节与真实重试的错误弹窗；更新状态分级与 `aria-busy`/减动效；`useMemo`/延迟搜索/`memo` 隔离左栏重渲染；印花搜索节点复用；`Modal` 异步确认替代原生 `window.confirm`。
- **Round 4（P2-1~12）**：CSS 三层职责注释与死规则清理；`--row-h/--preview-w/--preview-h` token 化、移除 17 行硬算；磨损 select `data-grade` 映射主题色并移除内联色数组；浮层宽度防负、低高度收缩与空间不足不显示；Inspector/清单地标与 `aria-labelledby`；修改清单 `aria-current`；rail 改 `FileUp` + 分隔线 + 焦点可见 tooltip；`forced-colors` 适配；Logo `--logo-*` token 与 favicon 统一；非 Tauri Welcome「界面预览」标识与禁用导入；更新本文档、归档旧截图与补拍现行截图；失败图片会话级缓存。

## 6. 当前基准截图

以下截图基于现行代码，在 headless Edge 中通过开发预览（`?preview=editor`）与 Welcome 页面实拍（非浏览器外框）。由于测试环境无本地 CS2 库存图标目录，画廊展示的是真实的「未找到本地图片，已使用列表模式」文字列表与 `.gallery-current` 文字降级，弹窗为真实组件渲染。

- 欢迎页（浅色）：![欢迎页浅色](ui-current-welcome-light.png)
- 欢迎页（深色，品牌蓝 Logo 与主题切换）：![欢迎页深色](ui-current-welcome-dark.png)
- 低高度欢迎页（800×360，可滚动且导入区直接可见）：![低高度欢迎页](ui-current-welcome-low.png)
- 编辑器（1440×900 浅色）：![编辑器浅色](ui-current-editor-light.png)
- 编辑器（1440×900 深色）：![编辑器深色](ui-current-editor-dark.png)
- 编辑器（938×519 低高度）：![编辑器低高度](ui-current-editor-938x519.png)
- 选择玩家弹窗（portal 后的原生 modal dialog）：![弹窗](ui-current-dialog.png)

## 7. 验证口径

- 类型检查 `tsc --noEmit`、生产构建 `vite build`、Prettier 格式检查全部通过。
- 若环境有 Bun，运行 `bun run test`（仓库测试基于 `bun:test`）；本工作机无 Bun 时，可用 Node loader 与 `bun:test` 断言 shim 运行全部 5 个 `frontend/*.test.js`（另加 `closeGuard` 异步 `confirmDiscard` 用例），真实 `bun run test` 交 CI 复核。
- 视觉与交互回归使用 Vite dev 预览 + headless Edge CDP 脚本，覆盖 1440×900 亮/暗、938×519、≤900 抽屉、≤640 顶部装备区与顶栏、低高度 Welcome、无图/部分图失败、0/1/5 印花、仅配置 N≠M、roving 方向键/Tab、印花连续搜索节点复用、滑杆期间左栏 0 次渲染、确认弹窗、导入/导出错误恢复、更新状态与 reduced-motion、`forced-colors`、Logo/favicon 与 320–640px 弹窗无横向溢出。
