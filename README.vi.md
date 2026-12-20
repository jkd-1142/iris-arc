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

## Cài từ GitHub Releases

Cần Git. Không cần tài khoản GitHub hay GitHub CLI. Trình cài chọn đúng kiến trúc, kiểm tra SHA-256 rồi cài cho người dùng hiện tại.

Trên Windows, hãy cài trong PowerShell mở từ Start. Ứng dụng đóng gói có thể chuyển tệp vào LocalCache riêng. Nếu terminal thường không tìm thấy lệnh, chạy lại lệnh cài ở đó và kiểm tra bằng Get-Command iris-arc. Chạy lại iris-arc connect nếu đường dẫn hook thay đổi.

**Windows x64 · PowerShell**

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Ubuntu 24.04 / macOS 15 · x64 + ARM64**

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

[Đọc trình cài](site/install.ps1) · [Shell](site/install.sh) · [GitHub Releases](https://github.com/jkd-1142/iris-arc/releases)

## Kết nối một lần

Chạy một lần trong repo Git của bạn. Iris Arc hỗ trợ Claude Code, Codex và Antigravity.

```sh
iris-arc connect
```

SQLite lưu tiến độ trên máy. Khi nhiều nhiệm vụ đang mở, chọn ID. Tệp xung đột được giữ nguyên.

AI thật có thể tốn hạn mức. Không đưa bí mật vào prompt. Hook có thể chứa đường dẫn cục bộ, hãy kiểm tra trước khi commit.

<details>
<summary>Lệnh CLI và cách xử lý sự cố</summary>

### Theo dõi và tiếp quản

```sh
iris-arc status
iris-arc resume --id login
iris-arc via claude "resume"
```

Chỉ coi verified là hoàn tất. Khi stale, chạy lại kiểm thử. Khi unresolved, kiểm tra phiên cũ trước khi gửi tiếp.

### Chạy nền

Thêm --background để chạy nền. Dùng wait để chờ kết quả hoặc cancel để yêu cầu dừng.

```sh
iris-arc resume --id login --background
iris-arc wait --id login
```

## Gỡ kết nối

```sh
iris-arc hooks remove
iris-arc hosts remove
```

## Tiếp tục sau khi hủy

Lệnh làm tiếp thông thường bỏ qua nhiệm vụ đã hủy. Kiểm tra kế hoạch, sau đó chủ động mở lại đúng ID. Nếu kết quả là preview, xem lại trước khi dùng --apply. Không gửi lại yêu cầu unresolved.

```powershell
iris-arc plan --id sq
iris-arc resume --id sq --retry-cancelled
```

</details>

## Giấy phép và ghi công

[Apache License 2.0](LICENSE) · [Thông báo](NOTICE) · [Ghi công bên thứ ba](THIRD-PARTY.md)

## Tác giả

[JKD-1142](https://github.com/JKD-1142)
