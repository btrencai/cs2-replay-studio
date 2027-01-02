import { expect, test } from "bun:test";
import {
  catalog,
  guns,
  weaponOrder,
  loadoutSlots,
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
  hasUnsavedDrafts,
  resumeDraft,
  draftForOpen,
} from "./model";
test("every weapon and knife in the catalog is reachable", () => {
  const all = weaponOrder;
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
test("gallery mode persists separately from loadouts and older profiles default to thumbnails", () => {
  const settings = initial();
  expect(settings.galleryView).toBe("grid");
  const restored = restore({ ...settings, galleryView: "list" });
  expect(restored.galleryView).toBe("list");
  expect(restored.draft).toEqual(settings.draft);
  for (const galleryView of [undefined, null, "unknown"]) {
    expect(restore({ ...settings, galleryView }).galleryView).toBe("grid");
  }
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

test("CT and T menus overlay the player's server slots without inventing held skins", () => {
  const player = {
    own: { 2: [4, 7, 515, 5030], 3: [16, 61, 515, 5030] },
    slots: {
      2: { 8: 33, 9: 19, 10: 25, 11: 26 },
      3: {
        2: 61,
        3: 3,
        4: 2,
        5: 36,
        8: 33,
        9: 27,
        10: 25,
        11: 26,
        15: 40,
        16: 16,
        17: 60,
      },
    },
  };
  const ct = loadoutSlots(player, 3);
  expect(ct).toEqual([
    16, 60, 10, 9, 40, 42, 5030, 61, 1, 36, 2, 3, 34, 33, 26, 25, 27,
  ]);
  expect(loadoutSlots(player, 2)).toEqual([
    7, 13, 9, 40, 39, 42, 5030, 4, 1, 36, 2, 30, 17, 33, 19, 26, 25,
  ]);
  expect(ownedSlots(player, 3)).toEqual([16, 42, 5030, 61]);
  expect(original(player, 3, 60)).toBeUndefined();
  expect(sideAvailable(3, 10)).toBe(true);
  expect(sideAvailable(2, 10)).toBe(false);
  const other = { ...player, slots: { 3: { 2: 61, 17: 16 } } };
  expect(loadoutSlots(other, 3)).not.toContain(27);
  expect(loadoutSlots(other, 3)).toContain(23);
});
test("missing menu data uses team defaults plus confirmed items, never the global catalog", () => {
  const player = { own: { 3: [16, 61, 42, 59, 5030, 31] } };
  const ids = loadoutSlots(player, 3);
  expect(ids.slice(0, 3)).toEqual([16, 60, 10]);
  expect(ids.filter((id) => id === 42)).toHaveLength(1);
  expect(ids).toContain(31);
  expect(ids).not.toContain(7);
  expect(loadoutSlots(player, 2)).not.toContain(10);
});

function expectPlainError(fn) {
  let caught;
  try {
    fn();
  } catch (e) {
    caught = e;
  }
  expect(caught).toBeInstanceOf(Error);
  expect(caught).not.toBeInstanceOf(TypeError);
}

test("restore isolates corrupted or expired saved plans and keeps valid settings", () => {
  const base = initial();
  const good = {
    name: "好用方案",
    updated: 1700000000000,
    plan: preset("ice"),
  };
  const expired = preset("kit");
  expired.teams[2].picks[7].kit = 999999;
  const badSticker = preset();
  badSticker.teams[2].picks[7].stickers = [null];
  const raw = {
    ...base,
    theme: "dark",
    side: 3,
    galleryView: "list",
    preferredPlayer: "76561198000000000",
    favorites: ["7-639", 123, null, "16-1266"],
    saved: [
      null,
      42,
      { name: 99, updated: 1, plan: preset() },
      { name: "bad-date", updated: NaN, plan: preset() },
      { name: "过期皮肤", updated: 2, plan: expired },
      { name: "空方案", updated: 3, plan: null },
      { name: "坏印花", updated: 4, plan: badSticker },
      good,
    ],
  };
  const warnings = [];
  const origWarn = console.warn;
  console.warn = (...args) => warnings.push(args);
  let restored;
  try {
    restored = restore(JSON.parse(JSON.stringify(raw)));
  } finally {
    console.warn = origWarn;
  }
  expect(restored.saved).toEqual([good]);
  expect(restored.theme).toBe("dark");
  expect(restored.side).toBe(3);
  expect(restored.galleryView).toBe("list");
  expect(restored.favorites).toEqual(["7-639", "16-1266"]);
  expect(restored.preferredPlayer).toBe("76561198000000000");
  expect(restored.draft).toEqual(base.draft);

  // A damaged active draft must not lock the whole library into read-only mode either.
  console.warn = () => {};
  try {
    const badDraft = restore({ ...raw, saved: [good], draft: expired });
    expect(badDraft.draft).toEqual(initial().draft);
    expect(badDraft.saved).toEqual([good]);
  } finally {
    console.warn = origWarn;
  }
  expect(warnings.length).toBeGreaterThan(0);
});

test("restore handles null input and defaults missing or unknown theme to light", () => {
  expect(restore(null)).toEqual(initial());
  expect(restore(undefined)).toEqual(initial());
  const { theme, ...withoutTheme } = initial();
  void theme;
  for (const value of [undefined, null, "neon", 0, {}]) {
    const restored = restore({ ...withoutTheme, theme: value });
    expect(restored.theme).toBe("light");
    expect(restored.theme).toBe(initial().theme);
  }
  expect(restore({ ...initial(), theme: "dark" }).theme).toBe("dark");
  expectPlainError(() => restore("corrupted json string"));
  expectPlainError(() => restore([1, 2]));
  expectPlainError(() => restore({ ...initial(), version: 2 }));
});

test("readPlan rejects null and non-object entries with contextual Error instead of TypeError", () => {
  const nullPick = preset();
  nullPick.teams[2].picks[7] = null;
  const stringPick = preset();
  stringPick.teams[2].picks[7] = "broken";
  const nullSticker = preset();
  nullSticker.teams[2].picks[7].stickers = [null];
  const nullTeam = preset();
  nullTeam.teams[2] = null;
  for (const raw of [
    null,
    undefined,
    7,
    "nope",
    [],
    [null],
    [undefined, { id: 7 }],
    [{ ...preset().teams[2].picks[7], id: null }],
    nullPick,
    stringPick,
    nullSticker,
    nullTeam,
    { version: 3, teams: "bad" },
    { version: 3, teams: { 2: { knife: 515, picks: 123 } } },
  ]) {
    expectPlainError(() => readPlan(raw));
  }
  // Valid legacy entries still apply after mixed validation.
  const ok = readPlan([{ id: 7, kit: 302, wear: 0.2, seed: 1, keep: false }]);
  expect(ok.teams[3].picks[7].kit).toBe(302);
});

test("applyWornSkins skips unknown weapon and knife IDs without producing partial Choice", () => {
  const p = {
    name: "u",
    id: "u",
    own: { 2: [501, 9999, 42, 7], 3: [501] },
    skins: {
      2: {
        501: { kit: 639, seed: 12, wear: 0.1, stickers: [] },
        9999: { kit: 302, seed: 5, wear: 0.2, stickers: [] },
        7: { kit: 888888, seed: 5, wear: 0.2, stickers: [] },
      },
      3: {
        501: { kit: 1110, seed: 10, wear: 0.15, stickers: [] },
      },
    },
  };
  const out = applyWornSkins(p);
  expect(knives.some((k) => k.id === out.teams[2].knife)).toBe(true);
  expect(out.teams[2].picks[501]).toBeUndefined();
  expect(out.teams[2].picks[9999]).toBeUndefined();
  for (const side of [2, 3]) {
    for (const [key, choice] of Object.entries(out.teams[side].picks)) {
      expect(choice.id).toBe(Number(key));
      expect(guns[choice.id]).toBeDefined();
      expect(guns[choice.id].skins.some((s) => s.id === choice.kit)).toBe(true);
      expect(typeof choice.keep).toBe("boolean");
      expect(Number.isFinite(choice.seed)).toBe(true);
      expect(Number.isFinite(choice.wear)).toBe(true);
      expect(choice.stickers === null || Array.isArray(choice.stickers)).toBe(
        true,
      );
    }
  }
  expect(readPlan(out).teams[2].picks[7].id).toBe(7);
});

test("hasUnsavedDrafts detects both active and stashed player edits", () => {
  const a = { name: "a", id: "a", own: { 2: [7], 3: [16] }, skins: {} };
  const b = { name: "b", id: "b", own: { 2: [4], 3: [16] }, skins: {} };
  const m = {
    file: "a.dem",
    info: { map: "de_dust2", patch: 1, key: "k", players: [a, b] },
  };
  const cleanA = applyWornSkins(a);
  const cleanB = applyWornSkins(b);
  expect(hasUnsavedDrafts(m, "a", cleanA, new Map())).toBe(false);
  const dirtyA = put(cleanA, 2, {
    ...cleanA.teams[2].picks[7],
    kit: skin(cleanA.teams[2].picks[7]).id,
    keep: false,
  });
  expect(hasUnsavedDrafts(m, "a", dirtyA, new Map())).toBe(true);
  expect(hasUnsavedDrafts(m, "b", cleanB, new Map([["a", dirtyA]]))).toBe(true);
  expect(hasUnsavedDrafts(m, "b", cleanB, new Map([["a", cleanA]]))).toBe(
    false,
  );
  // Equivalent JSON with reversed object key order must not trigger a false dirty prompt.
  const reordered = JSON.parse(
    JSON.stringify(cleanA, (_key, value) =>
      value && typeof value === "object" && !Array.isArray(value)
        ? Object.fromEntries(Object.entries(value).reverse())
        : value,
    ),
  );
  expect(hasUnsavedDrafts(m, "a", reordered, new Map())).toBe(false);
  reordered.teams[2].picks[7].wear += 0.001;
  expect(hasUnsavedDrafts(m, "a", reordered, new Map())).toBe(true);
});

test("hasUnsavedDrafts ignores a stale stash of the current player but keeps detecting others", () => {
  const a = { name: "a", id: "a", own: { 2: [7], 3: [16] }, skins: {} };
  const b = { name: "b", id: "b", own: { 2: [4], 3: [16] }, skins: {} };
  const m = {
    file: "a.dem",
    info: { map: "de_dust2", patch: 1, key: "k", players: [a, b] },
  };
  const cleanA = applyWornSkins(a);
  const cleanB = applyWornSkins(b);
  const editA = put(cleanA, 2, {
    ...cleanA.teams[2].picks[7],
    keep: false,
    wear: cleanA.teams[2].picks[7].wear + 0.001,
  });
  const editB = put(cleanB, 2, {
    ...cleanB.teams[2].picks[4],
    keep: false,
    wear: cleanB.teams[2].picks[4].wear + 0.001,
  });
  // Edit A, switch to B (stash old A), switch back to A, undo A: the stale
  // stashed A must not be reported as an unsaved edit of the current player.
  const staleA = new Map([["a", editA]]);
  expect(hasUnsavedDrafts(m, "a", editA, new Map())).toBe(true);
  expect(hasUnsavedDrafts(m, "a", cleanA, staleA)).toBe(false);
  expect(hasUnsavedDrafts(m, "a", editA, staleA)).toBe(true);
  // Other players' stashed edits are still unsaved work that an import discards.
  const stashedB = new Map([
    ["a", editA],
    ["b", editB],
  ]);
  expect(hasUnsavedDrafts(m, "a", cleanA, stashedB)).toBe(true);
  expect(hasUnsavedDrafts(m, "a", cleanA, new Map([["b", cleanB]]))).toBe(
    false,
  );
  // Even with the current player's stash stale, the other player's edit counts.
  expect(
    hasUnsavedDrafts(
      m,
      "a",
      cleanA,
      new Map([
        ["a", editA],
        ["b", editB],
      ]),
    ),
  ).toBe(true);
});

test("resumeDraft only restores a tagged draft matching replay key and player", () => {
  const a = { name: "a", id: "a", own: { 2: [7], 3: [16] }, skins: {} };
  const b = { name: "b", id: "b", own: { 2: [4], 3: [16] }, skins: {} };
  const m = {
    file: "a.dem",
    info: { map: "de_dust2", patch: 1, key: "match-key-a", players: [a, b] },
  };
  const cleanA = applyWornSkins(a);
  const editA = put(cleanA, 2, {
    ...cleanA.teams[2].picks[7],
    keep: false,
    wear: cleanA.teams[2].picks[7].wear + 0.001,
  });
  const settings = {
    ...initial(),
    preferredPlayer: "a",
    draft: editA,
    draftKey: m.info.key,
  };
  // Full JSON persistence round trip keeps the identity and the draft.
  const restored = restore(JSON.parse(JSON.stringify(settings)));
  expect(restored.draftKey).toBe(m.info.key);
  expect(restored.preferredPlayer).toBe("a");
  expect(restored.draft).toEqual(editA);
  // Only the first open of the replay may resume; re-importing the same file
  // later (even after confirming discard of edits) starts from worn skins.
  expect(resumeDraft(restored, m.info.key, "a", false)).toBeUndefined();
  expect(resumeDraft(restored, m.info.key, "a", true)).toEqual(editA);
  // A different replay, a different player or a missing player id never matches.
  expect(resumeDraft(restored, "match-key-b", "a", true)).toBeUndefined();
  expect(resumeDraft(restored, m.info.key, "b", true)).toBeUndefined();
  expect(resumeDraft(restored, m.info.key, undefined, true)).toBeUndefined();
  // Untagged legacy profiles (no draftKey) never get their draft restored.
  const legacy = restore({ ...settings, draftKey: undefined });
  expect(legacy.draftKey).toBeUndefined();
  expect("draftKey" in legacy).toBe(false);
  expect(resumeDraft(legacy, m.info.key, "a", true)).toBeUndefined();
  // Invalid draftKey values are dropped like other invalid optional fields.
  for (const bad of [null, 7, {}, [], true, ""]) {
    const origWarn = console.warn;
    console.warn = () => {};
    try {
      const r = restore({ ...settings, draftKey: bad });
      expect(r.draftKey).toBeUndefined();
      expect(resumeDraft(r, m.info.key, "a", true)).toBeUndefined();
    } finally {
      console.warn = origWarn;
    }
  }
  // A corrupted draft falls back to the default draft and loses its tag.
  const expired = preset("kit");
  expired.teams[2].picks[7].kit = 999999;
  const origWarn = console.warn;
  console.warn = () => {};
  try {
    const broken = restore({ ...settings, draft: expired });
    expect(broken.draft).toEqual(initial().draft);
    expect(broken.draftKey).toBeUndefined();
    expect(resumeDraft(broken, m.info.key, "a", true)).toBeUndefined();
  } finally {
    console.warn = origWarn;
  }
});

test("draftForOpen resumes only on the first open and never after a confirmed re-import", () => {
  const a = { name: "a", id: "a", own: { 2: [7], 3: [16] }, skins: {} };
  const b = { name: "b", id: "b", own: { 2: [4], 3: [16] }, skins: {} };
  const m = {
    file: "a.dem",
    info: { map: "de_dust2", patch: 1, key: "match-key-a", players: [a, b] },
  };
  const cleanA = applyWornSkins(a);
  const cleanB = applyWornSkins(b);
  const editA = put(cleanA, 2, {
    ...cleanA.teams[2].picks[7],
    keep: false,
    wear: cleanA.teams[2].picks[7].wear + 0.001,
  });
  const saved = {
    ...initial(),
    preferredPlayer: "a",
    draft: editA,
    draftKey: m.info.key,
  };
  // First open (bootstrap) of the matching replay resumes the tagged draft.
  expect(draftForOpen(saved, m.info.key, a, true, cleanA)).toEqual(editA);
  // A later import of the same file — including after the user confirmed
  // discarding the draft — starts from the worn loadout, never the old draft.
  expect(draftForOpen(saved, m.info.key, a, false, cleanA)).toEqual(cleanA);
  // ...but the player who was not selected gets their own worn loadout.
  expect(draftForOpen(saved, m.info.key, b, true, cleanB)).toEqual(cleanB);
  // Missing identity/player always falls back to worn skins.
  expect(
    draftForOpen(
      { ...initial(), preferredPlayer: "a", draft: editA },
      m.info.key,
      a,
      true,
      cleanA,
    ),
  ).toEqual(cleanA);
  expect(draftForOpen(saved, "match-key-b", a, true, cleanA)).toEqual(cleanA);
});

test("first open is derived from an empty matchRef so manual import, drag-drop and retry all resume", () => {
  const a = { name: "a", id: "a", own: { 2: [7], 3: [16] }, skins: {} };
  const m = {
    file: "a.dem",
    info: { map: "de_dust2", patch: 1, key: "match-key-a", players: [a] },
  };
  const cleanA = applyWornSkins(a);
  const editA = put(cleanA, 2, {
    ...cleanA.teams[2].picks[7],
    keep: false,
    wear: cleanA.teams[2].picks[7].wear + 0.001,
  });
  const saved = {
    ...initial(),
    preferredPlayer: "a",
    draft: editA,
    draftKey: m.info.key,
  };
  // Mirrors open(): firstOpen is read before the match is replaced.
  const openDraft = (matchRef) => {
    const firstOpen = !matchRef;
    return draftForOpen(saved, m.info.key, a, firstOpen, cleanA);
  };
  // No match loaded yet: bootstrap, manual import, drag-drop, retry all resume.
  for (const matchRef of [undefined, null]) {
    expect(openDraft(matchRef)).toEqual(editA);
  }
  // Re-import while a match is already loaded: discard path starts clean.
  expect(openDraft({ file: "a.dem" })).toEqual(cleanA);
});
