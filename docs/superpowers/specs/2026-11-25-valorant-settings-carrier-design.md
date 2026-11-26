# Valorant Settings Carrier — Design

_Ngày: 2026-11-25 · Bản 2 (chuyển sang thủ công sau kết quả spike) · Trạng thái: đã duyệt (2026-11-26)_

## 1. Mục đích và lý do

Khi chơi Valorant bằng acc của người khác, người chơi phải chỉnh lại toàn bộ settings (sens, keybind, crosshair, đồ họa…) cho quen tay, sau đó chủ acc lại phải chỉnh về như cũ. Rất phiền.

App desktop nhỏ này giúp **một người dùng**:
1. Lưu bộ settings của chính mình ra máy (lấy từ acc chính).
2. Khi chơi acc khác trên máy mình, **bấm nút** để áp settings của mình vào acc đó.
3. Chơi xong, **bấm nút** để trả lại nguyên vẹn settings của chủ acc.

Ràng buộc cốt lõi: Valorant lưu phần lớn settings **trên server, gắn với từng acc**. Vì vậy app buộc phải đi theo trình tự **backup → áp → trả lại**. Lời hứa "không làm hỏng settings của chủ acc" được giữ bằng một bản backup lưu ra file, khôi phục được kể cả khi có sự cố.

**Vì sao làm thủ công (bản 2):** kết quả spike cho thấy Riot Client chỉ cấp token khi **game đang chạy**. Vì vậy không thể tự áp settings "trước khi bấm Play". Người dùng đã chọn để mình tự quyết định lúc nào áp và lúc nào trả.

## 2. Mục tiêu / Không làm / Thất bại nếu

**Mục tiêu**
- Một nút để lưu settings của tôi từ acc chính.
- Một nút "Áp settings của tôi" và một nút "Trả lại" cho acc đang mở.
- Không bao giờ làm mất settings gốc của chủ acc, kể cả khi app hoặc máy crash, hay khi bấm "Áp" nhiều lần.
- Nhắc người dùng khi vẫn còn acc chưa được trả settings.

**Không làm (non-goals)**
- **Không tự áp, không tự trả.**
- Không tự khởi động cùng Windows.
- Không có nhiều profile, không chia sẻ file settings, không hỗ trợ phòng net.
- Không có server, không có tài khoản, không có cloud.
- Không có chức năng đổi acc hay lưu mật khẩu.
- Không chọn lẻ từng nhóm settings: áp toàn bộ hoặc không áp gì.
- Chỉnh sửa settings trong lúc chơi acc người khác **không** được lưu vào bộ settings của tôi.

**Thất bại nếu (anti-goals)**
- Chủ acc mất settings gốc mà không còn cách nào lấy lại.
- App đọc hoặc ghi bộ nhớ game, chèn code vào game, hay làm bất cứ điều gì dễ bị Vanguard coi là gian lận.
- App nặng hoặc gây giật lag khi chạy cạnh game.

## 3. Ràng buộc và bối cảnh kỹ thuật

- **Chỉ chạy trên Windows.**
- **Hai nơi lưu settings:**
  - *Trên server*, gắn với acc (sens, keybind, crosshair, minimap, âm thanh…): đọc và ghi qua dịch vụ player-preferences của Riot (key `Ares.PlayerSettings`, dữ liệu nén deflate rồi mã hóa base64). Token lấy qua **API nội bộ của Riot Client** (`lockfile` → `/entitlements/v1/token`). Tên acc lấy từ `/chat/v1/session` (`game_name`, `game_tag`).
  - *Trên máy*, trong thư mục riêng của từng acc: `%LocalAppData%\VALORANT\Saved\Config\<puuid>-<region>\Windows\GameUserSettings.ini` (settings đồ họa).
- **Đã kiểm chứng bằng spike (25–26/11):** các endpoint token, chat và session trả 404 khi Riot Client vừa mở mà chưa chạy game lần nào. Chúng trả OK khi Valorant đang chạy, và **vẫn OK sau khi tắt game** nếu Riot Client còn mở (`put` và `diff` chạy được với `game running: False`). ⇒ **Các nút dùng được bất cứ khi nào API trả lời được**, tức là đã mở Valorant ít nhất một lần trong phiên Riot Client này. `diff`: không có key nào tự đổi giữa 2 lần đọc ⇒ `IGNORED_KEYS` để trống. Các key gốc: `actionMappings, axisMappings, boolSettings, floatSettings, intSettings, roamingSetttingsVersion, settingsProfileData, settingsProfiles, stringSettings`.
- **Đã kiểm chứng (26/11):** chép đè các file `.ini` trong thư mục acc của mình sang thư mục acc khác **không** mang theo được settings. Game vẫn dùng settings trên server của acc đó. ⇒ Bắt buộc phải đi qua server.
- **Đã kiểm chứng (26/11, spike bước 3–4, lần thử thứ 2):** ghi lên server khi game đang mở → game **nhận ngay** (sens đổi trong game), và **không ghi đè** khi thoát (mở lại game vẫn giữ giá trị mới). ⇒ **Không cần khởi động lại game.**
  - Lưu ý: ở lần thử đầu, sens trong game không đổi, chưa rõ lý do (có thể đã sửa nhầm key hoặc đang mở sẵn menu settings). App sẽ hiện gợi ý nhỏ sau khi áp: `Nếu chưa thấy đổi, đóng rồi mở lại menu Settings trong game.`
