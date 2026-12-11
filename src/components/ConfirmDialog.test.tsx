import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import ConfirmDialog from "./ConfirmDialog";

function setup() {
  const onCancel = vi.fn();
  const onConfirm = vi.fn();
  render(<ConfirmDialog message="Xoá acc?" confirm="Xoá" cancel="Huỷ" onConfirm={onConfirm} onCancel={onCancel} danger />);
  return { onCancel, onConfirm };
}

describe("ConfirmDialog", () => {
  it("escape_cancels", async () => {
    const { onCancel, onConfirm } = setup();
    await userEvent.keyboard("{Escape}");
    expect(onCancel).toHaveBeenCalledOnce();
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("escape_works_after_clicking_backdrop", async () => {
    const { onCancel } = setup();
    await userEvent.click(document.querySelector(".overlay")!);
    await userEvent.keyboard("{Escape}");
    expect(onCancel).toHaveBeenCalledOnce();
  });

  it("focus_returns_to_opener", () => {
    const opener = document.createElement("button");
    document.body.appendChild(opener);
    opener.focus();
    const { unmount } = render(<ConfirmDialog message="?" confirm="Có" cancel="Không" onConfirm={() => {}} onCancel={() => {}} />);
    expect(opener).not.toHaveFocus();
    unmount();
    expect(opener).toHaveFocus();
    opener.remove();
  });

  it("tab_stays_inside_dialog", async () => {
    setup();
    expect(screen.getByRole("button", { name: "Xoá" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Huỷ" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Xoá" })).toHaveFocus();
  });
});
