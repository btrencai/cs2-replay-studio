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
  type Original,
  sides,
  other,
  sideName,
  guns,
  groups,
  equipped,
  skin,
  original,
  ownedSlots,
  cleanWornStickers,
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
  const [filter, setFilter] = useState(player ? 1 : 0);
  const [menu, open] = useState(false);
  const filters = ["全部装备", "本场自有", "参与换肤", "保留原样"];
  const counts = player && {
    2: ownedSlots(player, 2).length,
    3: ownedSlots(player, 3).length,
  };
  const list = groups.map(([group, ids]) => {
    const items = ids.filter((key) => {
      const p = equipped(team, key),
        g = guns[p.id],
        s = skin(p);
      const source = original(player, side, key);
      if (
        (filter === 0 && !source && !sideAvailable(side, key)) ||
        (filter !== 0 && !source) ||
        (filter === 2 && p.keep) ||
        (filter === 3 && !p.keep)
      )
        return false;
      return matches(
        [
          group,
          ...(source && p.keep
            ? [source.id]
            : [g.name, g.id, s.cn, s.en, s.group]),
          source?.name,
          source?.label,
          source?.finish?.en,
          key === 42 ? "刀 knife" : "",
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
            const source = original(player, side, key);
            const kept = p.keep && source;
            const name = kept ? kept.name : (s.group ?? g.name);
            const label = kept ? kept.label : p.keep ? "保留原皮肤" : s.cn;
            const asset = kept ? kept.finish?.asset : s.asset;
            return (
              <button
                key={key}
                className={"weapon " + (id === key ? "chosen" : "")}
                onClick={() => select(key)}
                aria-pressed={id === key}
                title={[name, label, source ? "本场自有" : "本场未拥有"].join(
                  " · ",
                )}
              >
                <span className={"thumb " + shape(p.id)}>
                  {asset ? <Picture asset={asset} lazy /> : <ShieldCheck />}
                </span>
                <span className="weapon-name">
                  <strong>{name}</strong>
                  <small>{label}</small>
                </span>
                {source && !p.keep && <span className="worn-pill">已改</span>}
                {source && filter === 0 && p.keep && (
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
              title={
                counts && !counts[s]
                  ? "本场未识别到该阵营的自有装备"
                  : undefined
              }
              disabled={counts?.[s] === 0}
              aria-pressed={side === s}
              onClick={() => selectSide(s)}
            >
              <b>{s === 2 ? "T" : "CT"}</b>
              {sideName(s)}
              {counts && <small>{counts[s]}</small>}
            </button>
          ))}
        </div>
        <div className="line">
          <SearchBox hint="搜索装备" value={query} change={find} />
          <button
            className={"square " + (filter > 1 ? "active" : "")}
            title={"筛选 · " + filters[filter]}
            aria-label={"筛选装备，当前为" + filters[filter]}
            aria-haspopup="dialog"
            aria-pressed={filter > 1}
            onClick={() => open(true)}
          >
            <SlidersHorizontal />
          </button>
        </div>
        {player && (
          <button
            className="text filter-text"
            onClick={() => setFilter(filter ? 0 : 1)}
          >
            {filters[filter]} · {filter ? "显示全部装备" : "仅看本场自有"}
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
  noIcons: boolean;
  star: (k: string) => void;
  has?: boolean;
  source?: Original;
};
export function Gallery({
  item,
  update,
  favorites,
  noIcons,
  star,
  has,
  source,
}: GalleryProps) {
  const g = guns[item.id],
    s = skin(item);
  const kept = item.keep && source;
  const finish = kept ? kept.finish : s;
  const name = kept ? kept.name : (s.group ?? g.name);
  const label = kept ? kept.label : s.cn;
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
      <div>{name}</div>
      <h1>
        {label} {finish && <span>#{finish.id}</span>}
      </h1>
    </div>
  );
  const picture = (
    <div className={"hero " + shape(item.id)}>
      {finish ? (
        <Picture asset={finish.asset} label="未找到本地预览图" />
      ) : (
        <span className="subtle">选择下方涂装预览</span>
      )}
    </div>
  );
  return (
    <main className={noIcons ? "main text-only" : "main"}>
      <div className="stage">
        {title}
        {!noIcons && (
          <button
            disabled={!finish}
            aria-label="放大预览"
            title="放大预览"
            className="expand icon"
            onClick={() => expand(true)}
          >
            <Maximize2 />
          </button>
        )}
        {!noIcons && picture}
        {(item.keep || has === false) && (
          <span className="skipped">
            <ShieldCheck />
            {has === false ? "本场该阵营未拥有" : "已保留原皮肤"}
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
          const active = x.id === finish?.id && (!kept || kept.id === item.id);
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
                title={(x.group ? x.group + " · " : "") + x.en + " · #" + x.id}
                onClick={() => {
                  if (!active || !source) update(selectKit(item, x));
                }}
              >
                {!noIcons && (
                  <span className={"art " + shape(item.id)}>
                    <Picture asset={x.asset} lazy />
                  </span>
                )}
                <span className="caption">
                  <strong>
                    {noIcons && x.group ? x.group + " · " : ""}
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
      {expanded && finish && (
        <Modal
          title={name + " · " + label}
          close={() => expand(false)}
          styleName="zoom"
        >
          <div className="stage">{picture}</div>
          <p className="hint">
            本地库存图 · #{finish.id} · 可用磨损 {finish.min} – {finish.max} ·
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
  restore: () => void;
  source?: Original;
};
export function Inspector({
  item,
  team,
  side,
  update,
  copy,
  source,
  restore,
}: InspectorProps) {
  const s = skin(item);
  const worn = source?.worn;
  const change = (patch: Partial<Choice>) =>
    update({ ...item, keep: false, ...patch });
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
            title="恢复这件装备在回放中的原始外观"
            aria-label="恢复本场装备"
            onClick={restore}
            disabled={item.keep}
          >
            <RotateCcw />
            恢复原样
          </button>
        </div>
        {knife && (
          <label className="line model">
            刀型
            <select
              className="push"
              aria-label="选择刀型"
              value={item.keep && source && !isKnife(source.id) ? "" : item.id}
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
              {item.keep && source && !isKnife(source.id) && (
                <option disabled value="">
                  默认刀
                </option>
              )}
              {knives.map((x) => (
                <option key={x.id} value={x.id}>
                  {x.name}
                </option>
              ))}
            </select>
          </label>
        )}
        {source && (
          <section className="worn-card" aria-label="本场装备">
            <div className="worn-head">本场装备</div>
            <p className="worn-name">
              {source.name} · {source.label}
            </p>
            {worn && (
              <p className="worn-meta">
                磨损 {worn.wear.toFixed(4)} · 模板 {Math.round(worn.seed)}
                {worn.stickers.length > 0 &&
                  ` · 印花 ${worn.stickers.length} 枚`}
              </p>
            )}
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
            onClick={() =>
              item.keep
                ? change({
                    stickers:
                      item.id >= 500 || source?.finish?.id === item.kit
                        ? null
                        : [],
                  })
                : restore()
            }
          >
            <span />
          </button>
        </div>
        {item.keep && !source?.finish ? (
          <p className="hint">当前保留原样，选择涂装后可调整外观。</p>
        ) : (
          <fieldset>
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
                original={cleanWornStickers(worn?.stickers ?? [])}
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
        )}
      </div>
      <div className="copy">
        <button
          className="btn"
          disabled={item.keep && !source?.finish}
          onClick={copy}
          title="仅复制当前装备及印花"
        >
          <Copy />
          复制到{sideName(other(side))}
        </button>
      </div>
    </aside>
  );
}
