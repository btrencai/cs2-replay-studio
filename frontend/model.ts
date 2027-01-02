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
export type GalleryView = "grid" | "list";
export type Settings = {
  version: 3;
  draft: Plan;
  side: Side;
  theme: "dark" | "light";
  galleryView: GalleryView;
  saved: Save[];
  favorites: string[];
  preferredPlayer?: string;
  /** Replay key (never a path) the active draft was edited in. */
  draftKey?: string;
};
export type Player = {
  name: string;
  id: string;
  own: Partial<Record<Side, number[]>>;
  slots?: Partial<Record<Side, Record<number, number>>>;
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
const CT_ONLY = new Set([3, 8, 10, 16, 27, 32, 34, 38, 60, 61]);
const T_ONLY = new Set([4, 7, 11, 13, 17, 29, 30, 39]);
export const sideAvailable = (s: Side, id: number) =>
  id === 42 || id === 5030 || (s === 2 ? !CT_ONLY.has(id) : !T_ONLY.has(id));
export const knives = catalog.filter((g) => isKnife(g.id));
// Stable display order, independent of which weapon has been edited.
export const weaponOrder = [
  7, 16, 60, 10, 13, 9, 40, 8, 39, 11, 38, 42, 5030, 4, 61, 32, 1, 36, 2, 30, 3,
  63, 64, 17, 34, 33, 23, 24, 19, 26, 25, 27, 29, 35, 14, 28, 31,
];
// The server sends overrides, not a dense list. Fill the other positions
// from the CS2 flexible_loadout_slot defaults in scripts/items/items_game.txt.
// These IDs describe the buy menu only. They never imply ownership or a finish.
const defaultSlots: Record<Side, Record<number, number>> = {
  2: {
    2: 4,
    3: 2,
    4: 36,
    5: 30,
    6: 1,
    8: 24,
    9: 25,
    10: 23,
    11: 19,
    12: 17,
    14: 13,
    15: 7,
    16: 40,
    17: 39,
    18: 9,
  },
  3: {
    2: 32,
    3: 2,
    4: 36,
    5: 3,
    6: 1,
    8: 24,
    9: 25,
    10: 23,
    11: 19,
    12: 34,
    14: 10,
    15: 60,
    16: 40,
    17: 8,
    18: 9,
  },
};
export function loadoutSlots(player: Player, side: Side) {
  const overrides = player.slots?.[side];
  const menu = new Set<number>();
  for (const [slot, fallback] of Object.entries(defaultSlots[side])) {
    const id = overrides?.[Number(slot)];
    menu.add(id && guns[id] && sideAvailable(side, id) ? id : fallback);
  }
  return weaponOrder.filter((id) => menu.has(id) || owned(player, side, id));
}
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
  return p?.skins?.[s]?.[sourceId(p, s, id)];
};
function sourceId(p: Player | undefined, s: Side, slot: number) {
  if (slot !== 42) return slot;
  const own = p?.own[s] ?? [];
  return (
    own.find((id) => isKnife(id) && p?.skins?.[s]?.[id]) ??
    own.find(isKnife) ??
    own.find((id) => id === 42 || id === 59) ??
    42
  );
}
export function ownedSlots(p: Player, side: Side) {
  return weaponOrder.filter((id) => owned(p, side, id));
}
export type Original = {
  id: number;
  name: string;
  label: string;
  finish?: Skin;
  worn?: WornSkin;
};
export function original(
  p: Player | undefined,
  side: Side,
  slot: number,
): Original | undefined {
  if (!owned(p, side, slot)) return;
  const id = sourceId(p, side, slot);
  const worn = wornSkin(p, side, slot);
  const finish = guns[id]?.skins.find((x) => x.id === worn?.kit);
  return {
    id,
    worn,
    finish,
    name: finish?.group ?? guns[id]?.name ?? "默认刀",
    label: finish?.cn ?? (worn?.kit ? "涂装 #" + worn.kit : "原版 / 未识别"),
  };
}
export const firstOwned = (
  p: Player | undefined,
  s: Side,
): number | undefined => {
  return weaponOrder.find((id) => owned(p, s, id));
};
// The preview can use the original finish without rewriting the item. This
// preserves fractional seeds and attributes the editor does not represent.
export function applyWornSkins(p: Player): Plan {
  const out = preset("keep");
  for (const side of sides) {
    const team = out.teams[side];
    for (const slot of ownedSlots(p, side)) {
      const found = original(p, side, slot);
      if (!found) continue;
      const { id, finish, worn } = found;
      if (slot === 42 && isKnife(id) && guns[id]) team.knife = id;
      const gun = guns[id];
      if (
        !gun ||
        !finish ||
        !worn ||
        !Number.isFinite(worn.seed) ||
        !Number.isFinite(worn.wear)
      )
        continue;
      const template = team.picks[id];
      const base: Choice =
        template &&
        template.id === id &&
        typeof template.keep === "boolean" &&
        (template.stickers === null || Array.isArray(template.stickers))
          ? template
          : standard(gun, "keep");
      team.picks[id] = {
        ...base,
        kit: finish.id,
        seed: clamp(Math.round(worn.seed), 0, 1000),
        wear: clamp(worn.wear, finish.min, finish.max),
      };
    }
  }
  return out;
}
export function cleanWornStickers(list: Sticker[]): Sticker[] {
  const seen = new Set<number>();
  const out: Sticker[] = [];
  for (const s of list ?? []) {
    if (out.length >= 5) break;
    const slot = Math.round(s.slot);
    if (!Number.isInteger(slot) || slot < 0 || slot > 4 || seen.has(slot))
      continue;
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
        : g.id >= 500 || kind === "keep"
          ? null
          : [],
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
    galleryView: "grid",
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
    stickers: p.id >= 500 ? null : p.kit !== s.id || p.keep ? [] : p.stickers,
  };
}
const inRange = (x: number, min: number, max: number) =>
  Number.isFinite(x) && x >= min && x <= max;
