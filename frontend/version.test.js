import { expect, test } from "bun:test";
import { currentVersion, newer } from "./version";
import config from "../src-tauri/tauri.conf.json";
import cargo from "../src-tauri/Cargo.toml";

test("desktop and frontend versions match the release tag", () => {
  expect(config.version).toBe(currentVersion);
  expect(cargo.package.version).toBe(currentVersion);
  const tag = process.env.RELEASE_TAG;
  if (tag) {
    expect(tag).toMatch(/^v\d+\.\d+\.\d+(-[a-zA-Z0-9.-]+)?$/);
    expect(tag.split("-")[0]).toBe("v" + currentVersion);
  }
});
test("compare stable versions numerically and reject CI builds", () => {
  expect(newer("v1.0.0", "1.0.0")).toBe(false);
  expect(newer("v1.0.12", "1.0.9")).toBe(true);
  expect(newer("1.10.0", "1.9.7")).toBe(true);
  expect(newer("2.0.0", "1.99.99")).toBe(true);
  expect(newer("v1.10.5", "2.0.0")).toBe(false);
  for (const bad of ["v12-main.1", "v1.2.0-beta.1", "1.0", "1.00.1", ""])
    expect(() => newer(bad)).toThrow();
});
