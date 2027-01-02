import { memo, useDeferredValue, useState } from "react";
import { Copy, Dices, RotateCcw, SlidersHorizontal } from "lucide-react";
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
  loadoutSlots,
  equipped,
  skin,
  original,
  cleanWornStickers,
  isKnife,
  knives,
  standard,
  levels,
  wearLabels,
  wearClass,
  clamp,
  matches,
} from "./model";
import { Numeric, SearchBox } from "./common";
import { Stickers } from "./stickers";

const wearGradeColors = [
  "var(--green)",
  "var(--lime)",
  "var(--yellow)",
  "var(--orange)",
  "var(--danger)",
];
// Map absolute 0–1 wear thresholds into the skin's [min, max] slider range so
// narrow ranges never get painted with an unreachable grade's color.
function wearBarBackground(min: number, max: number) {
  const span = Math.max(max - min, 0.000001);
  const at = (value: number) =>
    Math.round(((Math.min(max, Math.max(min, value)) - min) / span) * 10000) /
    100;
  const stops = [`${wearGradeColors[0]} 0%`];
  for (let i = 1; i <= 4; i++) {
    const point = at(levels[i]);
    stops.push(
      `${wearGradeColors[i - 1]} ${point}%`,
      `${wearGradeColors[i]} ${point}%`,
    );
  }
  stops.push(`${wearGradeColors[4]} 100%`);
  return `linear-gradient(90deg, ${stops.join(", ")})`;
}

