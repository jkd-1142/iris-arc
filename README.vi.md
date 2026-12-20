<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Iris Arc là công cụ dòng lệnh giúp Claude Code, Codex và Antigravity tiếp quản cùng một nhiệm vụ lập trình trong một repo Git.

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.0.2-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

Mình thích vibe code những thứ mình cần hoặc đơn giản là thấy hay. Mình có đăng ký cả Claude, ChatGPT và Antigravity, nên lúc code thường chuyển qua lại giữa Claude Code, Codex và Antigravity. Phiền nhất là cứ mỗi lần một AI hết hạn mức, mình lại phải copy từng đoạn chat sang bên kia rồi giải thích từ đầu xem đang làm đến đâu.

Vậy là mình viết **Iris Arc** để đổi AI mà vẫn làm tiếp được ngay chỗ đang dở. Cài thử rồi chia sẻ trải nghiệm với mình nhé!

# Agent hết hạn mức? Mở Codex và gõ “làm tiếp”.

Bạn cũng có thể chuyển sang Claude Code hoặc Antigravity. Chỉ cần mở cùng repo đã kết nối và gõ **`làm tiếp`**. Cả ba đều có thể bắt đầu hoặc tiếp quản nhiệm vụ đã lưu.

![Claude Code tạo form đăng nhập, Codex thêm chức năng quên mật khẩu và Antigravity hoàn thiện email.](site/handoff-vi.svg)

## Bắt đầu nhanh

Cần Git và một repo bạn tin cậy. Đăng nhập các AI muốn dùng. Không cần tài khoản GitHub hay GitHub CLI.

**Windows x64** · Mở PowerShell từ Start

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Linux / macOS** · x64, ARM64 · curl

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

Chạy `iris-arc connect` một lần trong dự án. Mở AI khác trong cùng repo và gõ `làm tiếp` để tiếp quản nhiệm vụ đã lưu.

### Để AI cài giúp bạn

```text
Cài Iris Arc từ https://github.com/jkd-1142/iris-arc theo hướng dẫn cho hệ điều hành của tôi.
Kiểm tra Git và đọc trình cài trước khi chạy.
Trong repo này, chạy iris-arc connect --agent <tên> với <tên> là CLI của chính bạn (claude, codex hoặc agy). Sau đó chạy iris-arc doctor.
Báo các tệp đã thay đổi và AI nào khả dụng.
Không commit hoặc push.
```

## Công cụ

Thay `login` bằng ID nhiệm vụ của bạn. Thay `<goal>` bằng yêu cầu của bạn.

| Lệnh | Chức năng |
| --- | --- |
| `iris-arc doctor` | Kiểm tra CLI của các AI |
| `iris-arc connect` | Kết nối repo hiện tại |
| `iris-arc code "<goal>" --id login --preview` | Xem trước nhiệm vụ mới |
| `iris-arc status --id login` | Xem tiến độ |
| `iris-arc plan --id login` | Đọc kế hoạch |
| `iris-arc roles` | Xem phân công |
| `iris-arc roles say "agy lead" --save` | Chọn Antigravity điều phối dự án |
| `iris-arc resume --host claude --id login` | Tiếp quản theo ID bằng Claude Code |
| `iris-arc resume --id login --apply` | Áp dụng bản đã xem trước |
| `iris-arc wait --id login` | Đợi tác vụ chạy nền |
| `iris-arc report --id login` | Xem kết quả |
| `iris-arc cancel --id login` | Yêu cầu hủy |
| `iris-arc resume --id login --retry-cancelled` | Mở lại nhiệm vụ đã hủy |

## Cách hoạt động

**Ai điều phối?** Iris Arc ghi nhớ AI đầu tiên nhận diện được khi kết nối hoặc bắt đầu nhiệm vụ. Ví dụ, `iris-arc connect --agent codex` cho biết bạn đang dùng Codex và vẫn kết nối cả ba AI. Nếu đến lúc chạy nhiệm vụ đầu tiên mà chưa biết bạn dùng AI nào, Iris Arc chọn ngẫu nhiên một lần trong các CLI tìm thấy. Nếu không có CLI nào, công việc vẫn ở chế độ cục bộ.

Đổi AI đang làm việc không đổi AI điều phối dự án. Để chỉ định lại, chạy `iris-arc roles say "agy lead" --save`. Có thể dùng `claude`, `codex` hoặc `agy`. Phân công riêng cho từng nhiệm vụ được ưu tiên.

1. Bắt đầu bằng `iris-arc code` hoặc `iris-arc run`. Iris Arc lưu ID nhiệm vụ và bước đang làm vào SQLite trên máy.
2. Hook hoặc hướng dẫn trong dự án xử lý câu `làm tiếp`. Nếu có nhiều nhiệm vụ, chọn một ID.
3. AI mới dùng tiến độ đã lưu và các tệp trong repo. Lịch sử chat riêng vẫn ở AI cũ. Nếu gặp `unresolved`, kiểm tra phiên trước khi thử lại.

## Hiệu năng

Tệp thực thi v2.0.2 có dung lượng **3,14–3,36 MiB**. Trên một máy Windows x64, thời gian trung vị của 31 lần chạy `iris-arc status --id <id>` trong repo nhỏ là **405 ms**, gồm cả khởi động tiến trình. Phép đo chỉ tính truy vấn cục bộ. Thời gian AI trả lời tùy nhà cung cấp.


## Giấy phép và ghi công

[Apache License 2.0](LICENSE) · [Thông báo](NOTICE) · [Ghi công bên thứ ba](THIRD-PARTY.md)

## Tác giả

[JKD-1142](https://github.com/JKD-1142)
