# Bình Dân Manager

Ứng dụng desktop (Windows) giúp người chơi Riot:

- **Quản lý & đổi nhiều tài khoản Riot** bằng cách tráo phiên "Stay signed in" — bấm một nút là vào thẳng acc, không phải gõ lại mật khẩu.
- **Xem shop Valorant hằng ngày** (v3) của mọi acc đã lưu — 4 skin, giá VP, đếm ngược tới 07:00 — không cần mở game.
- **Mang settings Valorant** của mình sang acc mượn rồi trả lại nguyên vẹn cho chủ acc (tính năng từ v1).

Giao diện tiếng Việt/English, sáng/tối. Không đụng vào bộ nhớ game (không liên quan Vanguard).

## Kiến trúc

Toàn bộ logic nằm trong crate `core/` (thuần Rust, test được trên mọi hệ), đứng sau các trait để tách khỏi hệ điều hành:

| Thành phần | File | Việc |
|---|---|---|
| `Vault` | `core/src/vault.rs` | Mã hóa bí mật bằng Windows DPAPI (CurrentUser) |
| `AccountStore` | `core/src/accounts.rs` | Danh sách acc mã hóa trong `accounts.dat` |
| `RiotClientControl` | `core/src/riot_client.rs` | Tắt/mở Riot Client, đọc/ghi file phiên |
| `Switcher` | `core/src/switcher.rs` | Đổi acc bằng tráo phiên (save-back → swap) |
| `Carrier` | `core/src/carrier.rs` | Lưu/áp/trả settings Valorant qua API nội bộ |
| `shop::reader` | `core/src/shop/` | Đọc shop bằng phiên đã lưu; phiên bị xoay mỗi lần đọc nên luôn ghi phiên mới lại (`Switcher::rotate_session`) |
| `RotatingLog` | `core/src/applog.rs` | Log xoay vòng; `redact` che bí mật |

`src-tauri/` nối các bản cài đặt thật vào lệnh Tauri và điều phối luồng (trả settings → đổi acc → mở game → áp settings). `src/` là React: `Shell` (header, tab, theme, i18n) + ba tab `ShopTab`, `AccountsTab` và `SettingsTab`.

## Nguyên tắc bảo mật

- `accounts.dat` mã hóa cả file bằng DPAPI; không đọc được thì **không bao giờ ghi đè**.
- Mật khẩu, phiên đăng nhập, token **không bao giờ** lọt vào log, "chi tiết lỗi", event hay dữ liệu gửi cho giao diện (`redact`).
- Shop: mỗi lần đọc, Riot cấp phiên mới và vô hiệu phiên cũ — app ghi phiên mới vào acc ngay trong cùng thao tác (kể cả khi bước đọc shop sau đó lỗi). Shop là API không chính thức, có thể đổi bất cứ lúc nào.
- Không tự gõ/điền mật khẩu vào Riot Client, không tự bấm Sign out của Riot.

## Phát triển

Cần Node 22+ và Rust (stable).

```bash
npm ci
cargo test --manifest-path core/Cargo.toml --lib   # test logic (chạy trên Linux/macOS/Windows)
npm test                                            # test giao diện (Vitest)
npx tsc --noEmit                                    # kiểm tra kiểu TypeScript
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
npm run tauri dev                                   # chạy app (cần Windows để dùng thật)
npm run tauri build                                 # đóng gói file cài (.exe)
```

Phần DPAPI chỉ biên dịch trên Windows; CI (`.github/workflows/ci.yml`) biên dịch và chạy test trên `windows-latest` mỗi lần push.

## Phát hành

Xem [`RELEASING.md`](RELEASING.md): tạo khóa ký cập nhật một lần, rồi đẩy tag `vX.Y.Z` để GitHub Actions build file cài và tạo Release (kèm tự cập nhật).

Logo design by @Kong.viet 

<img width="75" height="75" alt="image" src="https://github.com/user-attachments/assets/4fead5ec-f1dc-4842-b38c-cc26097d9304" />


## Tài liệu

Thiết kế và kế hoạch nằm trong `docs/` (ý tưởng v3 "xem shop hằng ngày" ở `docs/ideas/valorant-shop.md`).
