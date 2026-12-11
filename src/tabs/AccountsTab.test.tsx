import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountView, AppConfig } from "../api";
import { I18nProvider } from "../i18n";

const api = vi.hoisted(() => ({
  listAccounts: vi.fn(),
  startupInfo: vi.fn(),
  getStatus: vi.fn(),
  onAccountsChanged: vi.fn(),
  onApplyResult: vi.fn(),
  switchAccount: vi.fn(),
  addAccount: vi.fn(),
  updateAccount: vi.fn(),
  removeAccount: vi.fn(),
  setMain: vi.fn(),
  revealPassword: vi.fn(),
  copySecret: vi.fn(),
  importCurrent: vi.fn(),
  markNeedsRelogin: vi.fn(),
  logoutRiot: vi.fn(),
}));
vi.mock("../api", async (orig) => ({ ...(await orig<object>()), ...api }));

import AccountsTab from "./AccountsTab";

const cfg: AppConfig = { theme: "dark", lang: "vi", afterLogin: "none", applySettings: false };

function acc(over: Partial<AccountView>): AccountView {
  return { id: "a", label: "Nhat", username: "nhat_main", hasPassword: true, isMain: false, isActive: false, session: "ready", ...over };
}

const three = [
  acc({ id: "a", label: "Nhat", isMain: true, isActive: true }),
  acc({ id: "b", label: "Bạn A", username: "bana_vn", session: "never" }),
  acc({ id: "c", label: "Bạn B", username: null, hasPassword: false, session: "needsRelogin" }),
];

function renderTab(config: AppConfig = cfg, onConfig = vi.fn()) {
  render(
    <I18nProvider lang="vi">
      <AccountsTab config={config} onConfig={onConfig} />
    </I18nProvider>,
  );
  return onConfig;
}

beforeEach(() => {
  vi.clearAllMocks();
  api.listAccounts.mockResolvedValue(three);
  api.startupInfo.mockResolvedValue({ hasLiveSession: true, accountsEmpty: false, unreadable: false });
  api.getStatus.mockResolvedValue({ mySavedAt: null });
  api.onAccountsChanged.mockResolvedValue(() => {});
  api.onApplyResult.mockResolvedValue(() => {});
  api.switchAccount.mockResolvedValue(undefined);
});

const row = (label: string) => screen.getByText(label).closest("li") as HTMLElement;

