# Ý tưởng v3: Xem shop Valorant hằng ngày (để đó)

_Ngày: 2026-12-09 · Trạng thái: **đã kiểm chứng khả thi, chưa làm**_

## Ý tưởng
Trong app có thêm tab "Shop": xem 4 skin trong ngày (tên, ảnh, giá VP), đồng hồ đếm ngược đến lần đổi shop, bundle, Night Market. Không cần mở Valorant hay Riot Client, và xem được shop của **mọi acc đã lưu**.

## Đã chọn: hướng B — dùng phiên đã lưu để xin token
Hướng A (tự mở Valorant ngầm ~30 giây để lấy token) bị loại vì chậm. Hướng "chỉ mở Riot Client" không làm được: trên bản VNG, API nội bộ của Riot Client báo 404 mọi đường dẫn khi chưa mở Valorant (kiểm chứng 09/12).

## Những gì đã kiểm chứng (09/12, `spike/shop-*.ps1`, acc của tác giả)
- **Cấu trúc file phiên** `RiotGamesPrivateSettings.yaml`:
  - `psl.authorization.riot-client` chứa `refresh_token` (~1333 ký tự), `id_token` (~1250), `is_dpop_bound: false`, `scopes`, các mốc thời gian.
  - `rso-authenticator` chỉ có cookie `tdid` (không có `ssid`) — cách "cookie reauth" cũ của các store checker **không áp dụng**.
  - Token **đọc được, không mã hóa**, và **không khóa vào thiết bị** (`is_dpop_bound: false`).
- **Luồng đọc shop chạy được trọn vẹn:**
  1. `POST https://auth.riotgames.com/token` với `grant_type=refresh_token`, `client_id=riot-client` → access token + id token (+ refresh token mới).
  2. `POST https://entitlements.auth.riotgames.com/api/token/v1` → entitlement token. Account ID (puuid) = trường `sub` trong id token.
  3. Client version lấy từ `https://valorant-api.com/v1/version`; client platform là chuỗi base64 cố định.
  4. `POST https://pd.ap.a.pvp.net/store/v3/storefront/{puuid}` (body `{}`) → shop. **Shard của VNG là `ap`.**
  5. 4 skin nằm ở `SkinsPanelLayout.SingleItemStoreOffers`; tên lấy từ `https://valorant-api.com/v1/weapons/skinlevels` (map theo `OfferID`).

## Ràng buộc bắt buộc: refresh token bị xoay
Mỗi lần xin token, Riot trả về **refresh token mới và vô hiệu cái cũ** (kiểm chứng: `rotated: YES`).
- Nếu không xử lý: phiên đã lưu của acc thành cũ → lần đổi sang acc đó sẽ bắt đăng nhập lại → **tính năng shop phá tính năng đổi acc**.
- **Cách xử lý:** mỗi lần đọc shop, ghi refresh token mới ngược vào phiên đã lưu của acc đó (thay đúng dòng `refresh_token` trong `psl.authorization.riot-client`). Cùng tinh thần với "lưu lại trước khi tráo" đã có ở v2.
- Shop đổi mỗi ngày lúc **07:00 giờ Việt Nam** (00:00 UTC) → mỗi acc chỉ cần đọc (và xoay token) **1 lần/ngày**. Cache kết quả trong ngày.

## Lưu ý khi làm thật
- **Acc đang mở:** Riot Client cũng tự xoay token trong file phiên đang chạy. Đọc shop cho acc đang mở dễ tranh chấp với Riot Client. An toàn nhất: chỉ đọc shop bằng **bản phiên đã lưu** của từng acc, và với acc đang mở thì lưu lại phiên (save-back) trước rồi mới đọc.
- **Không in, không log** refresh token / access token / id token / puuid (giữ quy tắc bảo mật của v2).
- **Không chính thức:** Riot không có API shop. Có thể bị chặn hoặc đổi bất cứ lúc nào (dịch vụ HenrikDev đã bị chặn endpoint shop). Khả năng bị khóa acc thấp nhưng không bằng 0.
- **Không liên quan Vanguard** (chỉ gọi API qua mạng).

## Còn phải thử khi làm thật
1. Đọc shop → ghi refresh token mới vào phiên đã lưu → dùng app đổi sang acc đó → **vẫn vào thẳng được**.
2. Lặp lại vài ngày liên tiếp để chắc token xoay ổn định.
3. Night Market (`BonusStore`) và bundle (`FeaturedBundle`) đọc đúng trên bản VNG.
4. Nếu ghi token ngược không giữ được phiên → phương án dự phòng: chỉ cho xem shop của **acc đang mở** (dùng phiên live, không động tới các acc khác).
