import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Status } from "../api";
import { I18nProvider } from "../i18n";

const api = vi.hoisted(() => ({
  getStatus: vi.fn(),
  saveMine: vi.fn(),
  applySettings: vi.fn(),
  restoreSettings: vi.fn(),
  reloadMine: vi.fn(),
  onStatus: vi.fn(),
}));
vi.mock("../api", async (orig) => ({ ...(await orig<object>()), ...api }));

import SettingsTab from "./SettingsTab";

const App = () => (
  <I18nProvider lang="vi">
    <SettingsTab />
  </I18nProvider>
);

function status(over: Partial<Status> = {}): Status {
  return {
    apiAvailable: true,
    account: "fr#VN2",
    accountPuuid: "fr",
    isMyAccount: false,
    gameRunning: true,
    mySavedAt: "2026-11-25T21:40:00+07:00",
    pending: [],
    canSave: true,
    canApply: true,
    canRestore: false,
    canReload: false,
    ...over,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  api.onStatus.mockResolvedValue(() => {});
});

describe("App", () => {
  it("shows_saved_time", async () => {
    api.getStatus.mockResolvedValue(status());
    render(<App />);
    expect(await screen.findByText(/đã lưu 25\/11 21:40/)).toBeInTheDocument();
  });

  it("buttons_disabled_when_api_unavailable", async () => {
    api.getStatus.mockResolvedValue(
      status({ apiAvailable: false, account: null, accountPuuid: null, canSave: false, canApply: false }),
    );
    render(<App />);
    expect(await screen.findByText("Mở Valorant để dùng")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Lưu settings từ acc hiện tại" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Áp settings của tôi" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Trả lại" })).toBeDisabled();
  });

  it("apply_click_shows_hint", async () => {
    api.getStatus.mockResolvedValue(status());
    api.applySettings.mockResolvedValue("fr#VN2");
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Áp settings của tôi" }));
    expect(
      await screen.findByText(
        "Đã áp settings của bạn cho fr#VN2. Nếu chưa thấy đổi, đóng rồi mở lại menu Settings trong game.",
      ),
    ).toBeInTheDocument();
    expect(api.applySettings).toHaveBeenCalledOnce();
  });

  it("pending_banner", async () => {
    api.getStatus.mockResolvedValue(
      status({ pending: [{ puuid: "fr", name: "fr#VN2" }], canRestore: true }),
    );
    render(<App />);
    expect(await screen.findByText('⚠ Acc "fr#VN2" chưa được trả settings')).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Trả lại" })).toBeEnabled();
  });

  it("error_message_shown", async () => {
    api.getStatus.mockResolvedValue(status({ pending: [{ puuid: "fr", name: "fr#VN2" }], canRestore: true }));
    api.restoreSettings.mockRejectedValue("không ghi được settings lên server: HTTP 500");
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Trả lại" }));
    await waitFor(() =>
      expect(screen.getByRole("alert")).toHaveTextContent("không ghi được settings lên server: HTTP 500"),
    );
  });

  it("reload_hidden_on_borrowed_account", async () => {
    api.getStatus.mockResolvedValue(status());
    render(<App />);
    await screen.findByText(/đã lưu 25\/11 21:40/);
    expect(screen.queryByRole("button", { name: "Lấy lại settings đã lưu" })).toBeNull();
  });

  it("reload_on_own_account_asks_then_writes", async () => {
    api.getStatus.mockResolvedValue(
      status({ account: "me#VN2", accountPuuid: "me", isMyAccount: true, canApply: false, canReload: true }),
    );
    api.reloadMine.mockResolvedValue("me#VN2");
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Lấy lại settings đã lưu" }));
    expect(api.reloadMine).not.toHaveBeenCalled();
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent("25/11 21:40");
    await userEvent.click(
      within(dialog).getByRole("button", { name: "Lấy lại settings đã lưu" }),
    );
    expect(api.reloadMine).toHaveBeenCalledOnce();
    expect(await screen.findByText(/Đã đưa settings đã lưu trở lại me#VN2/)).toBeInTheDocument();
  });
});
