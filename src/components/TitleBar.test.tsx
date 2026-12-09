import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../i18n";

const win = vi.hoisted(() => ({ minimize: vi.fn(), hide: vi.fn() }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => win }));

import TitleBar from "./TitleBar";

describe("TitleBar", () => {
  it("is_a_drag_region_with_window_buttons", async () => {
    render(
      <I18nProvider lang="vi">
        <TitleBar />
      </I18nProvider>,
    );
    expect(screen.getByTestId("titlebar")).toHaveAttribute("data-tauri-drag-region");
    await userEvent.click(screen.getByRole("button", { name: "Thu nhỏ" }));
    expect(win.minimize).toHaveBeenCalledOnce();
    await userEvent.click(screen.getByRole("button", { name: "Ẩn xuống khay" }));
    expect(win.hide).toHaveBeenCalledOnce();
  });
});
