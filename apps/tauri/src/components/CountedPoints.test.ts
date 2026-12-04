import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { CardCounts } from "../lib/bindings/CardCounts";
import type { CardValues } from "../lib/bindings/CardValues";
import { HF, mockBackend } from "../test/fixtures";
import CountedPoints from "./CountedPoints.svelte";

afterEach(() => clearMocks());

function sum(values: CardValues, piles: CardCounts[]): number {
  return piles.reduce(
    (total, c) =>
      total +
      c.jokers * values.joker +
      c.twos * values.two +
      c.aces * values.ace +
      c.eight_to_king * values.eight_to_king +
      c.four_to_seven * values.four_to_seven +
      c.black_threes * values.black_three,
    0,
  );
}

test("counts cards without touching the field until Use", async () => {
  mockBackend({ count_points: ({ values, piles }) => sum(values, piles) });
  const onChange = vi.fn();
  const { container } = render(CountedPoints, {
    props: { label: "Cards left in hand", value: 0, values: HF.card_values, piles: ["Hand", "Knee", "Foot"], onChange },
  });
  const count = screen.getByRole("button", { name: "Count" });
  expect(count.getAttribute("aria-expanded")).toBe("false");
  await fireEvent.click(count);
  expect(count.getAttribute("aria-expanded")).toBe("true");
  expect(count.classList.contains("selected")).toBe(true);

  await fireEvent.click(screen.getByRole("button", { name: "More A in Hand" }));
  await fireEvent.click(screen.getByRole("button", { name: "More A in Hand" }));
  await fireEvent.click(screen.getByRole("button", { name: "More Joker in Hand" }));

  const counted = () => container.querySelector(".counter-panel .stepper-row span.muted")?.textContent;
  await waitFor(() => expect(counted()).toBe("Counted 90"));
  expect((screen.getByRole("spinbutton", { name: "Cards left in hand" }) as HTMLInputElement).value).toBe("0");
  expect(onChange).not.toHaveBeenCalled();

  await fireEvent.click(screen.getByRole("button", { name: "Use 90" }));
  expect(onChange).toHaveBeenCalledWith(90);
  expect(container.querySelector(".counter-panel")).toBeNull();
});
