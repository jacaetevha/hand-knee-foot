import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { RuleSet } from "../lib/bindings/RuleSet";
import type { RulesProblem } from "../lib/bindings/RulesProblem";
import { toasts } from "../lib/toasts.svelte";
import { PRESET_ID, commandError, customRules, mockBackend } from "../test/fixtures";
import RuleEditor from "./RuleEditor.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const NOTES = "Red threes are worth 100.";

function saved(): RuleSet {
  return { ...customRules(), notes: NOTES };
}

const loadPreset = () => ({ value: saved(), revision: "r1" });

/** The core's answer, as far as these tests need it: a nameless rule set has a problem. */
function checkRules({ rules }: { rules: RuleSet }): RulesProblem[] {
  return rules.name.trim() === "" ? [{ field: "name", message: "the rule set needs a name" }] : [];
}

function saveButton(): HTMLButtonElement {
  return screen.getByRole("button", { name: "Save rules" }) as HTMLButtonElement;
}

function notesBox(): HTMLTextAreaElement {
  return screen.getByRole("textbox", { name: "Notes (shown while scoring; not enforced)" }) as HTMLTextAreaElement;
}

test("shows every section for custom rules", async () => {
  const check = vi.fn(checkRules);
  mockBackend({ load_preset: loadPreset, check_rules: check });
  const { container } = render(RuleEditor, { id: PRESET_ID });
  expect(await screen.findByRole("heading", { level: 1, name: "Edit rules" })).toBeTruthy();
  expect(screen.getByDisplayValue("House rules")).toBeTruthy();
  expect(screen.getByText("Round 5")).toBeTruthy();
  expect(screen.getByRole("checkbox", { name: "Knee" })).toBeTruthy();
  expect(screen.getByText("Cards in a book")).toBeTruthy();
  expect(screen.getAllByDisplayValue("Wild").some((e) => e instanceof HTMLInputElement)).toBe(true);
  expect(screen.getAllByText("Wild cards allowed").length).toBeGreaterThan(0);
  expect(screen.getAllByRole("option", { name: "7s" }).length).toBeGreaterThan(0);
  expect(screen.getByRole("heading", { level: 2, name: "Making book" })).toBeTruthy();
  expect(screen.getByText("Going down first bonus")).toBeTruthy();
  await waitFor(() => expect(check).toHaveBeenCalled());
  const save = saveButton();
  expect(save.classList.contains("primary")).toBe(true);
  expect(save.classList.contains("big")).toBe(true);
  expect(save.disabled).toBe(true);
  expect(container.textContent).not.toContain("problem");
});

test("built-in or missing rules can't be edited", async () => {
  mockBackend({
    load_preset: () => {
      throw commandError("builtin_read_only", "built-in presets cannot be changed or deleted");
    },
  });
  const first = render(RuleEditor, { id: "builtin-hkf" });
  expect(await screen.findByRole("heading", { level: 2, name: "Can't edit these rules" })).toBeTruthy();
  expect(screen.getByText("Built-in rules can't be changed. Duplicate them to make your own.")).toBeTruthy();
  const all = screen.getByRole("link", { name: "All rules" });
  expect(all.getAttribute("href")).toBe("#/rules");
  expect(all.classList.contains("button")).toBe(true);
  expect(all.classList.contains("primary")).toBe(true);
  first.unmount();

  mockBackend({
    load_preset: () => {
      throw commandError("not_found", "presets/no-such-rules.json not found");
    },
  });
  render(RuleEditor, { id: "no-such-rules" });
  expect(await screen.findByText("These rules don't exist any more.")).toBeTruthy();
});

test("problems show next to their section and block saving", async () => {
  mockBackend({ load_preset: loadPreset, check_rules: checkRules });
  const { container } = render(RuleEditor, { id: PRESET_ID });
  const name = await screen.findByRole("textbox", { name: "Name" });
  await fireEvent.input(name, { target: { value: "" } });
  const section = [...container.querySelectorAll("section.card")].find(
    (s) => s.querySelector("h2")?.textContent === "Name and notes",
  );
  await waitFor(() => expect(section?.querySelector("ul.issues")).not.toBeNull());
  const issues = section?.querySelector("ul.issues");
  expect(issues?.getAttribute("role")).toBe("alert");
  expect([...(issues?.querySelectorAll("li") ?? [])].map((li) => li.textContent)).toEqual([
    "the rule set needs a name",
  ]);
  expect(container.querySelectorAll("ul.issues")).toHaveLength(1);
  expect(container.querySelector(".page-header span.error")?.textContent).toBe("1 problem to fix");
  expect(saveButton().disabled).toBe(true);
});

