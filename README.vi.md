<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Iris Arc là công cụ dòng lệnh giúp Claude Code, Codex và Antigravity tiếp quản cùng một nhiệm vụ lập trình trong một repo Git.

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.0.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

Mình tạo Iris Arc để khỏi phải mô tả lại công việc mỗi khi một AI hết hạn mức. Bản đầu tiên viết bằng Node.js. Bản hiện tại viết bằng Rust, lưu tiến độ vào SQLite trên máy và dùng hook cùng hướng dẫn trong dự án để tiếp tục công việc.

# Claude hết hạn mức? Gõ “làm tiếp” trong Codex.

Mở Codex trong cùng repo đã kết nối và gõ **`làm tiếp`**. Iris Arc đọc tiến độ đã lưu để Codex làm tiếp phần còn dang dở. Bạn không cần kể lại từ đầu.

![Claude Code hết hạn mức khi làm trang đăng nhập. Gõ làm tiếp để Codex tiếp quản phần đặt lại mật khẩu.](site/handoff-vi.svg)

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
Trong repo này, chạy iris-arc connect và iris-arc doctor.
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
| `iris-arc via codex "resume" --id login` | Tiếp quản bằng Codex |
| `iris-arc resume --id login --apply` | Áp dụng bản đã xem trước |
| `iris-arc wait --id login` | Đợi tác vụ chạy nền |
| `iris-arc report --id login` | Xem kết quả |
| `iris-arc cancel --id login` | Yêu cầu hủy |
| `iris-arc resume --id login --retry-cancelled` | Mở lại nhiệm vụ đã hủy |

## Cách hoạt động

1. Iris Arc lưu ID nhiệm vụ và bước đang làm vào SQLite trên máy.
2. Hook hoặc hướng dẫn trong dự án xử lý câu `làm tiếp`. Nếu có nhiều nhiệm vụ, chọn một ID.
3. AI mới dùng tiến độ đã lưu và các tệp trong repo. Lịch sử chat riêng vẫn ở AI cũ. Nếu gặp `unresolved`, kiểm tra phiên trước khi thử lại.

## Hiệu năng

Tệp thực thi v2.0.1 có dung lượng **3,12–3,35 MiB**. Trên một máy Windows x64, thời gian trung vị của 31 lần chạy `iris-arc status --id <id>` trong repo nhỏ là **423 ms**, gồm cả khởi động tiến trình. Phép đo chỉ tính truy vấn cục bộ. Thời gian AI trả lời tùy nhà cung cấp.


## Giấy phép và ghi công

[Apache License 2.0](LICENSE) · [Thông báo](NOTICE) · [Ghi công bên thứ ba](THIRD-PARTY.md)

## Tác giả

[JKD-1142](https://github.com/JKD-1142)
