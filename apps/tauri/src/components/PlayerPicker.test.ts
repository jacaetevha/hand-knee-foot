import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { app, setRoster } from "../lib/app.svelte";
import { toasts } from "../lib/toasts.svelte";
import { makeRoster, mockBackend } from "../test/fixtures";
import PlayerPicker from "./PlayerPicker.svelte";

const roster = makeRoster(["Ann", "Bo"]);
const [ann] = roster.players;

beforeEach(() => setRoster(roster));
afterEach(() => {
  clearMocks();
  toasts.list = [];
});

function picker() {
  const onSelect = vi.fn();
  render(PlayerPicker, { props: { label: "Team 1 player 1", selected: null, taken: [], onSelect } });
  return { onSelect, input: screen.getByRole("textbox", { name: "Team 1 player 1" }) as HTMLInputElement };
}

test("Enter seats the first match instead of adding", async () => {
  const findOrAdd = vi.fn();
  mockBackend({ find_or_add_player: findOrAdd });
  const { onSelect, input } = picker();
  expect(input.placeholder).toBe("Team 1 player 1: type a name");
  await fireEvent.input(input, { target: { value: "an" } });
  expect(screen.getByRole("button", { name: "Ann" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Bo" })).toBeNull();
  expect(screen.getByRole("button", { name: "＋ Add “an”" })).toBeTruthy();
  await fireEvent.keyDown(input, { key: "Enter" });
  expect(onSelect).toHaveBeenCalledWith(ann.id);
  expect(findOrAdd).not.toHaveBeenCalled();
});

test("Enter adds a new player when nothing matches", async () => {
  const jo = { id: "00000000-0000-4000-8000-000000000009", name: "Jo", archived: false, created_at: ann.created_at };
  const added = { id: jo.id, roster: { players: [...roster.players, jo] } };
  const findOrAdd = vi.fn(() => added);
  mockBackend({ find_or_add_player: findOrAdd });
  const { onSelect, input } = picker();
  await fireEvent.input(input, { target: { value: "Jo" } });
  await fireEvent.keyDown(input, { key: "Enter" });
  await waitFor(() => expect(onSelect).toHaveBeenCalledWith(jo.id));
  expect(findOrAdd).toHaveBeenCalledWith({ name: "Jo" });
  expect(app.roster).toEqual(added.roster);
});
