import { expect, test } from "vitest";
import { parsePoints, parseSigned } from "./inputs";

test("parses points forgivingly", () => {
  expect(parsePoints("")).toBe(0);
  expect(parsePoints("85")).toBe(85);
  expect(parsePoints("-85")).toBe(85);
  expect(parsePoints("1,240")).toBe(1240);
  expect(parsePoints("99999999999")).toBe(4294967295);
});

test("parses signed numbers forgivingly", () => {
  expect(parseSigned("")).toBe(0);
  expect(parseSigned("-")).toBe(0);
  expect(parseSigned(" -100")).toBe(-100);
  expect(parseSigned("1,500")).toBe(1500);
  expect(parseSigned("1.5")).toBe(1);
  expect(parseSigned("\u2212100")).toBe(-100);
  expect(parseSigned("-99999999999")).toBe(-2147483648);
  expect(parseSigned("99999999999999999999999")).toBe(2147483647);
});