describe("AccountsTab", () => {
  it("lists_accounts_with_state_labels", async () => {
    renderTab();
    await screen.findByText("Bạn A");
    expect(within(row("Nhat")).getByText("sẵn sàng")).toBeInTheDocument();
    expect(within(row("Bạn A")).getByText("chưa đăng nhập lần nào")).toBeInTheDocument();
    expect(within(row("Bạn B")).getByText("cần đăng nhập lại")).toBeInTheDocument();
    expect(screen.getByText("Đừng bấm Sign out trong Riot Client — phiên đã lưu sẽ mất. Dùng nút Đăng xuất của app.")).toBeInTheDocument();
  });

  it("login_options_and_logout_sit_in_side_column", async () => {
    renderTab();
    await screen.findByText("Bạn A");
    const side = screen.getByRole("complementary");
    expect(within(side).getByText("Sau khi đăng nhập")).toBeInTheDocument();
    expect(within(side).getByRole("button", { name: "Đăng xuất" })).toBeInTheDocument();
    expect(within(side).getByRole("button", { name: "+ Thêm acc" })).toBeInTheDocument();
    expect(within(side).getByLabelText("Mở Valorant")).toBeInTheDocument();
    expect(within(side).queryByText("Nhat")).toBeNull();
  });

  it("active_row_marked", async () => {
    renderTab();
    await screen.findByText("Bạn A");
    expect(within(row("Nhat")).getByText("đang mở")).toBeInTheDocument();
    expect(within(row("Bạn A")).queryByText("đang mở")).toBeNull();
  });

  it("hold_to_reveal_shows_only_while_pressed", async () => {
    api.revealPassword.mockResolvedValue("pw-123");
    renderTab();
    await screen.findByText("Bạn A");
    const eye = within(row("Bạn A")).getByRole("button", { name: "Nhấn giữ để xem mật khẩu" });
    await act(async () => {
      fireEvent.pointerDown(eye);
    });
    expect(await within(row("Bạn A")).findByText("pw-123")).toBeInTheDocument();
    expect(api.revealPassword).toHaveBeenCalledWith("b");
    fireEvent.pointerUp(eye);
    expect(within(row("Bạn A")).queryByText("pw-123")).toBeNull();
    await act(async () => {
      fireEvent.pointerDown(eye);
    });
    await within(row("Bạn A")).findByText("pw-123");
    fireEvent.pointerLeave(eye);
    expect(within(row("Bạn A")).queryByText("pw-123")).toBeNull();
  });

  it("game_running_shows_block_dialog_and_retries", async () => {
    api.switchAccount.mockRejectedValueOnce({ kind: "gameRunning", message: "Valorant", details: "" });
    renderTab();
    await screen.findByText("Bạn A");
    await userEvent.click(within(row("Bạn A")).getByRole("button", { name: "Đăng nhập" }));
    expect(await screen.findByText("Tắt Valorant trước rồi bấm Tiếp tục")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Tiếp tục" }));
    await waitFor(() => expect(api.switchAccount).toHaveBeenCalledTimes(2));
    expect(api.switchAccount).toHaveBeenLastCalledWith("b", false);
  });

  it("restore_failed_asks_then_forces", async () => {
    api.switchAccount.mockRejectedValueOnce({ kind: "restoreFailed", message: "Nhat#VN1", details: "x" });
    renderTab();
    await screen.findByText("Bạn A");
    await userEvent.click(within(row("Bạn A")).getByRole("button", { name: "Đăng nhập" }));
    expect(await screen.findByText("Chưa trả được settings cho Nhat#VN1. Vẫn đổi acc?")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Vẫn đổi acc" }));
    await waitFor(() => expect(api.switchAccount).toHaveBeenLastCalledWith("b", true));
  });

  it("add_account_requires_label", async () => {
    api.addAccount.mockResolvedValue("new");
    renderTab();
    await screen.findByText("Bạn A");
    await userEvent.click(screen.getByRole("button", { name: "+ Thêm acc" }));
    await userEvent.click(screen.getByRole("button", { name: "Lưu" }));
    expect(screen.getByText("Nhập tên gợi nhớ")).toBeInTheDocument();
    expect(api.addAccount).not.toHaveBeenCalled();
    await userEvent.type(screen.getByLabelText("Tên gợi nhớ"), "Smurf");
    await userEvent.click(screen.getByRole("button", { name: "Lưu" }));
    await waitFor(() => expect(api.addAccount).toHaveBeenCalledWith("Smurf", null, null));
  });

  it("delete_needs_confirmation", async () => {
    api.removeAccount.mockResolvedValue(undefined);
    renderTab();
    await screen.findByText("Bạn A");
    await userEvent.click(within(row("Bạn A")).getByRole("button", { name: "Xóa" }));
    expect(api.removeAccount).not.toHaveBeenCalled();
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText('Xóa acc "Bạn A"? Phiên đã lưu của acc này cũng bị xóa.')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Xóa" }));
    await waitFor(() => expect(api.removeAccount).toHaveBeenCalledWith("b"));
  });

  it("first_run_offers_import", async () => {
    api.listAccounts.mockResolvedValue([]);
    api.startupInfo.mockResolvedValue({ hasLiveSession: true, accountsEmpty: true, unreadable: false });
    api.importCurrent.mockResolvedValue("x");
    renderTab();
    expect(await screen.findByText("Riot Client đang đăng nhập một acc. Lưu acc này vào app?")).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Tên gợi nhớ"), "Nhat");
    await userEvent.click(screen.getByRole("button", { name: "Lưu" }));
    await waitFor(() => expect(api.importCurrent).toHaveBeenCalledWith("Nhat"));
  });

  it("import_with_no_signed_in_account_says_so", async () => {
    api.listAccounts.mockResolvedValue([]);
    api.startupInfo.mockResolvedValue({ hasLiveSession: true, accountsEmpty: true, unreadable: false });
    api.importCurrent.mockResolvedValue(null);
    renderTab();
    await userEvent.type(await screen.findByLabelText("Tên gợi nhớ"), "Nhat");
    await userEvent.click(screen.getByRole("button", { name: "Lưu" }));
    expect(await screen.findByText("Riot Client chưa đăng nhập acc nào (hoặc chưa tick Stay signed in). Dùng + Thêm acc.")).toBeInTheDocument();
  });

  it("import_save_disabled_while_running", async () => {
    api.listAccounts.mockResolvedValue([]);
    api.startupInfo.mockResolvedValue({ hasLiveSession: true, accountsEmpty: true, unreadable: false });
    let finish: (v: string) => void = () => {};
    api.importCurrent.mockReturnValue(new Promise<string>((r) => (finish = r)));
    renderTab();
    await userEvent.type(await screen.findByLabelText("Tên gợi nhớ"), "Nhat");
    const save = screen.getByRole("button", { name: "Lưu" });
    await userEvent.click(save);
    expect(save).toBeDisabled();
    await userEvent.click(save);
    expect(api.importCurrent).toHaveBeenCalledTimes(1);
    await act(async () => finish("x"));
  });

  it("apply_checkbox_only_for_valorant_with_saved_settings", async () => {
    api.getStatus.mockResolvedValue({ mySavedAt: "2026-11-25T21:40:00+07:00" });
    const onConfig = renderTab();
    await screen.findByText("Bạn A");
    expect(screen.queryByLabelText("Áp settings Valorant của tôi")).toBeNull();
    await userEvent.click(screen.getByLabelText("Mở Valorant"));
    expect(onConfig).toHaveBeenCalledWith({ ...cfg, afterLogin: "valorant" });
  });

  it("apply_checkbox_visible_when_valorant_chosen", async () => {
    api.getStatus.mockResolvedValue({ mySavedAt: "2026-11-25T21:40:00+07:00" });
    renderTab({ ...cfg, afterLogin: "valorant" });
    expect(await screen.findByLabelText("Áp settings Valorant của tôi")).toBeInTheDocument();
  });

  it("apply_checkbox_hidden_without_saved_settings", async () => {
    renderTab({ ...cfg, afterLogin: "valorant" });
    await screen.findByText("Bạn A");
    expect(screen.queryByLabelText("Áp settings Valorant của tôi")).toBeNull();
  });

  it("error_copy_button_copies_details", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    api.switchAccount.mockRejectedValueOnce({ kind: "other", message: "Không tắt được Riot Client", details: "DETAILS-TEXT" });
    renderTab();
    await screen.findByText("Bạn A");
    await userEvent.click(within(row("Bạn A")).getByRole("button", { name: "Đăng nhập" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Không tắt được Riot Client");
    await userEvent.click(screen.getByRole("button", { name: "Sao chép chi tiết lỗi" }));
    expect(writeText).toHaveBeenCalledWith("DETAILS-TEXT");
  });

  it("first_login_panel_for_active_account_without_session", async () => {
    api.listAccounts.mockResolvedValue([acc({ id: "b", label: "Bạn A", isActive: true, session: "never" })]);
    renderTab();
    expect(await screen.findByText('Tích "Stay signed in"', { exact: false })).toBeInTheDocument();
  });

  it("relogin_button_marks_active_account", async () => {
    api.markNeedsRelogin.mockResolvedValue(undefined);
    renderTab();
    await screen.findByText("Bạn A");
    await userEvent.click(screen.getByRole("button", { name: "Riot hiện màn hình đăng nhập?" }));
    await waitFor(() => expect(api.markNeedsRelogin).toHaveBeenCalledWith("a"));
  });
});
