import { expect, test } from "bun:test";
import {
  catalog,
  groups,
  original,
  ownedSlots,
  firstOwned,
  knives,
  owned,
  readPlan,
  preset,
  put,
  equipped,
  selectKit,
  skin,
  restore,
  initial,
  wearClass,
  wornSkin,
  sideAvailable,
  applyWornSkins,
} from "./model";
test("every weapon and knife in the catalog is reachable", () => {
  const all = groups.flatMap((x) => x[1]);
  expect(all.filter((id) => id === 42)).toHaveLength(1);
  const reachable = all.flatMap((id) =>
    id === 42 ? knives.map((k) => k.id) : [id],
  );
  expect(reachable.sort()).toEqual(catalog.map((x) => x.id).sort());
  expect(knives).toHaveLength(20);
  for (const g of catalog) {
    expect(new Set(g.skins.map((v) => v.id)).size).toEqual(g.skins.length);
    expect(
      g.skins.every((v) => v.max >= v.min && v.min >= 0 && v.max <= 1),
    ).toBe(true);
  }
});
test("presets round trip with exact side-specific parameters", () => {
  for (const style of ["kit", "ice", "red", "major", "keep"]) {
    const p = preset(style);
    expect(readPlan(JSON.parse(JSON.stringify(p)))).toEqual(p);
  }
  const settings = initial();
  expect(restore(JSON.parse(JSON.stringify(settings))).draft).toEqual(
    settings.draft,
  );
});
test("legacy JSON applies to both teams, unspecified items remain untouched", () => {
  const p = readPlan([{ id: 7, kit: 302, wear: 0.2, seed: 123, keep: false }]);
  expect(p.teams[2].picks[7]).toEqual(p.teams[3].picks[7]);
  expect(p.teams[3].picks[7].stickers).toBe(null);
  expect(p.teams[2].picks[9].keep).toBe(true);
});
test("team edits are immutable and knives use a single active slot", () => {
  const x = preset("major");
  const y = put(x, 2, { ...x.teams[2].picks[507], seed: 377 });
  expect(equipped(y.teams[2], 42).id).toBe(507);
  expect(equipped(y.teams[3], 42).id).toBe(515);
  expect(equipped(x.teams[2], 42).id).toBe(515);
  expect(owned({ own: { 2: [42], 3: [59] } }, 2, 42)).toEqual(true);
  expect(owned({ own: { 2: [7], 3: [59] } }, 3, 7)).toEqual(false);
  expect(owned({ own: { 3: [515] } }, 3, 42)).toEqual(true);
});
test("wear obeys finish limits and quality boundaries", () => {
  const gun = preset().teams[2].picks[7];
  expect(selectKit({ ...gun, wear: 1 }, skin(gun)).wear).toEqual(0.8);
  expect([0, 0.069, 0.07, 0.15, 0.38, 0.45, 1].map(wearClass)).toEqual([
    0, 0, 1, 2, 3, 4, 4,
  ]);
});
test("invalid plans cannot replace the draft", () => {
  const bad = preset("major");
  bad.teams[2].picks[7].stickers[1].slot = 0;
  expect(() => readPlan(bad)).toThrow();
  expect(() => readPlan({})).toThrow();
  expect(() => readPlan([])).toThrow();
});
test("worn skins are looked up per side, never summed across sides", () => {
  const p = {
    name: "p",
    id: "1",
    own: { 2: [7, 515], 3: [7] },
    skins: {
      2: {
        7: { kit: 639, seed: 384.39, wear: 0.2, stickers: [] },
        515: { kit: 1110, seed: 45, wear: 0.118, stickers: [] },
      },
      3: { 7: { kit: 302, seed: 111, wear: 0.02, stickers: [] } },
    },
  };
  expect(wornSkin(p, 2, 7)?.kit).toBe(639);
  expect(wornSkin(p, 3, 7)?.kit).toBe(302);
  expect(wornSkin(p, 2, 9)).toBeUndefined();
  expect(wornSkin(p, 2, 42)?.kit).toBe(1110);
  expect(wornSkin(p, 3, 42)).toBeUndefined();
});
test("side weapon pool: T keeps Galil, CT keeps M4 and never sees AK", () => {
  expect(sideAvailable(2, 13)).toBe(true);
  expect(sideAvailable(2, 7)).toBe(true);
  expect(sideAvailable(2, 16)).toBe(false);
  expect(sideAvailable(3, 16)).toBe(true);
  expect(sideAvailable(3, 60)).toBe(true);
  expect(sideAvailable(3, 7)).toBe(false);
  expect(sideAvailable(3, 13)).toBe(false);
});
test("applyWornSkins makes each player's own worn skin the starting draft", () => {
  const a = {
    name: "a",
    id: "1",
    own: { 2: [7], 3: [16] },
    skins: {
      2: { 7: { kit: 639, seed: 345, wear: 0.09, stickers: [] } },
      3: { 16: { kit: 1266, seed: 273, wear: 0.129, stickers: [] } },
    },
  };
  const b = {
    name: "b",
    id: "2",
    own: { 2: [7], 3: [16] },
    skins: {
      2: { 7: { kit: 302, seed: 11, wear: 0.02, stickers: [] } },
      3: { 16: { kit: 695, seed: 22, wear: 0.03, stickers: [] } },
    },
  };
  const da = applyWornSkins(a);
  const db = applyWornSkins(b);
  expect(da.teams[2].picks[7].kit).toBe(639);
  expect(da.teams[3].picks[16].kit).toBe(1266);
  expect(db.teams[2].picks[7].kit).toBe(302);
  expect(db.teams[3].picks[16].kit).toBe(695);
  expect(da.teams[2].picks[7].kit).not.toBe(db.teams[2].picks[7].kit);
});
test("knives never carry sticker arrays from worn skins or old drafts", () => {
  const p = {
    name: "k",
    id: "9",
    own: { 2: [507] },
    skins: {
      2: {
        507: {
          kit: 416,
          seed: 120,
          wear: 0.05,
          stickers: [{ slot: 0, id: 5000, wear: 0.2, rotation: 0 }],
        },
      },
    },
  };
  const d = applyWornSkins(p);
  expect(d.teams[2].knife).toBe(507);
  expect(d.teams[2].picks[507].stickers).toBe(null);
  expect(readPlan(d).teams[2].picks[507].stickers).toBe(null);
  const dirty = preset();
  dirty.teams[2].picks[507].stickers = [];
  expect(readPlan(dirty).teams[2].picks[507].stickers).toBe(null);
});

