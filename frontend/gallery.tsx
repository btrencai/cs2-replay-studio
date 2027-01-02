import {
  memo,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  Check,
  ImageOff,
  LayoutGrid,
  List,
  Palette,
  RefreshCw,
  SlidersHorizontal,
  Star,
} from "lucide-react";
import {
  type Choice,
  type Original,
  type Skin,
  type GalleryView,
  guns,
  skin,
  matches,
  selectKit,
} from "./model";
import { isPictureAssetFailed, Picture, SearchBox } from "./common";

type Preview = { finish: Skin; anchor: DOMRect };
const PREVIEW_GAP = 10;
const PREVIEW_DELAY = 210;

function SkinPreview({
  preview,
  weapon,
}: {
  preview: Preview;
  weapon: string;
}) {
  const { finish, anchor } = preview;
  const gap = PREVIEW_GAP;
  const leftSpace = Math.max(0, anchor.left - gap);
  const rightSpace = Math.max(0, window.innerWidth - anchor.right - gap);
  const width = Math.max(
    0,
    Math.min(340, window.innerWidth - gap * 2, Math.max(leftSpace, rightSpace)),
  );
  // Not enough side room for a floating card: rely on fixed .gallery-current.
  if (width < 160 || window.innerHeight < 200) return null;
  const left = Math.max(
    gap,
    Math.min(
      window.innerWidth - width - gap,
      rightSpace >= leftSpace ? anchor.right + gap : anchor.left - gap - width,
    ),
  );
  const height = Math.min(236, window.innerHeight - gap * 2);
  const top = Math.max(
    gap,
    Math.min(
      window.innerHeight - height - gap,
      anchor.top + (anchor.height - height) / 2,
    ),
  );
  return (
    <div
      className="skin-preview"
      aria-hidden="true"
      style={{ left, top, width }}
    >
      <Picture asset={finish.asset} />
      <strong>
        {finish.group ?? weapon} · {finish.cn}
      </strong>
      <div>
        <span>
          {finish.en} · #{finish.id}
        </span>
        <span>
          磨损 {finish.min} – {finish.max}
        </span>
      </div>
    </div>
  );
}

// Delay until the pointer rests. A single floating preview stays outside
// the scrolling grid, so it cannot move the tile or intercept its click.
function usePreview() {
  const [preview, setPreview] = useState<Preview | null>(null);
  const timer = useRef<number | undefined>(undefined);
  function hide() {
    window.clearTimeout(timer.current);
    setPreview(null);
  }
  function show(target: HTMLButtonElement, finish: Skin) {
    hide();
    timer.current = window.setTimeout(() => {
      if (!target.isConnected || target.querySelector(".fallback")) return;
      const rect = target.getBoundingClientRect();
      const sideSpace =
        Math.max(rect.left, window.innerWidth - rect.right) - PREVIEW_GAP * 2;
      if (sideSpace < 160 || window.innerHeight < 200) return;
      setPreview({ finish, anchor: rect });
    }, PREVIEW_DELAY);
  }
  useEffect(() => {
    function escape(e: KeyboardEvent) {
      if (e.key === "Escape") hide();
    }
    window.addEventListener("keydown", escape);
    window.addEventListener("blur", hide);
    window.addEventListener("resize", hide);
    window.addEventListener("pointerdown", hide);
    return () => {
      window.clearTimeout(timer.current);
      window.removeEventListener("keydown", escape);
      window.removeEventListener("blur", hide);
      window.removeEventListener("resize", hide);
      window.removeEventListener("pointerdown", hide);
    };
  }, []);
  return { preview, show, hide };
}

