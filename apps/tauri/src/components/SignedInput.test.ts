import { fireEvent, render, screen } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import SignedInput from "./SignedInput.svelte";

test("keeps what was typed while it means the same number", async () => {
  const onChange = vi.fn();
  const { rerender } = render(SignedInput, { props: { value: 0, label: "Bonus", onChange } });
  const input = screen.getByRole("textbox", { name: "Bonus" }) as HTMLInputElement;
  expect(input.getAttribute("type")).toBe("text");
  expect(input.getAttribute("inputmode")).toBe("numeric");
  expect(input.getAttribute("class")).toBe("number");
  expect(input.getAttribute("aria-label")).toBe("Bonus");

  await fireEvent.input(input, { target: { value: "-" } });
  expect(onChange).toHaveBeenLastCalledWith(0);
  expect(input.value).toBe("-");

  await fireEvent.input(input, { target: { value: "-100" } });
  expect(onChange).toHaveBeenLastCalledWith(-100);

  await rerender({ value: -100 });
  expect(input.value).toBe("-100");
  await rerender({ value: 50 });
  expect(input.value).toBe("50");
});
