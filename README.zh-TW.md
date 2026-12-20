<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Iris Arc 是一款命令列工具，讓 Claude Code、Codex 和 Antigravity 在同一個 Git 儲存庫接手彼此的程式開發工作。

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.0.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

我開發 Iris Arc，是為了在 AI 用完額度時省去重新說明任務的麻煩。最初的原型使用 Node.js，後來改用 Rust，在本機以 SQLite 儲存進度，並透過專案掛鉤與指示接續工作。

# Claude 額度用完了？交給 Codex 接手。

在同一個已連線的儲存庫開啟 Codex，輸入 **`resume`**。Iris Arc 會讀取已儲存的進度，讓 Codex 接著完成工作，無需重新說明。

![Claude Code 建立登入表單後用完額度。在 Codex 輸入 resume，接手密碼重設功能。](site/handoff-zh-TW.svg)

## 從 GitHub Releases 安裝

請先安裝 Git。無須 GitHub 帳號或 GitHub CLI。安裝程式會選取合適的版本、驗證 SHA-256，並安裝至目前使用者的目錄。

Windows 使用者請從開始功能表開啟 PowerShell 安裝。封裝應用程式可能將檔案重新導向自己的 LocalCache。若一般終端機找不到指令，請在該處重新安裝，並用 Get-Command iris-arc 檢查。掛鉤路徑變更時請重新連線。

**Windows x64 · PowerShell**

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Ubuntu 24.04 / macOS 15 · x64 + ARM64**

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

[檢視安裝指令碼](site/install.ps1) · [Shell](site/install.sh) · [GitHub Releases](https://github.com/jkd-1142/iris-arc/releases)

## 首次連線

在 Git 儲存庫中執行一次即可。Iris Arc 支援 Claude Code、Codex 和 Antigravity。

```sh
iris-arc connect
```

SQLite 會在本機儲存進度。有多個任務時，請選擇任務 ID。發生衝突時保留原始檔案。

呼叫 AI 可能消耗額度。請勿在提示中輸入金鑰。提交前請檢查掛鉤中的本機路徑。

<details>
<summary>其他 CLI 指令與疑難排解</summary>

### 追蹤與接手

```sh
iris-arc status
iris-arc resume --id login
iris-arc via claude "resume"
```

只有 verified 表示已完成。遇到 stale 時請重新測試。遇到 unresolved 時，請先檢查上次工作階段，再決定是否重試。

### 背景任務

加上 --background 即可在背景執行，用 wait 等待結果，或用 cancel 要求停止。

```sh
iris-arc resume --id login --background
iris-arc wait --id login
```

## 中斷連線

```sh
iris-arc hooks remove
iris-arc hosts remove
```

## 繼續已取消的任務

一般的繼續指令會略過已取消的任務。先檢查計畫，再指定 ID 重新開啟。若結果是 preview，請先確認再使用 --apply。若狀態為 unresolved，請勿直接重送。

```powershell
iris-arc plan --id sq
iris-arc resume --id sq --retry-cancelled
```

</details>

## 授權條款與致謝

[Apache License 2.0](LICENSE) · [聲明](NOTICE) · [第三方致謝](THIRD-PARTY.md)

## 作者

[JKD-1142](https://github.com/JKD-1142)
