import { fireEvent, render, screen } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import Stepper from "./Stepper.svelte";

test("disables at its bounds and steps within them", async () => {
  const onChange = vi.fn();
  render(Stepper, { props: { value: 0, max: 1, label: "jokers", onChange } });
  const fewer = screen.getByRole("button", { name: "Fewer jokers" }) as HTMLButtonElement;
  const more = screen.getByRole("button", { name: "More jokers" }) as HTMLButtonElement;
  expect(fewer.disabled).toBe(true);
  expect(more.disabled).toBe(false);
  expect(screen.getByRole("group", { name: "jokers" }).querySelector(".value")?.textContent).toBe("0");
  await fireEvent.click(more);
  expect(onChange).toHaveBeenCalledWith(1);
});
