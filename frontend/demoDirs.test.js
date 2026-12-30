import { expect, test } from "bun:test";
import { formatDirLabel, parseCustomDirs } from "./demoDirs";

test("custom demo folder overrides ignore invalid and unrelated entries", () => {
  expect(parseCustomDirs(null)).toEqual({});
  expect(parseCustomDirs("")).toEqual({});
  expect(parseCustomDirs("{bad json")).toEqual({});
  expect(parseCustomDirs("[]")).toEqual({});
  expect(parseCustomDirs('"str"')).toEqual({});
  expect(
    parseCustomDirs(
      JSON.stringify({
        perfect: "  D:\\PWA Demo  ",
        "5e": "E:\\5E\\demo",
        cs2: "   ",
        other: "C:\\other",
        extra: 42,
      }),
    ),
  ).toEqual({ perfect: "D:\\PWA Demo", "5e": "E:\\5E\\demo" });
});

test("directory labels shorten deep Windows and UNC paths", () => {
  expect(formatDirLabel("D:\\5EDemo")).toBe("D:\\5EDemo");
  expect(formatDirLabel("C:\\Games\\csgo\\replays")).toBe(
    "C:\\Games\\csgo\\replays",
  );
  expect(
    formatDirLabel("C:\\Users\\admin\\AppData\\Roaming\\Wmpvp\\demo\\"),
  ).toBe("C:\\…\\Wmpvp\\demo");
  expect(formatDirLabel("D:/5E/custom_download/demo")).toBe(
    "D:\\5E\\custom_download\\demo",
  );
  expect(formatDirLabel("\\\\nas\\share\\cs2\\replays\\2026\\demo")).toBe(
    "\\\\nas\\…\\2026\\demo",
  );
  expect(formatDirLabel("   ")).toBe("");
});
