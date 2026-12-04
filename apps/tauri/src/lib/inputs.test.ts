import { expect, test } from "vitest";
import { parsePoints } from "./inputs";

test("parses points forgivingly", () => {
  expect(parsePoints("")).toBe(0);
  expect(parsePoints("85")).toBe(85);
  expect(parsePoints("-85")).toBe(85);
  expect(parsePoints("1,240")).toBe(1240);
  expect(parsePoints("99999999999")).toBe(4294967295);
});
