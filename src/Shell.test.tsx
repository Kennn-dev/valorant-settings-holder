import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import vi_ from "./i18n/vi.json";
import en_ from "./i18n/en.json";

const api = vi.hoisted(() => ({
  getConfig: vi.fn(),
  setConfig: vi.fn(),
  getStatus: vi.fn(),
  onStatus: vi.fn(),
  saveMine: vi.fn(),
  applySettings: vi.fn(),
  restoreSettings: vi.fn(),
  checkUpdate: vi.fn(),
  installUpdate: vi.fn(),
  onApplyResult: vi.fn(),
}));
vi.mock("./api", async (orig) => ({ ...(await orig<object>()), ...api }));
vi.mock("./tabs/AccountsTab", () => ({ default: ({ autoAdd }: { autoAdd?: boolean }) => <div>accounts-tab-body{autoAdd ? "-add" : ""}</div> }));
vi.mock("./tabs/ShopTab", () => ({
  default: ({ onGoAccounts }: { onGoAccounts: (add: boolean) => void }) => (
    <button type="button" onClick={() => onGoAccounts(true)}>
      shop-tab-body
    </button>
  ),
}));

import Shell from "./Shell";

const cfg = { theme: "dark", lang: "vi", afterLogin: "none", applySettings: false };

beforeEach(() => {
  vi.clearAllMocks();
  api.getConfig.mockResolvedValue({ ...cfg });
  api.setConfig.mockResolvedValue(undefined);
  api.getStatus.mockResolvedValue(null);
  api.onStatus.mockResolvedValue(() => {});
  api.checkUpdate.mockResolvedValue(null);
  api.onApplyResult.mockResolvedValue(() => {});
  document.documentElement.removeAttribute("data-theme");
});

describe("Shell", () => {
  it("defaults_to_dark_vi_shop_tab", async () => {
    render(<Shell />);
    expect(await screen.findByText("shop-tab-body")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Shop" })).toHaveAttribute("aria-selected", "true");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("opens_last_tab", async () => {
    api.getConfig.mockResolvedValue({ ...cfg, lastTab: "accounts" });
    render(<Shell />);
    expect(await screen.findByText("accounts-tab-body")).toBeInTheDocument();
  });

  it("tab_change_is_saved", async () => {
    render(<Shell />);
    await userEvent.click(await screen.findByRole("tab", { name: "Tài khoản" }));
    expect(api.setConfig).toHaveBeenCalledWith({ ...cfg, lastTab: "accounts" });
  });

  it("shop_add_opens_accounts_add_form", async () => {
    render(<Shell />);
    await userEvent.click(await screen.findByText("shop-tab-body"));
    expect(await screen.findByText("accounts-tab-body-add")).toBeInTheDocument();
  });

  it("theme_toggle_sets_data_theme_and_saves_config", async () => {
    render(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Đổi sáng / tối" }));
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("light"));
    expect(api.setConfig).toHaveBeenCalledWith({ ...cfg, theme: "light" });
  });

  it("language_toggle_switches_copy", async () => {
    render(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "EN" }));
    expect(await screen.findByRole("tab", { name: "Accounts" })).toBeInTheDocument();
    expect(api.setConfig).toHaveBeenCalledWith({ ...cfg, lang: "en" });
  });

  it("settings_tab_opens", async () => {
    render(<Shell />);
    await userEvent.click(await screen.findByRole("tab", { name: "Settings Valorant" }));
    expect(await screen.findByText("Settings của tôi")).toBeInTheDocument();
  });

  it("update_banner_only_when_available", async () => {
    render(<Shell />);
    await screen.findByText("shop-tab-body");
    expect(screen.queryByText(/Có bản mới/)).toBeNull();
  });

  it("update_banner_installs_on_click", async () => {
    api.checkUpdate.mockResolvedValue({ version: "0.2.1" });
    api.installUpdate.mockResolvedValue(undefined);
    render(<Shell />);
    expect(await screen.findByText("Có bản mới 0.2.1")).toBeInTheDocument();
    expect(api.installUpdate).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Cập nhật" }));
    expect(api.installUpdate).toHaveBeenCalledOnce();
  });

  it("update_rechecked_when_window_refocused_later", async () => {
    let now = 1_000_000;
    const clock = vi.spyOn(Date, "now").mockImplementation(() => now);
    render(<Shell />);
    await screen.findByText("shop-tab-body");
    expect(api.checkUpdate).toHaveBeenCalledTimes(1);
    // Focus right away: throttled, no new request.
    window.dispatchEvent(new Event("focus"));
    expect(api.checkUpdate).toHaveBeenCalledTimes(1);
    // A release appears while the app sits in the tray.
    api.checkUpdate.mockResolvedValue({ version: "0.2.1" });
    now += 31 * 60 * 1000;
    window.dispatchEvent(new Event("focus"));
    expect(await screen.findByText("Có bản mới 0.2.1")).toBeInTheDocument();
    expect(api.checkUpdate).toHaveBeenCalledTimes(2);
    clock.mockRestore();
  });

  it("update_install_failure_is_shown", async () => {
    api.checkUpdate.mockResolvedValue({ version: "0.2.1" });
    api.installUpdate.mockRejectedValue({ kind: "other", message: "chữ ký không hợp lệ", details: "d" });
    render(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Cập nhật" }));
    expect(await screen.findByText("chữ ký không hợp lệ")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cập nhật" })).toBeEnabled();
  });

  it("apply_result_shown_on_any_tab", async () => {
    let push: (r: { ok: boolean; name?: string | null }) => void = () => {};
    api.onApplyResult.mockImplementation((cb: typeof push) => {
      push = cb;
      return Promise.resolve(() => {});
    });
    render(<Shell />);
    await screen.findByText("shop-tab-body");
    await waitFor(() => expect(api.onApplyResult).toHaveBeenCalled());
    push({ ok: true, name: "Bạn A" });
    expect(await screen.findByText(/Đã áp settings của bạn cho Bạn A/)).toBeInTheDocument();
  });

  it("every_vi_key_exists_in_en", () => {
    expect(Object.keys(en_).sort()).toEqual(Object.keys(vi_).sort());
  });
});