function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}
function invalid(detail?: string): never {
  throw new Error(
    "方案格式或装备参数无效" +
      (detail ? "（" + detail + "）" : "") +
      "，请选择本工具导出的 JSON 配置。",
  );
}
function checked(raw: unknown, legacy: boolean, where = "装备"): Choice {
  if (!isRecord(raw)) invalid(where + "不是有效对象");
  const { id, kit, seed, wear, keep } = raw;
  const g = typeof id === "number" ? guns[id] : undefined,
    s = g?.skins.find((v) => v.id === kit);
  if (
    !g ||
    !s ||
    typeof id !== "number" ||
    !Number.isInteger(id) ||
    typeof seed !== "number" ||
    !Number.isInteger(seed) ||
    !inRange(seed, 0, 1000) ||
    typeof wear !== "number" ||
    !Number.isFinite(wear) ||
    typeof keep !== "boolean"
  )
    invalid(where + "参数无效或涂装 ID 已过期");
  if (!legacy && !inRange(wear, s.min, s.max)) invalid(where + "磨损超出范围");
  // 刀具不支持印花：即使旧草稿里误存了空数组或印花列表，也统一归一化为 null。
  const stickers = legacy || id >= 500 ? null : raw.stickers;
  const cleanStickers: Sticker[] = [];
  if (stickers !== null) {
    if (!Array.isArray(stickers) || stickers.length > 5)
      invalid(where + "印花列表无效");
    const slots = new Set<number>();
    for (const y of stickers) {
      if (!isRecord(y)) invalid(where + "包含无效印花条目");
      const { slot, id: sid, wear: sw, rotation } = y;
      if (
        typeof slot !== "number" ||
        !Number.isInteger(slot) ||
        !inRange(slot, 0, 4) ||
        slots.has(slot) ||
        typeof sid !== "number" ||
        !Number.isInteger(sid) ||
        !inRange(sid, 1, 1e6) ||
        typeof sw !== "number" ||
        !inRange(sw, 0, 1) ||
        typeof rotation !== "number" ||
        !inRange(rotation, -180, 180)
      )
        invalid(where + "印花参数无效");
      slots.add(slot);
      cleanStickers.push({
        slot,
        id: sid,
        wear: sw,
        rotation,
      });
    }
  }
  return {
    id,
    kit: s.id,
    seed,
    keep,
    wear: clamp(wear, s.min, s.max),
    stickers: stickers === null ? null : cleanStickers,
  };
}
export function readPlan(raw: unknown): Plan {
  const p = preset("keep");
  if (Array.isArray(raw)) {
    if (!raw.length) invalid();
    const items = raw.map((v, i) =>
      checked(v, true, "第 " + (i + 1) + " 项装备"),
    );
    for (const side of sides)
      for (const x of items) {
        p.teams[side].picks[x.id] = x;
        if (isKnife(x.id) && !x.keep) p.teams[side].knife = x.id;
      }
    return p;
  }
  if (!isRecord(raw) || raw.version !== 3 || !isRecord(raw.teams)) invalid();
  for (const side of sides) {
    const t = raw.teams[side];
    if (
      !isRecord(t) ||
      typeof t.knife !== "number" ||
      !knives.some((g) => g.id === t.knife) ||
      !isRecord(t.picks) ||
      !Object.keys(t.picks).length
    )
      invalid("阵营 " + side + " 数据不完整");
    p.teams[side].knife = t.knife;
    for (const [id, value] of Object.entries(t.picks)) {
      if (!isRecord(value) || String(value.id) !== id)
        invalid("阵营 " + side + " 武器键值不匹配：" + id);
      const x = checked(value, false, "阵营 " + side + " 武器 " + id);
      p.teams[side].picks[x.id] = x;
    }
  }
  return p;
}
export function restore(raw: unknown): Settings {
  if (raw === null || raw === undefined) return initial();
  if (!isRecord(raw) || raw.version !== 3) invalid("配置根结构或版本无效");
  const saved: Save[] = [];
  if (Array.isArray(raw.saved)) {
    for (let i = 0; i < raw.saved.length; i++) {
      const s: unknown = raw.saved[i];
      try {
        if (
          !isRecord(s) ||
          typeof s.name !== "string" ||
          typeof s.updated !== "number" ||
          !Number.isFinite(s.updated)
        )
          invalid("配置库第 " + (i + 1) + " 项元数据无效");
        saved.push({
          name: s.name,
          updated: s.updated,
          plan: readPlan(s.plan),
        });
      } catch (e) {
        console.warn(
          "已跳过损坏或含过期涂装的配置方案（第 " + (i + 1) + " 项）：",
          e,
        );
      }
    }
  } else {
    console.warn("配置库 saved 字段无效，已按空列表恢复。");
  }
  if (!Array.isArray(raw.favorites))
    console.warn("收藏夹字段无效，已按空列表恢复。");
  const fallback = initial();
  let draft = fallback.draft;
  let draftKey: string | undefined;
  if (raw.draftKey !== undefined && typeof raw.draftKey !== "string") {
    console.warn("草稿所属回放标识无效，已忽略该标识。");
  }
  try {
    draft = readPlan(raw.draft);
    if (typeof raw.draftKey === "string" && raw.draftKey.length > 0)
      draftKey = raw.draftKey;
  } catch (e) {
    console.warn("草稿包含无效或过期装备参数，已回退为默认草稿：", e);
  }
  return {
    version: 3,
    theme: raw.theme === "dark" ? "dark" : "light",
    galleryView: raw.galleryView === "list" ? "list" : "grid",
    side: raw.side === 3 ? 3 : 2,
    draft,
    favorites: Array.isArray(raw.favorites)
      ? raw.favorites.filter((f): f is string => typeof f === "string")
      : [],
    saved,
    preferredPlayer:
      typeof raw.preferredPlayer === "string" ? raw.preferredPlayer : undefined,
    ...(draftKey === undefined ? {} : { draftKey }),
  };
}
// A saved draft is only resumable while it is still bound to the same replay
// and the same player that was selected when it was edited. Untagged legacy
// profiles cannot prove that, so they keep the live replay-worn loadout.
// The first successful import can come from startup, the picker or a drop.
// Later imports must respect the user's decision to discard edits.
export function resumeDraft(
  settings: Settings,
  replayKey: string,
  playerId: string | undefined,
  firstOpen = false,
): Plan | undefined {
  if (!firstOpen) return undefined;
  if (!settings.draftKey || !playerId) return undefined;
  if (settings.draftKey !== replayKey || settings.preferredPlayer !== playerId)
    return undefined;
  return settings.draft;
}
// Decision for an import: resume only on the first open of a replay whose
// settings still carry a matching saved draft; anything else starts clean.
export function draftForOpen(
  settings: Settings,
  replayKey: string,
  player: Player,
  firstOpen: boolean,
  worn: Plan,
): Plan {
  return resumeDraft(settings, replayKey, player.id, firstOpen) ?? worn;
}
// Compares against each player's replay-worn baseline so opening another replay
// can warn before discarding both the active draft and stashed player drafts.
export function hasUnsavedDrafts(
  m: Match,
  playerId: string | undefined,
  draft: Plan,
  stashed: ReadonlyMap<string, Plan>,
): boolean {
  const players = new Map(m.info.players.map((p) => [p.id, p]));
  const sameStickers = (a: Sticker[] | null, b: Sticker[] | null) =>
    a === b ||
    (a !== null &&
      b !== null &&
      a.length === b.length &&
      a.every((s, i) => {
        const t = b[i];
        return (
          s.slot === t.slot &&
          s.id === t.id &&
          s.wear === t.wear &&
          s.rotation === t.rotation
        );
      }));
  const sameChoice = (a: Choice, b: Choice) =>
    a.id === b.id &&
    a.kit === b.kit &&
    a.seed === b.seed &&
    a.wear === b.wear &&
    a.keep === b.keep &&
    sameStickers(a.stickers, b.stickers);
  const same = (a: Plan, b: Plan): boolean => {
    if (a.version !== b.version) return false;
    for (const side of sides) {
      const at = a.teams[side];
      const bt = b.teams[side];
      const keys = Object.keys(at.picks);
      if (at.knife !== bt.knife || keys.length !== Object.keys(bt.picks).length)
        return false;
      for (const k of keys) {
        const x = at.picks[Number(k)];
        const y = bt.picks[Number(k)];
        if (!x || !y || !sameChoice(x, y)) return false;
      }
    }
    return true;
  };
  for (const [id, plan] of stashed) {
    // The current player's live draft is the source of truth; a stale stash
    // entry for that same player (e.g. kept from before switching back) must
    // not raise a false dirty prompt after the draft is restored.
    if (id === playerId) continue;
    const p = players.get(id);
    if (!p || !same(plan, applyWornSkins(p))) return true;
  }
  const current = playerId ? players.get(playerId) : undefined;
  return !!current && !same(draft, applyWornSkins(current));
}
