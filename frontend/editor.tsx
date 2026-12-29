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
} from "./model";
import { Numeric } from "./common";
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
  if (!player) return null;
  const menus = { 2: loadoutSlots(player, 2), 3: loadoutSlots(player, 3) };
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
      </div>
      <div className="gear-list scroll">
        {menus[side].map((slot) => {
          const p = equipped(team, slot);
          const current = original(player, side, slot);
          const finish = p.keep ? current?.finish : skin(p);
          const name =
            p.keep && current
              ? current.name
              : (finish?.group ?? guns[p.id].name);
          const label = p.keep ? current?.label : finish?.cn;
          const hint = current ? "本场自有" : "本场未持有，仅保存到配置";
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
                <small aria-label="本场未持有">—</small>
              )}
              {!p.keep && <i className="edited" aria-label="已修改" />}
            </button>
          );
        })}
      </div>
    </aside>
  );
}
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
