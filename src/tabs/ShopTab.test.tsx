import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ShopView } from "../api";
import { I18nProvider } from "../i18n";
import { formatCountdown } from "../components/Countdown";

const api = vi.hoisted(() => ({
  shopList: vi.fn(),
  shopRefresh: vi.fn(),
  onAccountsChanged: vi.fn(),
  onStatus: vi.fn(),
}));
vi.mock("../api", async (orig) => ({ ...(await orig<object>()), ...api }));

import ShopTab from "./ShopTab";

const premium = { name: "Premium", color: "#d1548d", icon: "p.png" };
const offers = [
  { name: "Prime Vandal", icon: "a.png", costVp: 1775, tier: premium },
  { name: "Reaver Knife", icon: null, costVp: 3550, tier: null },
  { name: "Ion Phantom", icon: "c.png", costVp: 1775, tier: premium },
  { name: "Glitchpop Odin", icon: "d.png", costVp: 2175, tier: null },
];
function view(over: Partial<ShopView>): ShopView {
  return { accountId: "a", label: "Nhat", state: "ok", readAt: "2026-12-10T01:00:00Z", offers, ...over };
}
const nextReset = new Date(Date.now() + 3_600_000).toISOString();

function renderTab(onGoAccounts = vi.fn()) {
  render(
    <I18nProvider lang="vi">
      <ShopTab onGoAccounts={onGoAccounts} />
    </I18nProvider>,
  );
  return onGoAccounts;
}

beforeEach(() => {
  vi.clearAllMocks();
  api.onAccountsChanged.mockResolvedValue(() => {});
  api.onStatus.mockResolvedValue(() => {});
});

