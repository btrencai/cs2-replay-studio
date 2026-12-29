import { useEffect, useRef, useState } from "react";
import { Check, LayoutGrid, List, Palette, Star } from "lucide-react";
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
import { Picture, SearchBox } from "./common";

type Preview = { finish: Skin; anchor: DOMRect };

function SkinPreview({
  preview,
  weapon,
}: {
  preview: Preview;
  weapon: string;
}) {
  const { finish, anchor } = preview;
  const gap = 10;
  const leftSpace = anchor.left;
  const rightSpace = window.innerWidth - anchor.right;
  const width = Math.min(340, Math.max(leftSpace, rightSpace) - gap * 2);
  const left =
    rightSpace >= leftSpace ? anchor.right + gap : anchor.left - gap - width;
  const height = 236;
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
      style={{ left, top, width, height }}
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
      if (target.isConnected && !target.querySelector(".fallback")) {
        setPreview({ finish, anchor: target.getBoundingClientRect() });
      }
    }, 210);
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
};
export function Gallery({
  item,
  update,
  favorites,
  noIcons,
  view,
  changeView,
  star,
  has,
  source,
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
  const key = (v: number) => item.id + "-" + v;
  const options = g.skins.filter(
    (x) =>
      (!fav || favorites.includes(key(x.id))) &&
      (!group || x.group === group) &&
      matches([x.cn, x.en, x.group, x.family, "#" + x.id].join(" "), query),
  );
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
      </div>
      <div
        className={"scroll gallery " + (grid ? "gallery-grid" : "gallery-list")}
        key={query + "-" + fav + group + grid}
        onScroll={hide}
      >
        {options.map((x) => {
          const active = x.id === finish?.id;
          const isStar = favorites.includes(key(x.id));
          const isWorn = source?.id === item.id && source.worn?.kit === x.id;
          return (
            <div
              className={
                "tile " + (active ? "picked " : "") + (isWorn ? "worn" : "")
              }
              key={x.id}
            >
              <button
                className="paint"
                aria-pressed={active}
                aria-label={`${x.cn}，编号 ${x.id}${active ? "，已选择" : ""}${isWorn ? "，本场使用" : ""}`}
                title={
                  noIcons
                    ? [x.group, x.cn, x.en, "#" + x.id]
                        .filter(Boolean)
                        .join(" · ")
                    : undefined
                }
                onMouseEnter={(event) => {
                  if (!noIcons) show(event.currentTarget, x);
                }}
                onMouseLeave={hide}
                onFocus={(event) => {
                  if (!noIcons && event.currentTarget.matches(":focus-visible"))
                    show(event.currentTarget, x);
                }}
                onBlur={hide}
                onClick={() => {
                  hide();
                  if (!active) update(selectKit(item, x));
                }}
              >
                {grid && (
                  <span className="art">
                    <Picture asset={x.asset} lazy />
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
