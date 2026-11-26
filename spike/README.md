# Task 1 — Spike (chạy trên Windows)

Mục tiêu: xác nhận API và **thời điểm áp/trả settings** trước khi viết phần chạy thật.
Nên dùng **acc của chính bạn** để thử, và chỉ đổi 1 settings dễ thấy (độ nhạy chuột).

## Chuẩn bị
```powershell
cd <thư mục chứa spike.ps1>
Set-ExecutionPolicy -Scope Process Bypass
```
Mở Riot Client, đăng nhập, **mở Valorant** và đứng ở menu chính.

## Các bước
_Kết quả probe (25/11): token chỉ có khi **game đang chạy**. Vì vậy các bước dưới đây đều làm khi đã vào Valorant, đứng ở menu chính._

1. **Đọc settings:** `.\spike.ps1 -Mode dump` → có file trong `spike-out\`. Gửi mình dòng output, *không cần* gửi file. **Giữ file này**, bước 5 sẽ dùng để trả lại.
2. **Key nào tự đổi?** `.\spike.ps1 -Mode diff` → gửi mình 2 dòng output.
3. **Game có nhận settings ngay không?** Copy file ở bước 1 thành `spike-out\test.json`. Mở file, tìm `MouseSensitivity` (hoặc tên gần giống), đổi giá trị, ví dụ 0.5 → 0.9, rồi lưu. Chạy `.\spike.ps1 -Mode put -File spike-out\test.json`. Vào settings trong game: sens có đổi thành 0.9 không? Nếu chưa, thử đóng và mở lại menu settings.
4. **Game có ghi đè khi thoát không?** Thoát hẳn Valorant, không chỉnh gì thêm, **để Riot Client vẫn mở**:
   - a. Chạy `.\spike.ps1 -Mode probe` → sau khi game tắt, các endpoint còn OK không?
   - b. Mở lại Valorant, vào settings: sens đang là 0.9 hay giá trị cũ?
5. **Trả lại:** khi game đang mở, chạy `.\spike.ps1 -Mode put -File spike-out\<file bước 1>` → sens về như cũ.

## Gửi lại cho mình
- Output bước 1 và 2.
- Bước 3: sens có đổi không, có cần mở lại menu không.
- Bước 4a: output probe. Bước 4b: sens là 0.9 hay giá trị cũ.
- Lỗi nếu có (copy nguyên dòng đỏ).

## Kết quả
_(điền sau khi chạy)_
