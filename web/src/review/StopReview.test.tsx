import { api } from "@/api";
import { useStop } from "@/hooks/useStop";
import { fireEvent, render, screen, waitFor } from "@/testing/queries";
import { afterEach, expect, it, vi } from "vitest";
import { StopReview } from "./StopReview";

afterEach(() => vi.restoreAllMocks());

it("ends the review only once the reviewer confirms", async () => {
  const stop = vi.spyOn(api, "closeReview").mockResolvedValue(undefined);

  render(<StopDialog />);

  fireEvent.click(screen.getByRole("button", { name: "End review" }));
  expect(screen.getByText("End this review?")).toBeTruthy();
  expect(stop, "opening the dialog stops nothing").not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "End review" }));
  await waitFor(() => expect(stop).toHaveBeenCalledTimes(1));
});

it("keeps the dialog open with the reason when the server will not stop", async () => {
  vi.spyOn(api, "closeReview").mockRejectedValue(new Error("still writing"));
  render(<StopDialog />);

  fireEvent.click(screen.getByRole("button", { name: "End review" }));
  fireEvent.click(screen.getByRole("button", { name: "End review" }));

  expect(await screen.findByText(/still writing/)).toBeTruthy();
});

function StopDialog() {
  return <StopReview branch="feature/x" stop={useStop()} />;
}
