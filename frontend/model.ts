import data from "../assets/catalog.json";

export type Side = 2 | 3;
export type Skin = {
  id: number;
  cn: string;
  en: string;
  min: number;
  max: number;
  asset: string;
  model?: number;
  group?: string;
  family?: string;
};
export type Gun = {
  id: number;
  name: string;
  kit: number;
  seed: number;
  wear: number;
  ice: number;
  red: number;
  skins: Skin[];
};
export type Sticker = {
  slot: number;
  id: number;
  wear: number;
  rotation: number;
};
export type WornSkin = {
  kit: number;
  seed: number;
  wear: number;
  stickers: Sticker[];
};
export type Choice = {
  id: number;
  kit: number;
  seed: number;
  wear: number;
  keep: boolean;
  stickers: Sticker[] | null;
};
export type Team = { knife: number; picks: Record<number, Choice> };
export type Plan = { version: 3; teams: Record<Side, Team> };
export type Save = { name: string; plan: Plan; updated: number };
export type Settings = {
  version: 3;
  draft: Plan;
  side: Side;
  theme: "dark" | "light";
  saved: Save[];
  favorites: string[];
  preferredPlayer?: string;
};
export type Player = {
  name: string;
  id: string;
  own: Partial<Record<Side, number[]>>;
  skins?: Partial<Record<Side, Record<string, WornSkin>>>;
};
export type Match = {
  file: string;
  info: { map: string; patch: number; key: string; players: Player[] };
};
export type Kind = "kit" | "ice" | "red" | "keep" | "major";
export const catalog = data as Gun[];
export const guns: Record<number, Gun> = Object.fromEntries(
  catalog.map((g) => [g.id, g]),
);
export const isKnife = (id: number) => id >= 500 && id < 530;
const CT_ONLY = new Set([3, 8, 16, 27, 32, 34, 38, 60, 61]);
const T_ONLY = new Set([4, 7, 10, 11, 13, 17, 29, 30, 39]);
export const sideAvailable = (s: Side, id: number) =>
  id === 42 || id === 5030 || (s === 2 ? !CT_ONLY.has(id) : !T_ONLY.has(id));
export const knives = catalog.filter((g) => isKnife(g.id));
export const groups: [string, number[]][] = [
  ["步枪", [7, 60, 16, 13, 9, 40]],
  ["手枪", [4, 61, 1]],
  ["刀具", knives.map((k) => k.id)],
  ["手套", [5030]],
  ["冲锋枪", [17, 34, 33, 23, 24, 19, 26]],
  ["其他步枪", [8, 10, 39, 11, 38]],
  ["其他手枪", [32, 36, 30, 3, 2, 63, 64]],
  ["重型武器", [25, 27, 29, 35, 14, 28]],
  ["其他装备", [31]],
];
export const sides = [2, 3] as const;
export const sideName = (s: Side) => (s === 2 ? "匪方" : "警方");
export const other = (s: Side) => (s === 2 ? 3 : 2);
export const equipped = (t: Team, id: number) =>
  t.picks[id === 42 ? t.knife : id];
export const skin = (p: Choice) =>
  guns[p.id].skins.find((x) => x.id === p.kit) ?? guns[p.id].skins[0];
export const owned = (p: Player | undefined, s: Side, id: number) =>
  (p?.own[s] ?? []).some((v) =>
    id === 42 ? v === 42 || v === 59 || isKnife(v) : v === id,
  );