test("one slot for all knives including stock models, and no invented finishes", () => {
  const p = {
    own: { 2: [59, 515, 42, 999], 3: [42, 7] },
    skins: { 3: { 7: { kit: 999999 } } },
  };
  expect(ownedSlots(p, 2)).toEqual([42]);
  expect(firstOwned(p, 2)).toBe(42);
  expect(original(p, 2, 42).id).toBe(515);
  expect(original(p, 3, 42).name).toBe("默认刀");
  expect(original(p, 3, 7).label).toBe("涂装 #999999");
  expect(original(p, 2, 7)).toBeUndefined();
});
test("only the edited gun is exported and switching finishes drops original stickers", () => {
  const p = {
    own: { 2: [7, 515], 3: [16] },
    skins: {
      2: {
        7: {
          kit: 639,
          wear: 0.12,
          seed: 14,
          stickers: [{ slot: 1, id: 4963, wear: 0, rotation: 0 }],
        },
      },
    },
  };
  const draft = applyWornSkins(p);
  const ak = equipped(draft.teams[2], 7);
  expect(ak.keep).toBe(true);
  const pick = selectKit(ak, skin(preset().teams[2].picks[7]));
  expect(pick.stickers).toEqual([]);
  const edited = put(draft, 2, pick);
  expect(
    Object.values(edited.teams)
      .flatMap((t) => Object.values(t.picks))
      .filter((x) => !x.keep),
  ).toEqual([pick]);
  const custom = preset("major").teams[2].picks[7];
  expect(selectKit(custom, skin(custom)).stickers).toEqual(custom.stickers);
  expect(selectKit(custom, skin(ak)).stickers).toEqual([]);
  expect(preset().teams[2].picks[7].stickers).toEqual([]);
});
