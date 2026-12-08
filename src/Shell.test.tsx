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
}));
vi.mock("./api", async (orig) => ({ ...(await orig<object>()), ...api }));
vi.mock("./tabs/AccountsTab", () => ({ default: () => <div>accounts-tab-body</div> }));

import Shell from "./Shell";

const cfg = { theme: "dark", lang: "vi", afterLogin: "none", applySettings: false };

beforeEach(() => {
  vi.clearAllMocks();
  api.getConfig.mockResolvedValue({ ...cfg });
  api.setConfig.mockResolvedValue(undefined);
  api.getStatus.mockResolvedValue(null);
  api.onStatus.mockResolvedValue(() => {});
  document.documentElement.removeAttribute("data-theme");
});

describe("Shell", () => {
  it("defaults_to_dark_vi_accounts_tab", async () => {
    render(<Shell />);
    expect(await screen.findByText("accounts-tab-body")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Tài khoản" })).toHaveAttribute("aria-selected", "true");
    expect(document.documentElement.dataset.theme).toBe("dark");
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

  it("every_vi_key_exists_in_en", () => {
    expect(Object.keys(en_).sort()).toEqual(Object.keys(vi_).sort());
  });
});
