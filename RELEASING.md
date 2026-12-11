# Phát hành Bình Dân Manager

## Một lần duy nhất: tạo khóa ký cập nhật

App tự cập nhật bằng cách tải `latest.json` từ GitHub Releases. Mỗi bản cập nhật phải được ký bằng khóa của bạn, để không ai khác đẩy được bản giả. Khóa này **miễn phí** và khác với chữ ký số Windows.

1. Trên máy bạn, mở **PowerShell** trong thư mục repo:
   ```powershell
   npm run tauri signer generate -- -w "$env:USERPROFILE\.tauri\binh-dan.key"
   ```
   Đặt một mật khẩu khi được hỏi. Lệnh tạo 2 file:
   - `%USERPROFILE%\.tauri\binh-dan.key` — **khóa bí mật**. Không commit, không gửi cho ai. Mất khóa này thì các máy đã cài sẽ không nhận được bản cập nhật nữa.
   - `%USERPROFILE%\.tauri\binh-dan.key.pub` — khóa công khai. Xem nội dung: `Get-Content "$env:USERPROFILE\.tauri\binh-dan.key.pub"`.
2. Mở `src-tauri/tauri.updater.conf.json`, thay `REPLACE_WITH_PUBLIC_KEY_FROM_RELEASING_MD` bằng **nội dung** file `.pub`. Commit file này (khóa công khai được phép công khai).
3. Trên GitHub: **Settings → Secrets and variables → Actions → New repository secret**:
   - `TAURI_SIGNING_PRIVATE_KEY` = nội dung file `binh-dan.key` (copy: `Get-Content "$env:USERPROFILE\.tauri\binh-dan.key" | Set-Clipboard`)
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = mật khẩu ở bước 1
4. **Settings → Actions → General → Workflow permissions** → chọn **Read and write permissions**.

## Mỗi lần ra bản mới

1. Tăng `version` trong `src-tauri/tauri.conf.json` (ví dụ `0.3.1` → `0.3.2`).
2. Commit, merge vào `main`.
3. Tạo tag đúng số đó và đẩy lên:
   ```bash
   git tag v0.3.2
   git push origin v0.3.2
   ```
4. Tab **Actions** → "Release (Windows)" chạy khoảng 10–15 phút. Xong thì Release `v0.3.2` có file `*-setup.exe` và `latest.json`.
5. Người đã cài bản cũ sẽ thấy dòng **"Có bản mới 0.3.2 — Cập nhật"** khi mở app.

## Lưu ý
- Chưa làm phần "tạo khóa" ở trên: chạy tay vẫn build được file cài (không có tự cập nhật, Actions hiện cảnh báo vàng), nhưng **đẩy tag phát hành sẽ báo lỗi** — một bản phát hành bắt buộc phải tự cập nhật được.
- Chạy tay (Actions → Release (Windows) → Run workflow) chỉ build, không tạo Release; file cài nằm ở mục **Artifacts** của lần chạy.
- Repo phải **public** thì người khác mới tải được file cài và app mới đọc được `latest.json`.
- Windows báo *"Windows protected your PC"* vì app không có chữ ký số: bấm **More info → Run anyway**.
- Build trên máy (`npm run tauri build`) không cần khóa: bản build tại máy không kèm tính năng tự cập nhật.
