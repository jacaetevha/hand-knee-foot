import { fireEvent, render, screen } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import ConflictDialog from "./ConflictDialog.svelte";

test("says what happened and offers both choices", async () => {
  const onTheirs = vi.fn();
  const onMine = vi.fn();
  const { unmount } = render(ConflictDialog, { props: { kind: "changed", onTheirs, onMine } });
  expect(screen.getByRole("alertdialog")).toBeTruthy();
  expect(screen.getByText("Changed somewhere else")).toBeTruthy();
  expect(screen.getByText("This was saved from another window or app since you opened it.")).toBeTruthy();
  const reload = screen.getByRole("button", { name: "Reload theirs" });
  const overwrite = screen.getByRole("button", { name: "Overwrite with mine" });
  expect(document.activeElement).toBe(overwrite);
  await fireEvent.click(reload);
  expect(onTheirs).toHaveBeenCalledTimes(1);
  await fireEvent.click(overwrite);
  expect(onMine).toHaveBeenCalledTimes(1);
  unmount();

  render(ConflictDialog, { props: { kind: "deleted", onTheirs, onMine } });
  expect(screen.getByText("Deleted somewhere else")).toBeTruthy();
  expect(screen.getByText("This was deleted from another window or app.")).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  expect(onTheirs).toHaveBeenCalledTimes(2);
  const keep = screen.getByRole("button", { name: "Keep it" });
  expect(document.activeElement).toBe(keep);
  await fireEvent.click(keep);
  expect(onMine).toHaveBeenCalledTimes(2);
});