- **Vanguard:** app chỉ gọi HTTP API và đọc/ghi file, **không đụng vào bộ nhớ game**. Rủi ro thực tế là Riot đổi API khiến app hỏng.
- **Tham khảo:** [MAOS](https://github.com/ngluky/MAOS), [valorant-api-docs](https://github.com/techchrism/valorant-api-docs).

## 4. Các phương án đã cân nhắc

| Phương án | Ưu | Nhược |
|---|---|---|
| **A. Tauri + React** ✅ | Nhẹ (~5–10MB, ~30–50MB RAM), giao diện viết bằng React quen thuộc, có sẵn icon khay | Phải học/cài thêm Rust |
| B. Electron + React | Toàn bộ JS/TS, ít cài đặt nhất | ~100MB+, 150–300MB RAM khi chạy cạnh game |
| C. Python + pystray | Viết nhanh, tham khảo được code MAOS | Không dùng React; dễ bị antivirus báo nhầm |

**Đã chọn A.**

Về chế độ hoạt động: **tự động** (bản 1) bị loại vì token chỉ có khi game chạy. Người dùng chọn **thủ công**.

## 5. Hành vi

### 5.1 Lưu settings của tôi
- Mở game bằng acc chính → bấm **"Lưu settings từ acc hiện tại"**.
- App lưu vào `my-settings.json` gồm: puuid, settings trên server (dạng gốc), nội dung `GameUserSettings.ini`, thời điểm lưu.
- Chỉ có một bộ settings. Lưu lần nữa sẽ ghi đè; bản trước được giữ ở `my-settings.json.prev`.
- **Không cho lưu** khi acc đang đăng nhập còn backup `pending` (acc mượn đang mang settings của tôi): báo `Acc này đang mang settings của bạn — hãy Trả lại trước, rồi lưu trên acc của bạn`.

### 5.2 Áp settings (nút "Áp settings của tôi")
Chỉ bấm được khi API trả lời được **và** acc đang đăng nhập **không phải** acc chính **và** đã có settings của tôi.
1. Đọc settings hiện tại của acc.
2. **Backup** (cả phần server lẫn .ini) vào `backups/<puuid>.json`, trạng thái `pending`.
   - **Không bao giờ ghi đè một backup đang `pending`**: đó là bản gốc của chủ acc. Acc lúc này có thể đang mang settings của tôi, hoặc settings của tôi cộng thêm những chỗ tôi chỉnh trong game; trường hợp nào cũng không được thay bản gốc. _(Sửa 26/11 sau review: quy tắc cũ chỉ bỏ qua khi settings giống hệt của tôi, nên sẽ làm mất bản gốc nếu tôi đã chỉnh gì đó trong game.)_
   - Trước khi ghi đè một backup cũ, giữ lại bản `.prev`.
3. Ghi settings của tôi lên server và vào file .ini.
4. Hiện thông báo `Đã áp settings của bạn cho <tên>. Nếu chưa thấy đổi, đóng rồi mở lại menu Settings trong game.`

### 5.3 Trả lại (nút "Trả lại")
Chỉ bấm được khi API trả lời được và **đúng acc** có backup `pending` đang đăng nhập. Trả được cả sau khi đã tắt game, miễn là Riot Client còn mở.
- Ghi backup trở lại server và file .ini → đánh dấu `restored`.
- Lỗi mạng: giữ nguyên `pending`, báo lỗi, người dùng bấm lại.

### 5.4 Nhắc chưa trả
- Trong cửa sổ app, với mỗi backup `pending`: `⚠ Acc "<tên>" chưa được trả settings`. Nếu đúng acc đó đang mở thì có thêm nút **[Trả ngay]**.
- **Khi app đang ẩn dưới khay** mà game vừa tắt trong lúc acc đó vẫn `pending` → hiện thông báo Windows: `Acc "<tên>" chưa được trả settings. Mở app để trả.`
- Nếu cửa sổ app đang mở thì chỉ hiện cảnh báo trong cửa sổ, không có thông báo Windows.

### 5.5 Cửa sổ và khay hệ thống
```
┌ Valorant Settings Carrier ─────────────┐
│ Settings của tôi: đã lưu 25/11 21:40   │
│ [Lưu settings từ acc hiện tại]         │
│                                        │
│ Acc đang mở: Bạn_A#VN2               │
│ [Áp settings của tôi]   [Trả lại]      │
│                                        │
│ ⚠ Bạn_A#VN2 chưa được trả settings     │
└────────────────────────────────────────┘
```
- Khi API chưa trả lời được (chưa mở Valorant lần nào trong phiên Riot Client này): các nút mờ đi, kèm dòng `Mở Valorant để dùng`.
- Bấm X → ẩn xuống khay. Menu khay có `Mở` / `Thoát`.
- Thoát khi còn backup `pending` → hỏi `Acc "<tên>" chưa được trả settings.` với các lựa chọn `Trả ngay rồi thoát` (chỉ hiện khi đúng acc đó đang đăng nhập và API trả lời được) / `Vẫn thoát` / `Hủy`.
- Cứ khoảng 2 giây app kiểm tra một lần trạng thái (acc nào đang mở, game có chạy không) để cập nhật cửa sổ và phát hiện lúc game tắt. Lần kiểm tra này chỉ đọc, không ghi gì.

## 6. Các quyết định của Claude (người dùng chưa xác nhận từng điểm)
- Mang theo toàn bộ settings: cả trên server lẫn file .ini đồ họa.
- Backup lưu theo từng acc, có bản `.prev`.
- Dữ liệu lưu trong `%AppData%\valorant-settings-carrier\`.
- Không gửi telemetry, không gọi mạng ra ngoài ngoài các endpoint của Riot.

## 7. Để lại cho người build
- Thông báo lỗi khi API không phản hồi.
