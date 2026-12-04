import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { RuleSet } from "../lib/bindings/RuleSet";
import type { RulesList } from "../lib/bindings/RulesList";
import { toasts } from "../lib/toasts.svelte";
import { HF, HKF, PRESET_ID, customRules, fakeId, mockBackend } from "../test/fixtures";
import Rules from "./Rules.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const HKF_SUMMARY = "4 rounds + 1 optional · Hand, Knee, Foot · making book";

const rulesList = (): RulesList => ({
  presets: [
    { rules: HF, summary: "4 rounds · Hand, Foot" },
    { rules: HKF, summary: HKF_SUMMARY },
    { rules: { ...customRules(), notes: "Our house rules." }, summary: HKF_SUMMARY },
  ],
  notices: [],
});

test("built-ins are read only and custom ones editable", async () => {
  mockBackend({ rules_list: rulesList });
  const { container } = render(Rules);
  expect(screen.getByRole("heading", { level: 1, name: "Rules" })).toBeTruthy();
  expect(screen.getByText("Built-in rules can't be changed: duplicate them to make your own.")).toBeTruthy();
  expect(await screen.findByRole("heading", { level: 2, name: "House rules" })).toBeTruthy();
  expect(screen.getByRole("heading", { level: 2, name: "Hand & Foot" })).toBeTruthy();
  expect([...container.querySelectorAll("span.tag")].map((t) => t.textContent)).toEqual(["Built in", "Built in"]);
  expect(screen.getByText("4 rounds · Hand, Foot")).toBeTruthy();
  expect(screen.getAllByText(HKF_SUMMARY)).toHaveLength(2);
  expect([...container.querySelectorAll("p.faint")].map((p) => p.textContent)).toContain("Our house rules.");
  const edits = screen.getAllByRole("link", { name: "Edit" });
  expect(edits).toHaveLength(1);
  expect(edits[0].classList.contains("button")).toBe(true);
  expect(edits[0].classList.contains("primary")).toBe(true);
  expect(edits[0].getAttribute("href")).toBe(`#/rules/${PRESET_ID}`);
  expect(screen.getAllByRole("button", { name: "Duplicate" })).toHaveLength(3);
  expect(screen.getAllByRole("button", { name: "Delete…" })).toHaveLength(1);
});

test("duplicate saves a copy and opens it", async () => {
  const copyId = fakeId(9);
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  const duplicate = vi.fn(async ({ rules }: { rules: RuleSet }) => {
    await held;
    return { ...rules, id: copyId, builtin: false, name: `${rules.name} (copy)` };
  });
  mockBackend({ rules_list: rulesList, duplicate_preset: duplicate });
  render(Rules);
  await screen.findByRole("heading", { level: 2, name: "House rules" });
  const hkfDuplicate = screen.getAllByRole("button", { name: "Duplicate" })[1];
  await fireEvent.click(hkfDuplicate);
  await fireEvent.click(hkfDuplicate);
  release();
  await waitFor(() => expect(location.hash).toBe(`#/rules/${copyId}`));
  expect(duplicate).toHaveBeenCalledTimes(1);
  expect(duplicate).toHaveBeenCalledWith({ rules: HKF });
});

test("delete asks first and says games keep their copy", async () => {
  const deletePreset = vi.fn(() => null);
  mockBackend({ rules_list: rulesList, delete_preset: deletePreset });
  render(Rules);
  await screen.findByRole("heading", { level: 2, name: "House rules" });
  await fireEvent.click(screen.getByRole("button", { name: "Delete…" }));
  expect(screen.getByText("Delete these rules?")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Keep" })).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(screen.queryByRole("heading", { level: 2, name: "House rules" })).toBeNull());
  expect(deletePreset).toHaveBeenCalledTimes(1);
  expect(deletePreset).toHaveBeenCalledWith({ id: PRESET_ID });
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([
    ["Rules deleted. Games played with them keep their own copy.", false],
  ]);
});
