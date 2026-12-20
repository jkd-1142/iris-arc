<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

[![CI](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml/badge.svg)](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml) ![Rust](https://img.shields.io/badge/Rust-2.0.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

# Đổi AI. Giữ tiến độ.

Tiếp tục công việc giữa Claude Code, Codex và Antigravity trong một repo Git. Iris Arc lưu bước đang làm và kiểm tra lại mã trước khi báo xong.

![Claude Code tạo bản xem trước, Codex tiếp quản và cả hai test đều đạt](site/demo.gif)

*Mô phỏng chuyển giao bằng CLI*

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

## Thử trong repo Git trống

Cần Node.js 24 cho ví dụ JavaScript. Chỉ chạy kiểm thử trong repo tin cậy.

```sh
iris-arc code 'area(3,4) => 12; area(8,5) => 40' --id area --preview
iris-arc plan --id area
iris-arc resume --id area --apply
iris-arc report --id area
```

Bản xem trước liệt kê hai tệp dự kiến tạo. Dùng `plan` để kiểm tra trước khi chạy `--apply`. Khi cả hai kiểm thử đạt, báo cáo hiển thị `verified`.

![Nhiệm vụ area trước và sau khi áp dụng thay đổi](site/area.svg)

## Kết nối một lần

```sh
iris-arc --version
iris-arc doctor
iris-arc connect
```

**làm tiếp** · Claude Code / Codex / Antigravity

SQLite lưu tiến độ trên máy. Khi nhiều nhiệm vụ đang mở, chọn ID. Tệp xung đột được giữ nguyên.

### Theo dõi và tiếp quản

```sh
iris-arc status
iris-arc resume --id area
iris-arc via claude "resume"
```

Chỉ coi verified là hoàn tất. Khi stale, chạy lại kiểm thử. Khi unresolved, kiểm tra phiên cũ trước khi gửi tiếp.

### Chạy nền

Thêm --background để chạy nền. Dùng wait để chờ kết quả hoặc cancel để yêu cầu dừng.

```sh
iris-arc resume --id area --background
iris-arc wait --id area
```

## Kiểm thử

| Bài thử mỗi nền tảng | Chiều chuyển giao online | Nền tảng CI | Dịch vụ thường trực |
|---|---|---|---|
| 21/21 | 6/6 | 5/5 | 0 |

Sáu chiều dùng CLI thật với giới hạn cục bộ một lượt đánh giá mỗi host. Không chủ động làm cạn hạn mức tài khoản.

AI thật có thể tốn hạn mức. Không đưa bí mật vào prompt. Hook có thể chứa đường dẫn cục bộ, hãy kiểm tra trước khi commit.

```sh
cargo test --release --locked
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

## Chẩn đoán hook Claude

Hook chỉ xử lý sự kiện UserPromptSubmit có cwd trong đúng repo và câu lệnh tiếp tục độc lập. Đầu vào khác sẽ được bỏ qua. Dùng PowerShell 7 để thử mà không thay đổi nhiệm vụ. Đặt IRIS_ARC_HOOK_DEBUG=1 để in lý do bỏ qua vào stderr, không ghi nội dung prompt.

```powershell
@{hook_event_name="UserPromptSubmit"; cwd=$PWD.Path; prompt="resume"} | ConvertTo-Json -Compress | iris-arc hook claude --diagnose
```

## Giấy phép và ghi công

[Apache License 2.0](LICENSE) · [Thông báo](NOTICE) · [Ghi công bên thứ ba](THIRD-PARTY.md)

## Tác giả

[JKD-1142](https://github.com/JKD-1142)
