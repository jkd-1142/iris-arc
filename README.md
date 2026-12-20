<div align="center">
  <img src="site/mark.svg" width="74" alt="">
  <h1>Iris Arc</h1>
  <p><b>Đổi AI, giữ tiến độ.</b></p>
  <p>Tiếp tục công việc giữa Claude Code, Codex và Antigravity trong cùng repo Git.</p>
  <p><kbd>Rust 2.0.0-rc.1</kbd> <kbd>SQLite</kbd> <kbd>Windows</kbd> <kbd>Linux</kbd> <kbd>macOS</kbd></p>
  <p><a href="#install">Cài đặt</a> · <a href="#demo">Demo</a> · <a href="#usage">Lệnh</a> · <a href="#checks">Kiểm thử</a> · <a href="https://jkd1142.site/">Website</a></p>
</div>

> **Bản thử nghiệm.** Đã chạy 17 bài kiểm thử Rust trên Windows x64, Ubuntu x64 và ARM64, macOS Intel và Apple Silicon. Claude, Codex và Antigravity đã từng xác minh thành công bài sửa số học trực tuyến trong repo tạm trên Windows. Chưa xác nhận toàn bộ tính năng v1 hoặc sáu chiều tiếp quản bằng CLI thật trên bản Rust.

<a id="install"></a>
## Cài bằng một lệnh

Cài Git trước. Hai lệnh dùng máy chủ phát hành [jkd1142.site](https://jkd1142.site/#install) và chỉ hoạt động sau khi gói RC được triển khai. Có thể đọc trình cài [PowerShell](site/install.ps1) hoặc [sh](site/install.sh) trước khi chạy.

**Windows x64 · PowerShell**

```powershell
irm https://jkd1142.site/install.ps1 | iex
```

**Ubuntu 24.04 và macOS 15 · x64 hoặc ARM64**

```sh
curl -fsSL https://jkd1142.site/install.sh | sh
```

Trình cài tải đúng tệp thực thi, so SHA-256 với tệp trên cùng máy chủ, kiểm tra phiên bản rồi thêm thư mục cài vào PATH người dùng. Mở lại terminal nếu cần. Unix cần curl và sha256sum hoặc shasum. Bản macOS chưa được Apple công chứng.

| Nhu cầu | Môi trường |
|---|---|
| Lưu và tiếp quản nhiệm vụ | Git và Iris Arc. SQLite đã tích hợp |
| Sinh hàm và chạy kiểm thử JavaScript | Node.js 24 |
| Kiểm thử dự án Rust | Cargo, Cargo.lock và phụ thuộc đã tải |
| Model cục bộ | curl và máy chủ Ollama hoặc llama.cpp trên loopback |
| Gọi AI qua CLI | Cài và đăng nhập từng CLI muốn dùng, cấp quyền theo lệnh |

<a id="demo"></a>
## Thử trong repo Git trống

```sh
relaykit --version
relaykit code 'Tính diện tích; area(3,4) => 12; area(8,5) => 40' --id area --preview
relaykit resume --id area --apply
relaykit report --id area
```

Chế độ xem trước thử mã trong bản sao tạm. Khi áp dụng, Iris Arc kiểm tra lại tệp và chạy test trên mã vừa ghi. Ví dụ tạo `src/area.mjs` và `tests/area.test.mjs`. Bộ tìm công thức offline có giới hạn. Với yêu cầu mở, có thể dùng `relaykit code 'Mục tiêu' --engine ollama --model TEN_MODEL --preview`.

<a id="usage"></a>
## Tiếp quản

Trong repo tin cậy, chạy `relaykit doctor` để kiểm tra phiên bản CLI và `relaykit connect` để tạo hướng dẫn và hook cục bộ. Gõ **làm tiếp** trong phiên đã nạp hook. Quyền và khả năng nạp hook phụ thuộc ứng dụng. Xem thay đổi trước khi commit để loại cấu hình cục bộ.

| Việc | Lệnh |
|---|---|
| Danh sách và bằng chứng | `relaykit status` |
| Tiếp quản trên máy | `relaykit resume --id demo` |
| Chọn host cục bộ | `relaykit via claude "làm tiếp"` · thay bằng `codex` hoặc `agy` |
| Chạy nền rồi theo dõi | `relaykit resume --background --id demo` · `relaykit wait --id demo` |
| Hủy | `relaykit cancel --id demo` |
| Kiểm tra lại mã đã sửa tay | `relaykit recheck --id demo` |
| Xem vai trò, kỹ năng, bộ nhớ | `relaykit roles` · `relaykit skills list` · `relaykit memory list` |
| Gỡ kết nối | `relaykit hooks remove` rồi `relaykit hosts remove` |

Chỉ coi nhiệm vụ hoàn tất khi trạng thái là `verified`. Khi `stale`, đầu vào đã thay đổi. Khi `blocked`, xem lỗi và đối chiếu diff. Nếu có `unresolved`, kiểm tra kết quả gọi trước đó trước khi thực hiện thêm yêu cầu. Lệnh `via` chọn host cho bộ điều phối cục bộ. Dùng `relaykit codex --check` để kiểm tra cấu hình. Lệnh `relaykit codex "làm tiếp" --allow-host codex` gọi Codex thật và có thể dùng hạn mức. Chưa xác minh luồng Codex độc lập và cơ chế chuyển phiên khi hết hạn mức trên bản này.

## Dữ liệu và quyền

- Chỉ chạy trong repo tin cậy. Test và công cụ build có thể thực thi mã với quyền của bạn, kể cả khi dùng bản sao tạm.
- Nhiệm vụ, nội dung bản sửa và bằng chứng nằm trong `~/.local/state/tasks` hoặc `STATE_HOME`. Thử bản RC với bản sao repo và kho trạng thái riêng. Tránh chạy v1 và v2 đồng thời trên cùng dữ liệu.
- CLI thật dùng `--adapter native` và cần `--allow-host` cho từng host. Lệnh có thể dùng hạn mức. CLI có thể đọc repo. Model loopback nhận mã nguồn và test. Không đưa bí mật vào prompt.
- Gỡ cài đặt bằng cách gỡ kết nối trong repo, xóa tệp `relaykit.exe` trong `%LOCALAPPDATA%\RelayKit\bin` hoặc `~/.local/bin/relaykit` trên Unix và bỏ mục PATH riêng nếu không còn dùng. Dữ liệu nhiệm vụ được giữ riêng.

<a id="checks"></a>
## Dựng và kiểm thử từ nguồn

Cần Rust stable, trình biên dịch C cho SQLite, Git và Node.js 24 để chạy fixture. Trên Windows dùng Visual Studio Build Tools với C++ và Windows SDK. Trên macOS dùng Xcode Command Line Tools.

```sh
cargo build --release --locked
cargo test --release --locked
```

Tệp thực thi nằm trong `target/release`. [Số liệu](site/checks.json) chỉ đếm bài thử Rust. [CI](.github/workflows/native.yml) cấu hình chạy trên năm nền tảng. Các bài CI chạy offline với fixture. Phép thử online được thực hiện riêng. Demo web là mô phỏng.





