import { ArrowLeft, Check, ChevronRight } from "lucide-react";
import {
  type Choice,
  type Player,
  type Side,
  type WornSkin,
  guns,
  groups,
  isKnife,
  skin,
  wornSkin,
  selectKit,
} from "./model";

const ordered = groups.flatMap(([, ids]) => ids);

/** The player's own equipment slots for one side, in the sidebar's old order. */
export function ownSlots(player: Player, side: Side): number[] {
  const out: number[] = [];
  for (const v of player.own?.[side] ?? []) {
    const key = isKnife(v) || v === 59 || v === 42 ? 42 : v;
    if (!out.includes(key)) out.push(key);
  }
  out.sort((a, b) => ordered.indexOf(a) - ordered.indexOf(b));
  return out;
}

function knifeModel(player: Player, side: Side): number | undefined {
  return (player.own?.[side] ?? []).find((v) => isKnife(v));
}

function gunOf(player: Player, side: Side, slot: number) {
  if (slot !== 42) return guns[slot];
  const model = knifeModel(player, side);
  return model === undefined ? undefined : guns[model];
}

function wornText(player: Player, side: Side, slot: number) {
  const w = wornSkin(player, side, slot);
  if (!w) return { name: "原皮（无涂装数据）", meta: "" };
  const g = gunOf(player, side, slot);
  const def = g?.skins.find((x) => x.id === w.kit);
  return {
    name: def ? def.cn : `涂装 #${w.kit}`,
    meta: `磨损 ${w.wear.toFixed(4)} · 模板 ${Math.round(w.seed)}${w.stickers.length ? ` · 印花 ${w.stickers.length} 枚` : ""}`,
  };
}

export function LoadoutBoard({
  player,
  onPick,
}: {
  player: Player;
  onPick: (side: Side, slot: number) => void;
}) {
  return (
    <main className="loadout-board">
      <div className="loadout-head">
        <span className="loadout-kicker">本场装备</span>
        <h1>{player.name || "未命名玩家"}</h1>
        <p>这是这名玩家在本场回放里装配的武器和皮肤。点任意一件装备来更换它的皮肤。</p>
      </div>
      <div className="loadout-columns">
        {([2, 3] as const).map((side) => {
          const slots = ownSlots(player, side);
          return (
            <section className={"loadout-side loadout-side-" + side} key={side}>
              <header>
                <b className="loadout-team">{side === 2 ? "T" : "CT"}</b>
                <h2>{side === 2 ? "匪方" : "警方"}</h2>
                <span className="loadout-count">{slots.length} 件装备</span>
              </header>
              <div className="loadout-list">
                {slots.map((slot) => {
                  const g = gunOf(player, side, slot);
                  const t = wornText(player, side, slot);
                  const label = g?.name ?? (slot === 42 ? "默认刀具" : `装备 #${slot}`);
                  return (
                    <button
                      key={slot}
                      className="loadout-row"
                      aria-label={`修改 ${label} 的皮肤`}
                      onClick={() => onPick(side, slot)}
                    >
                      <span className="loadout-glyph" aria-hidden="true">
                        {label.slice(0, 2)}
                      </span>
                      <span className="loadout-main">
                        <strong>{label}</strong>
                        <small>
                          {t.name}
                          {t.meta ? " · " + t.meta : ""}
                        </small>
                      </span>
                      <span className="loadout-edit">
                        修改 <ChevronRight />
                      </span>
                    </button>
                  );
                })}
                {!slots.length && (
                  <p className="loadout-empty">这名玩家在这个阵营没有装备记录。</p>
                )}
              </div>
            </section>
          );
        })}
      </div>
    </main>
  );
}

export function SkinPicker({
  side,
  item,
  update,
  back,
  worn,
}: {
  side: Side;
  item: Choice;
  update: (x: Choice) => void;
  back: () => void;
  worn?: WornSkin;
}) {
  const g = guns[item.id];
  const current = skin(item);
  const wornName = worn
    ? g.skins.find((x) => x.id === worn.kit)?.cn ?? `#${worn.kit}`
    : "无涂装数据";
  return (
    <main className="skin-picker">
      <div className="picker-head">
        <button className="text picker-back" onClick={back}>
          <ArrowLeft /> 返回本场装备
        </button>
        <div className="picker-title">
          <span>
            {side === 2 ? "T 匪方" : "CT 警方"} · {g.name}
          </span>
          <h1>{current.cn}</h1>
          <p>
            本场原皮肤：{wornName}
            {worn
              ? ` · 磨损 ${worn.wear.toFixed(4)} · 模板 ${Math.round(worn.seed)}`
              : ""}
            。点选下面的皮肤即可更换。
          </p>
        </div>
      </div>
      <div className="picker-grid scroll">
        {g.skins.map((x) => {
          const active = x.id === item.kit;
          return (
            <button
              key={x.id}
              className={"picker-tile " + (active ? "picked" : "")}
              aria-pressed={active}
              aria-label={`${x.cn}，编号 ${x.id}${active ? "，已选择" : ""}`}
              onClick={() => update(selectKit(item, x))}
            >
              <strong>{x.cn}</strong>
              <small>#{x.id}</small>
              {active && (
                <span className="picker-check" aria-hidden="true">
                  <Check />
                </span>
              )}
            </button>
          );
        })}
      </div>
    </main>
  );
}
