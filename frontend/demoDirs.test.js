import { expect, test } from "bun:test";
import {
  baseNameOf,
  formatDirLabel,
  formatFileSize,
  formatRelativeTime,
  parentDirOf,
  parseCustomDirs,
  parseRecentPaths,
  pushRecentPath,
} from "./demoDirs";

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

test("recent import paths deduplicate and cap history", () => {
  expect(parseRecentPaths("bad")).toEqual([]);
  expect(parseRecentPaths('["a", "A", " ", 7, "b"]')).toEqual(["a", "b"]);
  const list = pushRecentPath(["A:\\1.zip", "B:\\2.zip"], "a:\\1.zip");
  expect(list).toEqual(["a:\\1.zip", "B:\\2.zip"]);
  expect(pushRecentPath(["1", "2", "3", "4"], "5")).toEqual([
    "5",
    "1",
    "2",
    "3",
  ]);
});

test("parent and base names handle drive roots and UNC paths", () => {
  expect(parentDirOf("C:\\a.dem")).toBe("C:\\");
  expect(parentDirOf("D:/demos/sub/a.zip")).toBe("D:\\demos\\sub");
  expect(parentDirOf("\\\\nas\\share\\a.dem")).toBe("\\\\nas\\share");
  expect(parentDirOf("plain.dem")).toBe("");
  expect(baseNameOf("D:/demos/922193_0.zip")).toBe("922193_0.zip");
});

test("file sizes and relative times render readable labels", () => {
  expect(formatFileSize(512 * 1024)).toBe("512 KB");
  expect(formatFileSize(18 * 1024 * 1024)).toBe("18.0 MB");
  const now = new Date(2026, 11, 30, 15, 0).getTime();
  expect(formatRelativeTime(new Date(2026, 11, 30, 9, 5).getTime(), now)).toBe(
    "今天 09:05",
  );
  expect(formatRelativeTime(new Date(2026, 11, 29, 23, 4).getTime(), now)).toBe(
    "昨天 23:04",
  );
  expect(formatRelativeTime(new Date(2026, 11, 2, 12, 0).getTime(), now)).toBe(
    "12月2日",
  );
});
