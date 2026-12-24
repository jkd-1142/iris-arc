<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Trao đổi với một AI, để AI khác viết code. Iris Arc là công cụ dòng lệnh kết nối Claude Code, Codex và Antigravity trong cùng một repo Git, dùng luôn tài khoản bạn đã đăng nhập.

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.1.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

[Cài đặt](#bắt-đầu-nhanh) · [Giao việc](#giao-việc) · [Đổi AI](#đổi-ai-khi-hết-hạn-mức) · [Các lệnh](#các-lệnh) · [Cách hoạt động](#cách-hoạt-động)

</div>

Mình thích vibe code những thứ mình cần hoặc đơn giản là thấy hay. Mình có đăng ký cả Claude, ChatGPT và Antigravity, nên lúc code thường chuyển qua lại giữa Claude Code, Codex và Antigravity. Phiền nhất là cứ mỗi lần một AI hết hạn mức, mình lại phải copy từng đoạn chat sang bên kia rồi giải thích từ đầu xem đang làm đến đâu.

Vậy là mình viết **Iris Arc** để đổi AI mà vẫn làm tiếp được ngay chỗ đang dở. Giờ AI mình đang trò chuyện còn giao được phần code cho AI khác, rồi tự kiểm tra kết quả. Cài thử rồi chia sẻ trải nghiệm với mình nhé!

# Trao đổi với một AI. AI khác viết code.

![Bạn chốt cách sửa trong Claude Code. Iris Arc giao cho Codex, Antigravity review thay đổi, rồi kết quả trả về Claude Code.](site/demo-vi.gif)

<sub>Dựng lại từ một lần chạy thật dài 75 giây trong repo thử nhỏ: Codex sửa code, Antigravity duyệt. Đoạn chat đã được rút gọn.</sub>

- **Hỏi đáp vẫn ở khung chat của bạn.** Khi đã chốt cách sửa, skill đã cài sẽ hướng dẫn AI đang mở chạy `iris-arc delegate`.
- **Bạn chọn ai làm gì.** Chọn AI đầu não, AI viết code và AI review. Muốn đổi cho riêng một việc, chỉ cần nói tên, ví dụ “đưa cho agy”.
- **Không phải đăng nhập thêm.** Iris Arc gọi các CLI đã đăng nhập sẵn trên máy và không hỏi khóa API.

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

Sau đó trình cài mở `iris-arc setup` và hỏi vài câu. Nhấn Enter để lấy mặc định. Chưa ghi gì cho tới khi bạn xác nhận.

| Câu hỏi | Mặc định |
| --- | --- |
| Được gọi những AI nào? | Tất cả AI tìm thấy trên máy |
| Ai làm đầu não? | AI bạn đang mở |
| Ai viết code? | Một AI khác, nếu có |
| Ai review? | AI thứ ba, nếu có |
| Mỗi AI có quyền gì? | `workspace`: chỉ trong repo này |
| Cài skill vào app nào? | Các AI bạn cho phép |

Khởi động lại các app đó sau khi cài. Chạy lại `iris-arc setup` để đổi lựa chọn, hoặc `iris-arc setup --remove` để gỡ. Đặt `IRIS_ARC_NO_SETUP=1` nếu muốn bỏ qua phần hỏi khi cài.

### Để AI cài giúp bạn

```text
Cài Iris Arc từ https://github.com/jkd-1142/iris-arc theo hướng dẫn cho hệ điều hành của tôi.
Kiểm tra Git và đọc trình cài trước khi chạy.
Hỏi trước khi bật tự tiếp quản. Nếu chưa được đồng ý, bỏ qua connect và chỉ chạy iris-arc doctor.
Nếu đã đồng ý, chạy iris-arc connect --agent <tên> với <tên> là CLI của chính bạn (claude, codex hoặc agy). Sau đó chạy iris-arc doctor.
Báo các tệp đã thay đổi và AI nào khả dụng.
Không commit hoặc push.
```

## Giao việc

Thường bạn chỉ cần nói “sửa đi” với AI đang mở. Bạn cũng có thể tự chạy:

```sh
iris-arc delegate "Make slugify treat underscores like spaces. Add a test."
iris-arc delegate --to agy --prompt-file task.md
iris-arc delegate --continue ID "Also cover empty strings"
```

1. AI viết code sửa trong repo và chạy những test nó được phép chạy.
2. AI review đọc thay đổi mà không sửa file. Nếu có lỗi, danh sách lỗi được gửi lại đúng phiên đã viết code, mặc định tổng cộng tối đa hai vòng.
3. AI đang mở nhận kết quả ngắn gọn, xem lại diff và chạy lại test.

Nếu AI viết code hết hạn mức khi chưa sửa gì, Iris Arc thử một AI khác bạn đã cho phép và báo lại. Nếu đã có file bị sửa, Iris Arc dừng và để nguyên cho bạn kiểm tra. Iris Arc không tự hoàn tác file, và luôn dặn AI không commit hay push trừ khi bạn yêu cầu.

### Quyền và hạn mức

- `workspace` là mặc định. Codex sửa được file và chạy test trong repo. Antigravity không chạy được lệnh nên không chạy được test, còn Claude Code có thể không chạy được một số test.
- `full` cho AI chạy mọi lệnh trên máy mà không hỏi, kể cả ngoài repo. Quyền này chỉ bật khi bạn tự chọn: `iris-arc setup --access agy=full`.
- Mỗi lần gọi dùng hạn mức của tài khoản đó. Giao việc giúp chuyển việc sang gói khác, không đảm bảo tổng số token ít hơn. Sửa một hai dòng thì nên làm luôn.
- Kết quả test do AI viết code báo chỉ là lời của nó, và Iris Arc ghi rõ như vậy.

## Đổi AI khi hết hạn mức

![Claude Code tạo form đăng nhập, Codex thêm chức năng quên mật khẩu và Antigravity hoàn thiện email.](site/handoff-vi.svg)

Để chuyển một nhiệm vụ đã lưu, chạy `iris-arc connect` một lần trong dự án. Sau đó mở AI khác trong cùng repo và gõ **`làm tiếp`**. Cả ba đều có thể bắt đầu hoặc tiếp quản.

<details>
<summary>Chạy thủ công và sửa nhiều tệp</summary>

Nếu chỉ muốn chạy bằng lệnh, bỏ qua `connect` ở repo mới. `iris-arc connect --manual` gỡ hook và hướng dẫn tiếp quản do Iris Arc quản lý nếu khớp. Lệnh `connect` thông thường bật tự tiếp quản.

Chỉ dùng repo tin cậy. Iris Arc chạy test trong bản sao tạm, kể cả bước kiểm tra cuối và `recheck`. Node chạy với biến môi trường giới hạn. Thư viện hoặc dữ liệu bị Git bỏ qua có thể thiếu. Test vẫn có thể truy cập đường dẫn tuyệt đối và dịch vụ mạng. Với dự án có dữ liệu quan trọng, hãy dùng máy cô lập và dữ liệu thử.

Ví dụ dùng Node.js và Antigravity CLI đã đăng nhập. `--include-source` gửi trích đoạn mã đến nhà cung cấp, có thể tốn hạn mức. Đọc kế hoạch trước khi áp dụng.

```sh
iris-arc code "Make deliveryTotal add the fee and bulkCost multiply price by quantity" --id shipping --host agy --adapter cli --scope cart.js,tax.js --test shipping.test.js --include-source --allow-host agy --preview
iris-arc plan --id shipping
iris-arc resume --id shipping --host agy --apply --include-source --allow-host agy
```

Với CLI AI, dùng `--scope` thay cho `--file` để liệt kê tối đa 8 tệp cụ thể và sửa tối đa 16 đoạn. Mỗi tệp phải dưới 2.000.000 byte. Với tệp lớn, nên ghi rõ tên hàm trong yêu cầu để Iris Arc chọn đúng trích đoạn. Nếu bản thử trượt, mã gốc được giữ nguyên. Muốn AI đề xuất lại, thay `code "…" --id shipping` trong lệnh đầu bằng `resume --id shipping` và cấp lại quyền cần thiết. Nếu gặp `unresolved`, kiểm tra phiên cũ trước.

</details>

## Cách Iris Arc tiết kiệm token và giữ ngữ cảnh gọn

Hai quy tắc có sẵn luôn bật, không cần cài plugin hay nhắc lại trong prompt. Chỉ với repo dùng tự tiếp quản, chạy lại `iris-arc connect` trong từng repo cũ để cập nhật hướng dẫn cho AI. Nếu việc cập nhật hướng dẫn khiến nhiệm vụ lập trình đã xác minh chuyển sang `stale`, chạy `iris-arc recheck --id login` với ID thực tế để kiểm tra lại.

- **[Caveman](https://github.com/juliusbrussee/caveman)** — Chỉ giữ thông tin cần cho bước tiếp theo. `status` trả tối đa 2.000 ký tự mỗi nhiệm vụ, gồm trạng thái và số liệu kiểm thử nếu có. Thêm `--full` để xem lịch sử và chi tiết.
- **[Ponytail](https://github.com/dietrichgebert/ponytail)** — Tìm code và test tương tự trước khi sửa. Ưu tiên dùng lại hàm có sẵn, sửa đúng nguyên nhân và tránh thêm thư viện không cần thiết.

Iris Arc mượn và điều chỉnh hướng dẫn từ cả hai skill để áp dụng khi sửa và review code. Iris Arc không đóng gói toàn bộ plugin gốc hay nén lịch sử chat riêng.

## Các lệnh

Thay `login` bằng ID nhiệm vụ của bạn. Thay `<goal>` bằng yêu cầu của bạn.

| Lệnh | Chức năng |
| --- | --- |
| `iris-arc doctor` | Kiểm tra CLI của các AI |
| `iris-arc setup` | Chọn agent được gọi, vai trò, quyền và skill |
| `iris-arc delegate "<task>"` | Giao việc cho worker đã cấu hình và review |
| `iris-arc jobs` / `job ID` | Liệt kê các việc đã giao hoặc xem chi tiết một việc |
| `iris-arc wait --id ID` / `cancel --id ID` | Đợi hoặc dừng việc đã giao |
| `iris-arc delegate --continue ID "<yêu cầu tiếp>"` | Tiếp tục phiên của worker |
| `iris-arc connect --manual` | Chuyển sang chế độ thủ công |
| `iris-arc connect` | Kết nối repo hiện tại |
| `iris-arc code "<goal>" --id login --preview` | Xem trước nhiệm vụ mới |
| `iris-arc status --id login` | Xem tiến độ |
| `iris-arc status --id login --full` | Xem chi tiết và lịch sử nhiệm vụ |
| `iris-arc skills list` | Liệt kê skill có sẵn và đã cài |
| `iris-arc skills inspect caveman` | Xem quy tắc tiết kiệm ngữ cảnh |
| `iris-arc skills inspect ponytail` | Xem quy tắc viết code gọn |
| `iris-arc plan --id login` | Đọc kế hoạch |
| `iris-arc roles` | Xem phân công |
| `iris-arc roles say "agy lead" --save` | Chọn Antigravity điều phối dự án |
| `iris-arc resume --host claude --id login` | Tiếp quản theo ID bằng Claude Code |
| `iris-arc resume --id login --apply` | Áp dụng bản đã xem trước |
| `iris-arc wait --id login` | Đợi tác vụ chạy nền |
| `iris-arc report --id login` | Xem kết quả và token theo từng AI |
| `iris-arc cancel --id login` | Yêu cầu hủy |
| `iris-arc resume --id login --retry-cancelled` | Mở lại nhiệm vụ đã hủy |
| `iris-arc resume --id login --retry-unresolved` | Xóa trạng thái chưa rõ của lệnh CLI sau khi đã kiểm tra phiên cũ |

## Cách hoạt động

**Ai điều phối?** Iris Arc ghi nhớ AI đầu tiên nhận diện được khi kết nối hoặc bắt đầu nhiệm vụ. Ví dụ, `iris-arc connect --agent codex` cho biết bạn đang dùng Codex và vẫn kết nối cả ba AI. Nếu đến lúc chạy nhiệm vụ đầu tiên mà chưa biết bạn dùng AI nào, Iris Arc chọn ngẫu nhiên một lần trong các CLI tìm thấy. Nếu không có CLI nào, công việc vẫn ở chế độ cục bộ.

Đổi AI đang làm việc không đổi AI điều phối dự án. Để chỉ định lại, chạy `iris-arc roles say "agy lead" --save`. Có thể dùng `claude`, `codex` hoặc `agy`. Phân công riêng cho từng nhiệm vụ được ưu tiên.

1. Bắt đầu bằng `iris-arc code` hoặc `iris-arc run`. Iris Arc lưu ID nhiệm vụ và bước đang làm vào SQLite trên máy.
2. Hook hoặc hướng dẫn trong dự án xử lý câu `làm tiếp`. Nếu có nhiều nhiệm vụ, chọn một ID.
3. AI mới dùng tiến độ đã lưu và các tệp trong repo. Lịch sử chat riêng vẫn ở AI cũ. Nếu gặp `unresolved`, kiểm tra phiên trước khi thử lại.

## Hiệu năng

Tệp thực thi v2.0.3 có dung lượng **3,14–3,37 MiB**. Với cùng một nhiệm vụ đã qua hai kiểm thử trên Windows, `status` trả **193 ký tự**, so với 2.263 ký tự ở v2.0.2. `status --full` trả 1.030 ký tự. Đây là độ dài JSON đo trước khi kết nối lại, không phải số token tính phí.

Số token lấy từ phản hồi của nhà cung cấp. Khi thiếu dữ liệu, Iris Arc ghi `unknown`. Báo cáo ngắn hơn không đảm bảo chi phí giảm tương ứng.

## Giấy phép và ghi công

Iris Arc mượn và điều chỉnh hướng dẫn từ hai skill được cấp phép MIT

- [Caveman](https://github.com/JuliusBrussee/caveman/blob/8b0c1d3699b8d83e87fe4605b378da20c41555e0/skills/caveman/SKILL.md) © 2026 Julius Brussee — để giữ ngữ cảnh và báo cáo ngắn gọn
- [Ponytail](https://github.com/DietrichGebert/ponytail/blob/356918eba965ee1eac64bd3a7f0dd02108350de5/skills/ponytail/SKILL.md) © 2026 DietrichGebert — để ưu tiên tái sử dụng code và hạn chế thay đổi ngoài phạm vi

[Thông báo bản quyền gốc và điều khoản MIT](NOTICE) · [Apache License 2.0](LICENSE) · [Ghi công bên thứ ba](THIRD-PARTY.md)

## Tác giả

[JKD-1142](https://github.com/JKD-1142)