type SidebarProps = {
  team: Team;
  side: Side;
  player?: Player;
  selectSide: (s: Side) => void;
  id: number;
  select: (id: number) => void;
};
function SidebarView({
  team,
  side,
  player,
  selectSide,
  id,
  select,
}: SidebarProps) {
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  if (!player) return null;
  const menus = { 2: loadoutSlots(player, 2), 3: loadoutSlots(player, 3) };
  const rows = menus[side].map((slot) => {
    const p = equipped(team, slot);
    const current = original(player, side, slot);
    const finish = p.keep ? current?.finish : skin(p);
    const name =
      p.keep && current ? current.name : (finish?.group ?? guns[p.id].name);
    const label = p.keep ? current?.label : finish?.cn;
    return { slot, p, current, name, label };
  });
  const filtered = deferredQuery.trim()
    ? rows.filter((r) =>
        matches(
          [r.name, r.label ?? "", guns[r.p.id].name].join(" "),
          deferredQuery,
        ),
      )
    : rows;
  return (
    <aside className="sidebar" aria-label="玩家装备">
      <div className="side-tools">
        <div className="segmented">
          {sides.map((s) => (
            <button
              key={s}
              className={"side-" + s}
              aria-pressed={side === s}
              title={
                player.slots?.[s]
                  ? "玩家装备"
                  : "回放缺少装备槽记录，显示阵营默认装备和本场自有装备"
              }
              onClick={() => selectSide(s)}
            >
              <b>{s === 2 ? "T" : "CT"}</b>
              {sideName(s)}
              <small>{menus[s].length}</small>
            </button>
          ))}
        </div>
        <SearchBox hint="搜索装备或涂装" value={query} change={setQuery} />
        {deferredQuery.trim() && (
          <div className="side-match-count" role="status">
            匹配 {filtered.length} / {rows.length} 件
          </div>
        )}
      </div>
      <div className="gear-list scroll">
        {filtered.map(({ slot, p, current, name, label }) => {
          const hint = current ? "本场自有" : "本场未持有，仅保存到配置";
          const stateText = [
            !p.keep && "已修改",
            !current && "仅配置（本场未持有）",
          ]
            .filter(Boolean)
            .join("，");
          return (
            <button
              key={slot}
              className={"weapon " + (slot === id ? "chosen" : "")}
              aria-pressed={slot === id}
              title={[
                name,
                label,
                !current && !player.slots?.[side] && "阵营默认位",
                hint,
              ]
                .filter(Boolean)
                .join(" · ")}
              onClick={() => select(slot)}
            >
              <strong>{name}</strong>
              {label ? (
                <small className="finish">{label}</small>
              ) : (
                <small aria-hidden="true">—</small>
              )}
              {!p.keep && <i className="edited" aria-hidden="true" />}
              {stateText && (
                <span className="weapon-badges" aria-hidden="true">
                  {!p.keep && <span className="wbadge changed">已改</span>}
                  {!current && <span className="wbadge config">仅配置</span>}
                </span>
              )}
              {stateText && <span className="sr-only">{stateText}</span>}
            </button>
          );
        })}
        {!filtered.length && (
          <div className="empty gear-empty" role="status">
            <p>没有匹配的装备</p>
            <button type="button" className="text" onClick={() => setQuery("")}>
              清除筛选
            </button>
          </div>
        )}
      </div>
    </aside>
  );
}
// Wear/seed/sticker edits create a new `team` object on every slider tick, but
// sidebar rows only display gun id, kit and keep flag. Ignoring the other fields
// keeps Sidebar from re-rendering while dragging the wear slider.
function sameSidebarProps(prev: SidebarProps, next: SidebarProps) {
  if (
    prev.side !== next.side ||
    prev.player !== next.player ||
    prev.id !== next.id ||
    prev.select !== next.select ||
    prev.selectSide !== next.selectSide ||
    prev.team.knife !== next.team.knife
  )
    return false;
  const keys = new Set([
    ...Object.keys(prev.team.picks),
    ...Object.keys(next.team.picks),
  ]);
  for (const k of keys) {
    const a = prev.team.picks[Number(k)];
    const b = next.team.picks[Number(k)];
    if (a === b) continue;
    if (!a || !b || a.id !== b.id || a.kit !== b.kit || a.keep !== b.keep)
      return false;
  }
  return true;
}
export const Sidebar = memo(SidebarView, sameSidebarProps);
type InspectorProps = {
  noIcons: boolean;
  item: Choice;
  team: Team;
  side: Side;
  update: (x: Choice) => void;
  copy: () => void;
  restore: () => void;
  canCopy: boolean;
  source?: Original;
};
export function Inspector({
  noIcons,
  item,
  team,
  side,
  update,
  copy,
  source,
  restore,
  canCopy,
}: InspectorProps) {
  const s = skin(item);
  const worn = source?.worn;
  const change = (patch: Partial<Choice>) =>
    update({ ...item, keep: false, ...patch });
  const grade = wearClass(item.wear);
  const knife = isKnife(item.id);
  return (
    <aside className="inspector" aria-label="外观设置">
      <div className="scroll settings">
        <div className="section-title">
          <h2>
            <SlidersHorizontal />
            外观设置
          </h2>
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
            <p className="worn-name">
              <span>原装</span>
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
        {item.keep && !source?.finish ? (
          <p className="hint">
            选择涂装后可调整磨损和模板。
            {!source && "本场没有这把枪的自有记录，保存后可在其他回放中使用。"}
          </p>
        ) : (
          <fieldset>
            <div className="line wear">
              <label htmlFor="quality">磨损</label>
              <select
                id="quality"
                aria-label="磨损等级"
                className="push"
                data-grade={grade}
                value={grade}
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
              style={{ background: wearBarBackground(s.min, s.max) }}
              title={"可用磨损 " + s.min + " – " + s.max}
              aria-label="磨损滑杆"
              value={item.wear}
              onChange={(e) => change({ wear: Number(e.target.value) })}
            />
            <div className="wear-scale" aria-hidden="true">
              <span>{s.min}</span>
              <span>{s.max}</span>
            </div>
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
                noIcons={noIcons}
                items={item.stickers}
                original={cleanWornStickers(worn?.stickers ?? [])}
                update={(stickers) => change({ stickers })}
              />
            ) : (
              <div className="specs">
                <p>{s.en}</p>
                <p>
                  可用磨损　{s.min} – {s.max}
                </p>
              </div>
            )}
          </fieldset>
        )}
      </div>
      {canCopy && (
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
      )}
    </aside>
  );
}
