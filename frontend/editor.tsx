import { useState } from "react";
import {
  Check,
  ChevronDown,
  Copy,
  Dices,
  Maximize2,
  RotateCcw,
  SlidersHorizontal,
  Star,
  ShieldCheck,
} from "lucide-react";
import {
  type Side,
  type Player,
  type Team,
  type Choice,
  type WornSkin,
  sides,
  other,
  sideName,
  guns,
  groups,
  equipped,
  skin,
  owned,
  wornSkin,
  sideAvailable,
  matches,
  isKnife,
  knives,
  standard,
  levels,
  wearLabels,
  wearClass,
  clamp,
  selectKit,
} from "./model";
import { Modal, Picture, SearchBox, Numeric } from "./common";
import { Stickers } from "./stickers";

type SidebarProps = {
  team: Team;
  side: Side;
  player?: Player;
  selectSide: (s: Side) => void;
  id: number;
  select: (id: number) => void;
};
export function Sidebar({
  team,
  side,
  player,
  selectSide,
  id,
  select,
}: SidebarProps) {
  const [query, find] = useState("");
  const [collapsed, toggle] = useState<string[]>([]);
  const [filter, setFilter] = useState(0);
  const [menu, open] = useState(false);
  const filters = ["全部装备", "本场自有", "参与换肤", "保留原样"];
  const list = groups.map(([group, ids]) => {
    const items = ids.filter((key) => {
      const p = equipped(team, key),
        g = guns[p.id],
        s = skin(p);
      const inactiveKnife = isKnife(key) && key !== team.knife;
      if (
        (filter === 0 && !sideAvailable(side, key)) ||
        (filter === 1 && !owned(player, side, key)) ||
        (filter === 2 && (p.keep || inactiveKnife)) ||
        (filter === 3 && (!p.keep && !inactiveKnife))
      )
        return false;
      return matches(
        [
          group,
          g.name,
          g.id,
          s.cn,
          s.en,
          s.group,
          isKnife(key) ? "刀 knife" : "",
        ].join(" "),
        query,
      );
    });
    if (!items.length) return null;
    const shown = !!query || !collapsed.includes(group);
    return (
      <section className="equip-group" key={group}>
        <button
          className="group"
          aria-expanded={shown}
          aria-label={`${group}，${items.length} 项装备`}
          title={query ? "退出搜索并返回分组" : shown ? "折叠分组" : "展开分组"}
          onClick={() => {
            if (query) {
              find("");
              return;
            }
            toggle(
              shown
                ? [...collapsed, group]
                : collapsed.filter((k) => k !== group),
            );
          }}
        >
          <span>
            {group}
            <small>{items.length}</small>
          </span>
          <ChevronDown />
        </button>
        {shown &&
          items.map((key) => {
            const p = equipped(team, key),
              g = guns[p.id],
              s = skin(p);
            const w = wornSkin(player, side, key);
            return (
              <button
                key={key}
                className={"weapon " + (id === key ? "chosen" : "")}
                onClick={() => select(key)}
                aria-pressed={id === key}
                title={
                  g.name +
                  " · " +
                  (p.keep ? "保留原皮肤" : s.cn) +
                  (player
                    ? owned(player, side, key)
                      ? " · 本场自有"
                      : " · 本场未拥有"
                    : "")
                  + (w ? ` · 本场皮肤 #${w.kit}` : "")
                }
              >
                <span className={"thumb " + shape(p.id)}>
                  <Picture asset={s.asset} lazy />
                </span>
                <span className="weapon-name">
                  <strong>{s.group ?? g.name}</strong>
                  <small>{p.keep ? "保留原皮肤" : s.cn}</small>
                </span>
                {w && (
                  <span
                    className="worn-pill"
                    title={`本场皮肤 #${w.kit} · 磨损 ${w.wear.toFixed(4)} · 模板 ${Math.round(w.seed)}`}
                  >
                    本场
                  </span>
                )}
                {player && owned(player, side, key) && (
                  <span
                    className="owns"
                    role="img"
                    aria-label="本场自有"
                    title="本场自有"
                  />
                )}
              </button>
            );
          })}
      </section>
    );
  });
  return (
    <aside className="sidebar">
      <div className="side-tools">
        <div className="segmented">
          {sides.map((s) => (
            <button
              key={s}
              className={"side-" + s}
              aria-pressed={side === s}
              onClick={() => selectSide(s)}
            >
              <b>{s === 2 ? "T" : "CT"}</b>
              {sideName(s)}
            </button>
          ))}
        </div>
        <div className="line">
          <SearchBox hint="搜索装备" value={query} change={find} />
          <button
            className={"square " + (filter ? "active" : "")}
            title={"筛选 · " + filters[filter]}
            aria-label={"筛选装备，当前为" + filters[filter]}
            aria-haspopup="dialog"
            aria-pressed={!!filter}
            onClick={() => open(true)}
          >
            <SlidersHorizontal />
          </button>
        </div>
        {!!filter && (
          <button
            onClick={() => setFilter(0)}
            className="text filter-text"
            aria-label="清除装备筛选"
          >
            {filters[filter]} · 显示全部
          </button>
        )}
      </div>
      <div className="gear-list scroll">
        {list.some(Boolean) ? (
          list
        ) : (
          <div className="empty" role="status">
            <p>没有匹配的装备</p>
            <button
              className="text"
              onClick={() => {
                find("");
                setFilter(0);
              }}
            >
              清除筛选
            </button>
          </div>
        )}
      </div>
      {menu && (
        <Modal title="筛选装备" close={() => open(false)} styleName="small">
          {filters.map((label, i) => (
            <button
              key={i}
              disabled={!player && i === 1}
              className="option"
              aria-pressed={i === filter}
              onClick={() => {
                setFilter(i);
                open(false);
              }}
            >
              {label}
              {i === 1 && !player ? " · 需先导入回放" : ""}
              {i === filter && <Check />}
            </button>
          ))}
        </Modal>
      )}
    </aside>
  );
}
function shape(id: number) {
  if (isKnife(id)) return "knife";
  if (id === 5030) return "glove";
  return [1, 2, 3, 4, 30, 31, 32, 36, 61, 63, 64, 17, 19, 26, 34].includes(id)
    ? "compact"
    : "long";
}
type GalleryProps = {
  item: Choice;
  update: (x: Choice) => void;
  favorites: string[];
  star: (k: string) => void;
  has?: boolean;
  worn?: WornSkin;
};
export function Gallery({
  item,
  update,
  favorites,
  star,
  has,
  worn,
}: GalleryProps) {
  const g = guns[item.id],
    s = skin(item);
  const wornDef = worn ? g.skins.find((x) => x.id === worn.kit) : undefined;
  const [expanded, expand] = useState(false);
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
  const title = (
    <div className="stage-title">
      <div>{s.group ?? g.name}</div>
      <h1>
        {s.cn} <span>#{s.id}</span>
      </h1>
      {worn && (
        <p className="worn-line">
          本场皮肤{"　"}
          <strong>{wornDef ? wornDef.cn : "#" + worn.kit}</strong>
          <span>磨损 {worn.wear.toFixed(4)}</span>
          <span>模板 {Math.round(worn.seed)}</span>
          {worn.stickers.length > 0 && <span>印花 {worn.stickers.length} 枚</span>}
        </p>
      )}
    </div>
  );
  const picture = (
    <div className={"hero " + shape(item.id)}>
      <Picture asset={s.asset} label="未找到本地预览图" />
    </div>
  );
  return (
    <main className="main">
      <div className="stage">
        {title}
        <button
          aria-label="放大预览"
          title="放大预览"
          className="expand icon"
          onClick={() => expand(true)}
        >
          <Maximize2 />
        </button>
        {picture}
        {(item.keep || has === false) && (
          <span className="skipped">
            <ShieldCheck />
            {item.keep ? "已保留原皮肤" : "本场该阵营未拥有"}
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
          <h2>选择涂装</h2>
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
      </div>
      <div className="scroll gallery" key={query + "-" + fav + group}>
        {options.map((x) => {
          const active = x.id === s.id;
          const isStar = favorites.includes(key(x.id));
          const isWorn = worn?.kit === x.id;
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
                title={(x.group ? x.group + " · " : "") + x.en + " · #" + x.id}
                onClick={() => update(selectKit(item, x))}
              >
                <span className={"art " + shape(item.id)}>
                  <Picture asset={x.asset} lazy />
                </span>
                <span className="caption">
                  <strong>{x.cn}</strong>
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
      {expanded && (
        <Modal
          title={(s.group ?? g.name) + " · " + s.cn}
          close={() => expand(false)}
          styleName="zoom"
        >
          <div className="stage">{picture}</div>
          <p className="hint">
            本地库存图 · #{s.id} · 可用磨损 {s.min} – {s.max} ·
            印花和磨损效果请在回放中查看
          </p>
        </Modal>
      )}
    </main>
  );
}
type InspectorProps = {
  item: Choice;
  team: Team;
  side: Side;
  update: (x: Choice) => void;
  copy: () => void;
  worn?: WornSkin;
};
export function Inspector({ item, team, side, update, copy, worn }: InspectorProps) {
  const s = skin(item);
  const g = guns[item.id];
  const wornDef = worn ? g.skins.find((x) => x.id === worn.kit) : undefined;
  const change = (patch: Partial<Choice>) => update({ ...item, ...patch });
  const grade = wearClass(item.wear);
  const knife = isKnife(item.id);
  const colors = [
    "var(--green)",
    "var(--lime)",
    "var(--yellow)",
    "var(--orange)",
    "var(--danger)",
  ];
  return (
    <aside className="inspector">
      <div className="scroll settings">
        <div className="section-title">
          <h2>外观设置</h2>
          <button
            className="push subtle"
            title="重置当前装备的涂装、磨损、模板和印花"
            aria-label={`重置 ${s.cn} 的外观设置`}
            onClick={() => update(standard(guns[item.id]))}
          >
            <RotateCcw />
            重置
          </button>
        </div>
        {worn && (
          <section className="worn-card" aria-label="本场装备">
            <div className="worn-head">
              <span>本场装备</span>
              {wornDef && (
                <button
                  type="button"
                  className="text worn-apply"
                  onClick={() =>
                    change({
                      kit: worn.kit,
                      seed: Math.round(worn.seed),
                      wear: worn.wear,
                      stickers: item.id >= 500 ? null : worn.stickers,
                      keep: false,
                    })
                  }
                >
                  套用本场皮肤
                </button>
              )}
            </div>
            <p className="worn-name">
              {wornDef ? wornDef.cn : "#" + worn.kit} <span>#{worn.kit}</span>
            </p>
            <p className="worn-meta">
              磨损 {worn.wear.toFixed(4)} · 模板 {Math.round(worn.seed)}
              {worn.stickers.length > 0 && ` · 印花 ${worn.stickers.length} 枚`}
            </p>
          </section>
        )}
        <div className="keep line">
          <label htmlFor="keep">保留原皮肤</label>
          <button
            className="switch push"
            id="keep"
            role="switch"
            aria-checked={item.keep}
            aria-label="保留原皮肤"
            onClick={() => change({ keep: !item.keep })}
          >
            <span />
          </button>
        </div>
        <fieldset disabled={item.keep}>
          {knife && (
            <label className="line model">
              刀型
              <select
                className="push"
                aria-label="选择刀型"
                value={item.id}
                onChange={(e) => {
                  const id = Number(e.target.value);
                  const target = team.picks[id] ?? standard(guns[id]);
                  const valid =
                    guns[id].skins.find((s) => s.id === target.kit) ??
                    guns[id].skins[0];
                  update({
                    ...target,
                    kit: valid.id,
                    wear: clamp(target.wear, valid.min, valid.max),
                    keep: false,
                  });
                }}
              >
                {knives.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          <div className="line wear">
            <label htmlFor="quality">磨损</label>
            <select
              id="quality"
              aria-label="磨损等级"
              className="push"
              value={grade}
              style={{ color: colors[grade] }}
              onChange={(e) => {
                const i = Number(e.target.value);
                change({
                  wear: clamp(
                    levels[i] + 0.008,
                    Math.max(levels[i], s.min),
                    Math.min(s.max, levels[i + 1] - 0.000001),
                  ),
                });
              }}
            >
              {wearLabels.map((x, i) => (
                <option
                  key={x}
                  value={i}
                  disabled={levels[i] > s.max || levels[i + 1] <= s.min}
                >
                  {x}
                </option>
              ))}
            </select>
            <Numeric
              label="磨损值"
              min={s.min}
              max={s.max}
              step={0.001}
              value={item.wear}
              change={(wear) => change({ wear })}
            />
          </div>
          <input
            type="range"
            className="wear-bar"
            min={s.min}
            max={s.max}
            step={0.000001}
            title={"可用磨损 " + s.min + " – " + s.max}
            aria-label="磨损滑杆"
            value={item.wear}
            onChange={(e) => change({ wear: Number(e.target.value) })}
          />
          <div className="line seed">
            <label>模板</label>
            <Numeric
              label="模板编号"
              min={0}
              max={1000}
              value={item.seed}
              change={(seed) => change({ seed })}
            />
            <button
              title="随机模板"
              aria-label="随机模板"
              className="square"
              onClick={() =>
                change({
                  seed:
                    (item.seed + 1 + Math.floor(Math.random() * 1000)) % 1001,
                })
              }
            >
              <Dices />
            </button>
          </div>
          {item.id < 500 ? (
            <Stickers
              items={item.stickers}
              update={(stickers) => change({ stickers })}
            />
          ) : (
            <div className="specs">
              <h2>{knife ? "刀具" : "手套"}信息</h2>
              <p>{s.group ?? guns[item.id].name}</p>
              <p>{s.en}</p>
              <p>
                可用磨损　{s.min} – {s.max}
              </p>
              <p className="hint">
                {knife
                  ? "更换刀型时会同步更新刀具模型和涂装。"
                  : "在涂装栏中按手套类型筛选，选择涂装即可切换手套。"}
              </p>
            </div>
          )}
        </fieldset>
        {item.keep && (
          <p className="keep-hint hint">
            导出会跳过此装备。选择任意涂装可重新启用换肤。
          </p>
        )}
      </div>
      <div className="copy">
        <button className="btn" onClick={copy} title="仅复制当前装备及印花">
          <Copy />
          复制到{sideName(other(side))}
        </button>
      </div>
    </aside>
  );
}
