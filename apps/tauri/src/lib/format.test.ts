import { expect, test } from "vitest";
import { points, signed } from "./format";

test("groups thousands", () => {
  expect(points(0)).toBe("0");
  expect(points(999)).toBe("999");
  expect(points(4860)).toBe("4,860");
  expect(points(1_234_567)).toBe("1,234,567");
  expect(points(-305)).toBe("-305");
  expect(points(-10_365)).toBe("-10,365");
});

test("signs", () => {
  expect(signed(1240)).toBe("+1,240");
  expect(signed(-305)).toBe("-305");
  expect(signed(0)).toBe("0");
});
