import { expect, test } from "bun:test";
import { ownSlots } from "./simple";

test("loadout board lists each side's own weapons, not the other side's", () => {
  const player = {
    name: "p",
    id: "1",
    own: { 2: [4, 7, 515, 5030], 3: [16, 61, 515, 5030] },
    skins: {},
  };
  expect(ownSlots(player, 2)).toEqual([7, 4, 42, 5030]);
  expect(ownSlots(player, 3)).toEqual([16, 61, 42, 5030]);
  expect(ownSlots(player, 3)).not.toContain(7);
});
