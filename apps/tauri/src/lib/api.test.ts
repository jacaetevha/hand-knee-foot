import { expect, test } from "vitest";
import { commandError } from "../test/fixtures";
import { errorMessage, isCommandError } from "./api";

test("errorMessage reads command errors, errors and strings", () => {
  expect(errorMessage(commandError("game", "nope"))).toBe("nope");
  expect(errorMessage(new Error("x"))).toBe("x");
  expect(errorMessage("y")).toBe("y");
});

test("isCommandError checks the shape", () => {
  expect(isCommandError({ kind: "game", message: "m", details: null })).toBe(true);
  expect(isCommandError(new Error())).toBe(false);
  expect(isCommandError(null)).toBe(false);
});
