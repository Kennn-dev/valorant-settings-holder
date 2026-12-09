# Ý tưởng v3 — Xem shop Valorant hằng ngày (để đó, chưa làm)

_Ngày: 2026-12-09 · Trạng thái: thảo luận, chờ kết quả spike_

## Mục đích
Tab "Shop" trong app: xem 4 skin trong ngày, bundle, Night Market, đồng hồ đếm ngược đến lần đổi shop, mà không phải mở game. Shop đổi mỗi ngày lúc 07:00 giờ VN (00:00 UTC).

## Hướng đã chọn: B — dùng phiên đã lưu
Dùng cookie "Stay signed in" trong file phiên của mỗi acc để xin token thẳng từ máy chủ đăng nhập Riot, rồi gọi API shop. Không cần mở Riot Client hay game; xem được shop của mọi acc đã lưu.

Luồng: cookie (ssid) → auth.riotgames.com/authorize → access token → entitlement → `POST https://pd.{shard}/store/v3/storefront/{puuid}` → đổi UUID sang tên/ảnh bằng valorant-api.com. Gọi 1 lần/ngày/acc.

## Đã loại
- **Mức 1 (chỉ bật Riot Client):** spike 09/12 cho thấy API nội bộ Riot Client trả 404 cho mọi endpoint kể cả khi đã đăng nhập (bản VNG) — token chỉ có sau khi mở Valorant. Không làm được.
- **Hướng A (tự mở game ngầm ~30s lấy token):** làm được nhưng chậm, mất ý nghĩa "khỏi mở game".

## Rủi ro
1. **Lớn nhất — có hỏng chức năng đổi acc không.** Nếu xin token làm ssid trong file phiên mất hiệu lực, lần đổi sang acc đó sẽ phải đăng nhập lại. Cách xử lý nếu xảy ra: ghi cookie mới ngược vào file phiên đã lưu.
2. API shop không chính thức — Riot có thể chặn/đổi bất cứ lúc nào (endpoint store-offers của HenrikDev đã bị gỡ, trả 404 RiotImplementationRemoved).
3. Bản VNG có thể dùng shard/tiền tệ khác — shard đoán là `ap`.
4. Không có rủi ro Vanguard (chỉ gọi API qua mạng).

## Cần thử trước khi làm (spike/shop-spike.ps1)
1. `-Mode token`: xin được token từ phiên đã lưu không (acc VNG).
2. `-Mode shop -Shard ap`: ra đúng 4 skin như trong game không.
3. `-Mode session-safe`: xin token 4 lần → ssid trong file có đổi không → rồi đổi sang acc đó bằng app, Riot có vào thẳng không. **Đây là câu quyết định B có dùng được không.**