type GalleryProps = {
  item: Choice;
  update: (x: Choice) => void;
  favorites: string[];
  noIcons: boolean;
  view: GalleryView;
  changeView: (view: GalleryView) => void;
  star: (k: string) => void;
  has?: boolean;
  source?: Original;
  inspectorOpen?: boolean;
  toggleInspector?: () => void;
  iconRetry?: number;
  retryIcons?: () => void;
};
function GalleryView({
  item,
  update,
  favorites,
  noIcons,
  view,
  changeView,
  star,
  has,
  source,
  inspectorOpen,
  toggleInspector,
  iconRetry = 0,
  retryIcons,
}: GalleryProps) {
  const g = guns[item.id],
    s = skin(item);
  const finish = item.keep ? source?.finish : s;
  const name = item.keep ? (source?.name ?? g.name) : (s.group ?? g.name);
  const label = item.keep ? (source?.label ?? "未持有") : s.cn;
  const { preview, show, hide } = usePreview();
  const grid = !noIcons && view === "grid";
  const [query, setQuery] = useState("");
  const [group, filter] = useState("");
  const [fav, toggle] = useState(false);
  const [failedAssets, setFailedAssets] = useState<Set<string>>(
    () => new Set(),
  );
  useEffect(() => {
    setFailedAssets(new Set());
  }, [iconRetry]);
  const [rovingId, setRovingId] = useState<number | null>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const deferredQuery = useDeferredValue(query);
  const options = useMemo(
    () =>
      g.skins.filter(
        (x) =>
          (!fav || favorites.includes(item.id + "-" + x.id)) &&
          (!group || x.group === group) &&
          matches(
            [x.cn, x.en, x.group, x.family, "#" + x.id].join(" "),
            deferredQuery,
          ),
      ),
    [g.skins, item.id, fav, favorites, group, deferredQuery],
  );
  const key = (v: number) => item.id + "-" + v;
  const rovingTarget = options.some((o) => o.id === rovingId)
    ? rovingId
    : (options.find((o) => o.id === finish?.id) ?? options[0])?.id;
  function onGridKeyDown(e: React.KeyboardEvent<HTMLDivElement>) {
    const keys = [
      "ArrowRight",
      "ArrowLeft",
      "ArrowDown",
      "ArrowUp",
      "Home",
      "End",
    ];
    if (!keys.includes(e.key) || !options.length) return;
    const container = gridRef.current;
    const tile = (e.target as HTMLElement).closest(".tile");
    if (!container || !tile) return;
    const tiles = Array.from(container.querySelectorAll(".tile"));
    const index = tiles.indexOf(tile);
    if (index < 0) return;
    const columns = Math.max(
      1,
      getComputedStyle(container)
        .gridTemplateColumns.split(/\s+/)
        .filter(Boolean).length || 1,
    );
    let next = index;
    if (e.key === "Home") next = 0;
    else if (e.key === "End") next = options.length - 1;
    else if (e.key === "ArrowRight")
      next = Math.min(options.length - 1, index + 1);
    else if (e.key === "ArrowLeft") next = Math.max(0, index - 1);
    else if (e.key === "ArrowDown")
      next = Math.min(options.length - 1, index + columns);
    else if (e.key === "ArrowUp") next = Math.max(0, index - columns);
    e.preventDefault();
    hide();
    setRovingId(options[next].id);
    container.querySelectorAll<HTMLButtonElement>(".paint")[next]?.focus();
  }
  return (
    <main className="main">
      <div className="gallery-title">
        <h1>
          {name}
          {finish && <> · {label}</>}
        </h1>
        {finish && <span>#{finish.id}</span>}
        {item.keep && source && !finish && <span>{label}</span>}
        {has === false && (
          <span className="plan-only" title="未持有的装备只会保存到配置">
            仅保存配置
          </span>
        )}
      </div>
      <div className="gallery-current" aria-label="当前涂装预览">
        {finish && (
          <div className="gallery-current-art">
            {!noIcons && finish.asset ? (
              <Picture
                key={iconRetry}
                asset={finish.asset}
                label={label || name}
                variant="compact"
              />
            ) : (
              <span className="fallback">
                <ImageOff aria-hidden="true" />
                <span>{label || name}</span>
              </span>
            )}
          </div>
        )}
        <div className="gallery-current-info">
          <strong>{label || name}</strong>
          {label && name !== label && (
            <span className="current-weapon">{name}</span>
          )}
          <div className="gallery-current-meta">
            {finish && <span className="current-id">#{finish.id}</span>}
            {finish && (
              <span>
                磨损 {finish.min} – {finish.max}
              </span>
            )}
            <span
              className={"current-state" + (has === false ? " plan-only" : "")}
              title={
                has === false
                  ? "本场未持有，仅保存到配置"
                  : "本场持有，可随回放导出"
              }
            >
              {has === false ? "仅配置" : "本场"}
            </span>
          </div>
        </div>
      </div>
      <div className="gallery-head line">
        {item.id === 5030 ? (
          <select
            className="glove-filter"
            aria-label="选择手套类型"
            value={group}
            onChange={(e) => filter(e.target.value)}
          >
            <option value="">全部手套</option>
            {Array.from(new Set(g.skins.map((v) => v.group))).map((x) => (
              <option key={x}>{x}</option>
            ))}
          </select>
        ) : (
          <h2>
            <Palette />
            涂装
          </h2>
        )}
        <span className="count" aria-live="polite" aria-atomic="true">
          {options.length} 款
        </span>
        <SearchBox hint="搜索名称或编号" value={query} change={setQuery} />
        <button
          className={"square " + (fav ? "favorite" : "")}
          title="仅看收藏"
          aria-label="仅看收藏"
          aria-pressed={fav}
          onClick={() => toggle(!fav)}
        >
          <Star fill={fav ? "currentColor" : "none"} />
        </button>
        <div className="gallery-switch" role="group" aria-label="涂装显示方式">
          <button
            aria-label="图片模式"
            title={
              noIcons ? "未找到本地库存图片，请检查 CS2 游戏目录" : "图片模式"
            }
            disabled={noIcons}
            aria-pressed={grid}
            onClick={() => changeView("grid")}
          >
            <LayoutGrid />
          </button>
          <button
            aria-label="列表模式"
            title="列表模式"
            aria-pressed={!grid}
            onClick={() => changeView("list")}
          >
            <List />
          </button>
        </div>
        {toggleInspector && (
          <button
            type="button"
            className={
              "square inspector-toggle" + (inspectorOpen ? " active" : "")
            }
            aria-label={inspectorOpen ? "收起外观设置" : "展开外观设置"}
            title={inspectorOpen ? "收起外观设置" : "展开外观设置"}
            aria-expanded={inspectorOpen}
            aria-controls="details-pane"
            onClick={toggleInspector}
          >
            <SlidersHorizontal />
          </button>
        )}
      </div>
      {noIcons && (
        <div className="gallery-no-icons" role="note">
          <ImageOff aria-hidden="true" />
          <span>未找到本地图片，已使用列表模式</span>
          {retryIcons && (
            <button
              type="button"
              className="text"
              onClick={retryIcons}
              title="重新检查本地库存图片并重新加载预览"
            >
              <RefreshCw />
              重试
            </button>
          )}
        </div>
      )}
      <div
        className={"scroll gallery " + (grid ? "gallery-grid" : "gallery-list")}
        onScroll={hide}
        ref={gridRef}
        role="group"
        aria-label="涂装列表"
        onKeyDown={onGridKeyDown}
      >
        {options.map((x) => {
          const active = x.id === finish?.id;
          const isStar = favorites.includes(key(x.id));
          const isWorn = source?.id === item.id && source.worn?.kit === x.id;
          const imgFailed =
            grid &&
            (failedAssets.has(x.asset) || isPictureAssetFailed(x.asset));
          const isTabStop = x.id === rovingTarget;
          return (
            <div
              className={
                "tile " +
                (active ? "picked " : "") +
                (isWorn ? "worn " : "") +
                (imgFailed ? "no-art" : "")
              }
              key={x.id}
            >
              <button
                className="paint"
                tabIndex={isTabStop ? 0 : -1}
                aria-pressed={active}
                aria-label={`${x.cn}，编号 ${x.id}${active ? "，已选择" : ""}${isWorn ? "，本场使用" : ""}`}
                title={
                  noIcons || imgFailed
                    ? [x.group, x.cn, x.en, "#" + x.id]
                        .filter(Boolean)
                        .join(" · ")
                    : undefined
                }
                onMouseEnter={(event) => {
                  if (!noIcons && !imgFailed) show(event.currentTarget, x);
                }}
                onMouseLeave={hide}
                onFocus={(event) => {
                  if (
                    !noIcons &&
                    !imgFailed &&
                    event.currentTarget.matches(":focus-visible")
                  )
                    show(event.currentTarget, x);
                }}
                onBlur={hide}
                onClick={() => {
                  hide();
                  setRovingId(x.id);
                  if (!active) update(selectKit(item, x));
                }}
              >
                {grid && !imgFailed && (
                  <span className="art">
                    <Picture
                      key={iconRetry}
                      asset={x.asset}
                      lazy
                      variant="compact"
                      onFail={() =>
                        setFailedAssets((prev) =>
                          prev.has(x.asset) ? prev : new Set(prev).add(x.asset),
                        )
                      }
                    />
                  </span>
                )}
                <span className="caption">
                  <strong>
                    {!grid && !group && x.group ? x.group + " · " : ""}
                    {x.cn}
                  </strong>
                  {isWorn && <em className="worn-tag">本场</em>}
                  <small>#{x.id}</small>
                </span>
                {active && (
                  <span className="check" aria-hidden="true">
                    <Check />
                  </span>
                )}
              </button>
              <button
                className={"save-star " + (isStar ? "favorite" : "")}
                tabIndex={isTabStop ? 0 : -1}
                aria-label={(isStar ? "取消收藏 " : "收藏 ") + x.cn}
                title={isStar ? "取消收藏" : "收藏"}
                onClick={() => star(key(x.id))}
              >
                <Star fill={isStar ? "currentColor" : "none"} />
              </button>
            </div>
          );
        })}
        {!options.length && (
          <div className="empty" role="status">
            <p>
              {fav
                ? "没有符合条件的收藏，点击涂装上的星标添加。"
                : "没有匹配的涂装。"}
            </p>
            <button
              className="text"
              onClick={() => {
                toggle(false);
                filter("");
                setQuery("");
              }}
            >
              查看全部涂装
            </button>
          </div>
        )}
      </div>
      {preview && <SkinPreview preview={preview} weapon={g.name} />}
    </main>
  );
}

export const Gallery = memo(GalleryView);