describe("ShopTab", () => {
  it("refreshes_only_stale_accounts", async () => {
    api.shopList.mockResolvedValue({
      nextReset,
      accounts: [view({ accountId: "a" }), view({ accountId: "b", label: "Bạn A", state: "stale" }), view({ accountId: "c", label: "Bạn B", state: "never", offers: [], readAt: null })],
    });
    api.shopRefresh.mockResolvedValue(view({ accountId: "b", label: "Bạn A" }));
    renderTab();
    await waitFor(() => expect(api.shopRefresh).toHaveBeenCalledTimes(1));
    expect(api.shopRefresh).toHaveBeenCalledWith("b", false);
    expect(await screen.findAllByText("Prime Vandal")).toHaveLength(2);
  });

  it("one_failing_account_does_not_block_others", async () => {
    api.shopList.mockResolvedValue({
      nextReset,
      accounts: [view({ accountId: "a", state: "stale", offers: [] }), view({ accountId: "b", label: "Bạn A", state: "stale", offers: [] })],
    });
    api.shopRefresh.mockImplementation((id: string) =>
      id === "a" ? Promise.reject({ kind: "other", message: "mạng lỗi", details: "d" }) : Promise.resolve(view({ accountId: "b", label: "Bạn A" })),
    );
    renderTab();
    expect(await screen.findByText("mạng lỗi")).toBeInTheDocument();
    expect(await screen.findByText("Prime Vandal")).toBeInTheDocument();
    expect(api.shopRefresh).toHaveBeenCalledTimes(2);
  });

  it("empty_state_shows_add_button", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [] });
    const go = renderTab();
    await userEvent.click(await screen.findByRole("button", { name: "+ Thêm acc" }));
    expect(go).toHaveBeenCalledWith(true);
  });

  it("relogin_card_links_to_accounts", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({ state: "needsRelogin", offers: [], readAt: null })] });
    const go = renderTab();
    const card = (await screen.findByText("Nhat")).closest("article")!;
    await userEvent.click(within(card).getByRole("button", { name: "Đăng nhập lại" }));
    expect(go).toHaveBeenCalledWith(false);
    expect(api.shopRefresh).not.toHaveBeenCalled();
  });

  it("refresh_all_reads_every_readable_account", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({ accountId: "a" }), view({ accountId: "c", state: "never", offers: [], readAt: null })] });
    api.shopRefresh.mockResolvedValue(view({ accountId: "a" }));
    renderTab();
    await userEvent.click(await screen.findByRole("button", { name: "Làm mới tất cả" }));
    await waitFor(() => expect(api.shopRefresh).toHaveBeenCalledWith("a", false));
    expect(api.shopRefresh).toHaveBeenCalledTimes(1);
  });

  it("list_failure_shows_error_not_endless_loading", async () => {
    api.shopList.mockRejectedValue({ kind: "unreadableAccounts", message: "không mở được", details: "" });
    renderTab();
    expect(await screen.findByText("không mở được")).toBeInTheDocument();
    expect(screen.queryByText("Đang đọc shop…")).toBeNull();
  });

  it("client_running_offers_close_and_read", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({ state: "stale", offers: [] })] });
    api.shopRefresh.mockImplementation((_id: string, stop?: boolean) =>
      stop ? Promise.resolve(view({})) : Promise.reject({ kind: "clientRunning", message: "", details: "" }),
    );
    renderTab();
    const btn = await screen.findByRole("button", { name: "Tắt Riot Client và đọc shop" });
    expect(screen.queryByRole("alert")).toBeNull();
    await userEvent.click(btn);
    expect(api.shopRefresh).toHaveBeenLastCalledWith("a", true);
    expect(await screen.findByText("Prime Vandal")).toBeInTheDocument();
  });

  it("game_running_shows_play_message", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({ state: "stale", offers: [] })] });
    api.shopRefresh.mockRejectedValue({ kind: "gameRunningShop", message: "", details: "" });
    renderTab();
    expect(await screen.findByText("Đang chơi game — shop của acc này sẽ đọc sau khi tắt game.")).toBeInTheDocument();
  });

  it("cards_scroll_under_fixed_header", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({})] });
    renderTab();
    const card = (await screen.findByText("Nhat")).closest("article")!;
    const scroller = card.closest(".tab-body")!;
    expect(scroller).not.toBeNull();
    expect(scroller.contains(screen.getByRole("button", { name: "Làm mới tất cả" }))).toBe(false);
  });

  it("skin_tile_uses_tier_color_and_icon", async () => {
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({})] });
    renderTab();
    const tile = (await screen.findByText("Prime Vandal")).closest("li")!;
    expect(tile.style.getPropertyValue("--tier")).toBe("#d1548d");
    expect(within(tile).getByRole("img", { name: "Premium" })).toHaveAttribute("src", "p.png");
    expect(within(tile).getByRole("img", { name: "VP" })).toBeInTheDocument();
    expect(tile.querySelector(".skin-watermark")).toHaveAttribute("src", "p.png");
    const plain = screen.getByText("Reaver Knife").closest("li")!;
    expect(plain.style.getPropertyValue("--tier")).toBe("");
  });

  it("reset_reload_retries_after_failure", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const soon = new Date(Date.now() + 1500).toISOString();
      api.shopList
        .mockResolvedValueOnce({ nextReset: soon, accounts: [view({})] })
        .mockRejectedValueOnce({ kind: "other", message: "mạng lỗi", details: "" })
        .mockResolvedValue({ nextReset, accounts: [view({})] });
      renderTab();
      await screen.findByText("Nhat");
      await vi.advanceTimersByTimeAsync(3000);
      expect(api.shopList).toHaveBeenCalledTimes(2);
      await vi.advanceTimersByTimeAsync(61_000);
      expect(api.shopList).toHaveBeenCalledTimes(3);
    } finally {
      vi.useRealTimers();
    }
  });

  it("read_in_flight_survives_tab_switch", async () => {
    let finish: (v: ShopView) => void = () => {};
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({ state: "stale", offers: [] })] });
    api.shopRefresh.mockReturnValue(new Promise<ShopView>((r) => (finish = r)));
    const first = render(
      <I18nProvider lang="vi">
        <ShopTab onGoAccounts={vi.fn()} />
      </I18nProvider>,
    );
    await waitFor(() => expect(api.shopRefresh).toHaveBeenCalledTimes(1));
    first.unmount();
    renderTab();
    const card = (await screen.findByText("Nhat")).closest("article")!;
    await waitFor(() => expect(card).toHaveAttribute("aria-busy", "true"));
    finish(view({}));
    expect(await screen.findByText("Prime Vandal")).toBeInTheDocument();
    expect(api.shopRefresh).toHaveBeenCalledTimes(1);
  });

  it("reads_again_when_the_game_closes", async () => {
    let push: (s: { gameRunning: boolean }) => void = () => {};
    api.onStatus.mockImplementation((cb: typeof push) => {
      push = cb;
      return Promise.resolve(() => {});
    });
    api.shopList.mockResolvedValue({ nextReset, accounts: [view({ state: "stale", offers: [] })] });
    api.shopRefresh
      .mockRejectedValueOnce({ kind: "gameRunningShop", message: "", details: "" })
      .mockResolvedValue(view({}));
    renderTab();
    await screen.findByText("Đang chơi game — shop của acc này sẽ đọc sau khi tắt game.");
    push({ gameRunning: true });
    push({ gameRunning: false });
    expect(await screen.findByText("Prime Vandal")).toBeInTheDocument();
  });

  it("countdown_formats_hh_mm_ss", () => {
    expect(formatCountdown(3_723_000)).toBe("01:02:03");
    expect(formatCountdown(-5)).toBe("00:00:00");
  });
});