test("saving sends the revision and returns to Rules", async () => {
  const savePreset = vi.fn(({ rules }: { rules: RuleSet }) => ({ value: rules, revision: "r2" }));
  mockBackend({ load_preset: loadPreset, check_rules: checkRules, save_preset: savePreset });
  render(RuleEditor, { id: PRESET_ID });
  await screen.findByRole("heading", { level: 1, name: "Edit rules" });
  await fireEvent.input(notesBox(), { target: { value: "Jokers are wild." } });
  await waitFor(() => expect(saveButton().disabled).toBe(false));
  await fireEvent.click(saveButton());
  await fireEvent.click(saveButton());
  await waitFor(() => expect(location.hash).toBe("#/rules"));
  expect(savePreset).toHaveBeenCalledTimes(1);
  expect(savePreset).toHaveBeenCalledWith({ rules: { ...saved(), notes: "Jokers are wild." }, expected: "r1" });
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Saved “House rules”.", false]]);
});

test("a conflict offers Reload theirs or Overwrite with mine", async () => {
  const load = vi.fn(loadPreset);
  const overwrite = vi.fn(({ rules }: { rules: RuleSet }) => ({ value: rules, revision: "r3" }));
  mockBackend({
    load_preset: load,
    check_rules: checkRules,
    save_preset: () => {
      throw commandError("conflict", "presets/x.json was changed by another window or app");
    },
    save_preset_overwrite: overwrite,
  });
  render(RuleEditor, { id: PRESET_ID });
  await screen.findByRole("heading", { level: 1, name: "Edit rules" });

  await fireEvent.input(notesBox(), { target: { value: "Mine." } });
  await waitFor(() => expect(saveButton().disabled).toBe(false));
  await fireEvent.click(saveButton());
  expect(await screen.findByText("Changed somewhere else")).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Reload theirs" }));
  await waitFor(() => expect(notesBox().value).toBe(NOTES));
  expect(load).toHaveBeenCalledTimes(2);
  expect(screen.queryByText("Changed somewhere else")).toBeNull();
  expect(toasts.list.map((t) => t.message)).toEqual(["Reloaded the saved version."]);

  await fireEvent.input(notesBox(), { target: { value: "Mine again." } });
  await waitFor(() => expect(saveButton().disabled).toBe(false));
  await fireEvent.click(saveButton());
  expect(await screen.findByText("Changed somewhere else")).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Overwrite with mine" }));
  await waitFor(() => expect(location.hash).toBe("#/rules"));
  expect(overwrite).toHaveBeenCalledTimes(1);
  expect(overwrite).toHaveBeenCalledWith({ rules: { ...saved(), notes: "Mine again." } });
});

test("removing a book type takes its rank and requirement with it", async () => {
  const check = vi.fn(checkRules);
  mockBackend({ load_preset: loadPreset, check_rules: check });
  render(RuleEditor, { id: PRESET_ID });
  await screen.findByRole("heading", { level: 1, name: "Edit rules" });
  expect(screen.getAllByRole("combobox", { name: "Rank" })).toHaveLength(2);
  expect(screen.getAllByRole("combobox", { name: "Required book type" })).toHaveLength(5);
  await fireEvent.click(screen.getByRole("button", { name: "Remove 5s" }));
  const ranks = screen.getAllByRole("combobox", { name: "Rank" }) as HTMLSelectElement[];
  expect(ranks).toHaveLength(1);
  expect(ranks[0].selectedOptions[0]?.textContent).toBe("7s");
  expect(screen.getAllByRole("combobox", { name: "Required book type" })).toHaveLength(4);
  await waitFor(() => {
    const last = check.mock.lastCall?.[0].rules;
    expect(last?.book_types).toHaveLength(4);
    expect(JSON.stringify(last)).not.toContain("fives");
  });
});

test("cancel asks before discarding changes", async () => {
  mockBackend({ load_preset: loadPreset, check_rules: checkRules });
  render(RuleEditor, { id: PRESET_ID });
  await screen.findByRole("heading", { level: 1, name: "Edit rules" });
  const link = screen.getByRole("link", { name: "Cancel" });
  expect(link.classList.contains("button")).toBe(true);
  expect(link.classList.contains("ghost")).toBe(true);
  expect(link.getAttribute("href")).toBe("#/rules");

  await fireEvent.input(notesBox(), { target: { value: "Changed." } });
  const cancel = screen.getByRole("button", { name: "Cancel" });
  expect(cancel.classList.contains("ghost")).toBe(true);
  expect(screen.queryByRole("link", { name: "Cancel" })).toBeNull();
  await fireEvent.click(cancel);
  expect(screen.getByText("Discard your changes?")).toBeTruthy();
  const discard = screen.getByRole("link", { name: "Discard" });
  expect(discard.classList.contains("button")).toBe(true);
  expect(discard.classList.contains("danger")).toBe(true);
  expect(discard.getAttribute("href")).toBe("#/rules");
  await fireEvent.click(screen.getByRole("button", { name: "Keep editing" }));
  expect(screen.queryByText("Discard your changes?")).toBeNull();
  expect(screen.getByRole("button", { name: "Cancel" })).toBeTruthy();
});