export const wornSkin = (
  p: Player | undefined,
  s: Side,
  id: number,
): WornSkin | undefined => {
  const all = p?.skins?.[s];
  if (!all) return undefined;
  if (id === 42) {
    const k = Object.keys(all).find((v) => isKnife(Number(v)));
    return k ? all[k] : undefined;
  }
  return all[id];
};
export const firstOwned = (
  p: Player | undefined,
  s: Side,
): number | undefined => {
  for (const [, ids] of groups) {
    for (const id of ids) {
      if (owned(p, s, id)) return id;
    }
  }
  return undefined;
};
/** Put a player's actually worn skins into the draft for both sides. */
export function applyWornSkins(plan: Plan, p: Player | undefined): Plan {
  if (!p) return plan;
  let out = plan;
  for (const s of sides) {
    const own = p.own?.[s] ?? [];
    let team = out.teams[s];
    const knife = own.find((v) => isKnife(v));
    if (knife !== undefined) team = { ...team, knife };
    const slots: number[] = [];
    for (const v of own) {
      const k = isKnife(v) || v === 59 || v === 42 ? 42 : v;
      if (!slots.includes(k)) slots.push(k);
    }
    for (const slot of slots) {
      const w = wornSkin(p, s, slot);
      if (!w) continue;
      const cur = slot === 42 ? team.picks[team.knife] : team.picks[slot];
      if (!cur) continue;
      const def = guns[cur.id]?.skins.find((x) => x.id === w.kit);
      if (!def) continue;
      const next: Choice = {
        ...cur,
        keep: false,
        kit: def.id,
        seed: clamp(Math.round(w.seed), 0, 1000),
        wear: clamp(w.wear, def.min, def.max),
        stickers: cur.id >= 500 ? null : cleanWornStickers(w.stickers),
      };
      team = { ...team, picks: { ...team.picks, [cur.id]: next } };
    }
    out = setTeam(out, s, team);
  }
  return out;
}
function cleanWornStickers(list: Sticker[]): Sticker[] | null {
  const seen = new Set<number>();
  const out: Sticker[] = [];
  for (const s of list ?? []) {
    if (out.length >= 5) break;
    const slot = Math.round(s.slot);
    if (!Number.isInteger(slot) || slot < 0 || slot > 4 || seen.has(slot)) continue;
    seen.add(slot);
    out.push({
      slot,
      id: clamp(Math.round(s.id), 1, 1e6),
      wear: clamp(s.wear, 0, 1),
      rotation: clamp(s.rotation, -180, 180),
    });
  }
  return out;
}
export const clamp = (x: number, min: number, max: number) =>
  Math.max(min, Math.min(x, max));
export const wearLabels = [
  "崭新出厂",
  "略有磨损",
  "久经沙场",
  "破损不堪",
  "战痕累累",
];
export const levels = [0, 0.07, 0.15, 0.38, 0.45, 1.000001];
export const wearClass = (n: number) => levels.findIndex((v) => v > n) - 1;
export const matches = (text: string, query: string) =>
  query
    .toLowerCase()
    .trim()
    .split(/\s+/)
    .every((q) => text.toLowerCase().includes(q));
export function standard(g: Gun, kind: Kind = "kit"): Choice {
  const k = kind === "ice" || kind === "red" ? g[kind] : g.kit;
  const s = g.skins.find((x) => x.id === k) ?? g.skins[0];
  return {
    id: g.id,
    kit: s.id,
    wear: clamp(g.wear, s.min, s.max),
    seed: g.seed,
    keep: kind === "keep",
    stickers:
      g.id === 7 && kind === "major"
        ? [4963, 5341].map((id, slot) => ({
            slot,
            id,
            wear: 0.008,
            rotation: 0,
          }))
        : null,
  };
}
function newTeam(kind: Kind): Team {
  return {
    knife: 515,
    picks: Object.fromEntries(catalog.map((g) => [g.id, standard(g, kind)])),
  };
}
export function preset(kind: Kind = "kit"): Plan {
  return { version: 3, teams: { 2: newTeam(kind), 3: newTeam(kind) } };
}
export function initial(): Settings {
  return {
    version: 3,
    draft: preset(),
    side: 2,
    theme: "light",
    saved: [],
    favorites: [],
  };
}
export function setTeam(p: Plan, s: Side, t: Team): Plan {
  return { ...p, teams: { ...p.teams, [s]: t } };
}
export function put(p: Plan, s: Side, item: Choice): Plan {
  const t = p.teams[s];
  const clean = isKnife(item.id) ? { ...item, stickers: null } : item;
  return setTeam(p, s, {
    knife: isKnife(item.id) ? item.id : t.knife,
    picks: { ...t.picks, [item.id]: clean },
  });
}
export function selectKit(p: Choice, s: Skin): Choice {
  return {
    ...p,
    keep: false,
    kit: s.id,
    wear: clamp(p.wear, s.min, s.max),
    stickers: isKnife(p.id) ? null : p.stickers,
  };
}
const inRange = (x: number, min: number, max: number) =>
  Number.isFinite(x) && x >= min && x <= max;
