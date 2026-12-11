import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n";

vi.mock("../api", () => ({ revealPassword: vi.fn().mockResolvedValue("") }));
import HoldToReveal from "./HoldToReveal";

describe("HoldToReveal", () => {
  it("empty_password_label_follows_language", async () => {
    render(
      <I18nProvider lang="en">
        <HoldToReveal id="a" />
      </I18nProvider>,
    );
    fireEvent.pointerDown(screen.getByRole("button"));
    expect(await screen.findByText("(empty)")).toBeInTheDocument();
  });
});
