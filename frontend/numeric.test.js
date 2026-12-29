import { expect, test } from "bun:test";
import { parseNumericInput } from "./numeric";

test("parseNumericInput parses, rounds, and clamps numeric text", () => {
  expect(parseNumericInput("0.25", 0, 1, 0.001)).toBe(0.25);
  expect(parseNumericInput("0.12345678", 0, 1, 0.001)).toBe(0.123457);
  expect(parseNumericInput("12.6", 0, 100, 1)).toBe(13);
  expect(parseNumericInput("12.4", 0, 100, 1)).toBe(12);
  expect(parseNumericInput("999", 0, 1, 0.001)).toBe(1);
  expect(parseNumericInput("-2", 0, 1, 0.001)).toBe(0);
  expect(parseNumericInput("-33.3333333", -180, 180, 0.1)).toBe(-33.333333);
  expect(parseNumericInput("0", -180, 180, 1)).toBe(0);
});

test("parseNumericInput returns null for blank or non-finite input", () => {
  for (const bad of [
    "",
    "   ",
    "\t",
    "abc",
    "NaN",
    "Infinity",
    "-Infinity",
    "0x10zz",
  ]) {
    expect(parseNumericInput(bad, 0, 1, 0.001)).toBeNull();
  }
});