function invalid(): never {
  throw Error("方案格式或装备参数无效，请选择本工具导出的 JSON 配置。");
}
function checked(x: Choice, legacy: boolean): Choice {
  const g = guns[x?.id],
    s = g?.skins.find((v) => v.id === x.kit);
  if (
    !s ||
    !Number.isInteger(x.id) ||
    !Number.isInteger(x.seed) ||
    !inRange(x.seed, 0, 1000) ||
    !Number.isFinite(x.wear) ||
    typeof x.keep !== "boolean"
  )
    invalid();
  if (!legacy && !inRange(x.wear, s.min, s.max)) invalid();
  // 刀具不支持印花：即使旧草稿里误存了空数组或印花列表，也统一归一化为 null。
  const stickers = legacy || x.id >= 500 ? null : x.stickers;
  if (stickers !== null) {
    if (
      !Array.isArray(stickers) ||
      stickers.length > 5 ||
      new Set(stickers.map((y) => y.slot)).size !== stickers.length
    )
      invalid();
    for (const y of stickers)
      if (
        !Number.isInteger(y.slot) ||
        !inRange(y.slot, 0, 4) ||
        !Number.isInteger(y.id) ||
        !inRange(y.id, 1, 1e6) ||
        !inRange(y.wear, 0, 1) ||
        !inRange(y.rotation, -180, 180)
      )
        invalid();
  }
  return {
    id: x.id,
    kit: s.id,
    seed: x.seed,
    keep: x.keep,
    wear: clamp(x.wear, s.min, s.max),
    stickers,
  };
}
export function readPlan(raw: unknown): Plan {
  const p = preset("keep");
  if (Array.isArray(raw)) {
    if (!raw.length) invalid();
    for (const side of sides)
      for (const v of raw) {
        const x = checked(v, true);
        p.teams[side].picks[x.id] = x;
        if (isKnife(x.id) && !x.keep) p.teams[side].knife = x.id;
      }
    return p;
  }
  const source = raw as Plan;
  if (source?.version !== 3) invalid();
  for (const side of sides) {
    const t = source.teams?.[side];
    if (
      !t ||
      !knives.some((g) => g.id === t.knife) ||
      !t.picks ||
      !Object.keys(t.picks).length
    )
      invalid();
    p.teams[side].knife = t.knife;
    for (const [id, value] of Object.entries(t.picks)) {
      if (String(value.id) !== id) invalid();
      p.teams[side].picks[value.id] = checked(value, false);
    }
  }
  return p;
}
export function restore(raw: unknown): Settings {
  if (!raw) return initial();
  const x = raw as Settings;
  if (
    x.version !== 3 ||
    !Array.isArray(x.saved) ||
    !Array.isArray(x.favorites) ||
    !x.favorites.every((f) => typeof f === "string")
  )
    invalid();
  const saved = x.saved.map((s) => {
    if (typeof s.name !== "string" || !Number.isFinite(s.updated)) invalid();
    return { name: s.name, updated: s.updated, plan: readPlan(s.plan) };
  });
  return {
    version: 3,
    theme: x.theme === "light" ? "light" : "dark",
    side: x.side === 3 ? 3 : 2,
    draft: readPlan(x.draft),
    favorites: x.favorites,
    saved,
    preferredPlayer:
      typeof x.preferredPlayer === "string" ? x.preferredPlayer : undefined,
  };
}
