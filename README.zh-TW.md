<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

[Tiếng Việt](README.md) · [English](README.en.md) · [繁體中文](README.zh-TW.md)

[![CI](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml/badge.svg)](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml) ![Rust](https://img.shields.io/badge/Rust-2.0.0-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc)

</div>

# 切換助手。 保留進度。

在同一個 Git 儲存庫中，讓 Claude Code、Codex 和 Antigravity 接續工作。Iris Arc 會在本機儲存進度，重新測試程式碼後再確認完成。

![Claude Code 預覽修改，Codex 接手後通過兩項測試](site/demo.gif)

*CLI 交接模擬*

## 從 GitHub Releases 安裝

請先安裝 Git。無須 GitHub 帳號或 GitHub CLI。安裝程式會選取合適的版本、驗證 SHA-256，並安裝至目前使用者的目錄。

**Windows x64 · PowerShell**

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Ubuntu 24.04 / macOS 15 · x64 + ARM64**

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

[檢視安裝指令碼](site/install.ps1) · [Shell](site/install.sh) · [GitHub Releases](https://github.com/jkd-1142/iris-arc/releases)

## 在空白 Git 儲存庫中試用

此 JavaScript 範例需要 Node.js 24。請只在可信任的儲存庫中執行測試。

```sh
iris-arc code 'area(3,4) => 12; area(8,5) => 40' --id area --preview
iris-arc plan --id area
iris-arc resume --id area --apply
iris-arc report --id area
```

## 首次連線

```sh
iris-arc --version
iris-arc doctor
iris-arc connect
```

**繼續** · Claude Code / Codex / Antigravity

SQLite 會在本機儲存進度。有多個任務時，請選擇任務 ID。發生衝突時保留原始檔案。

### 追蹤與接手

```sh
iris-arc status
iris-arc resume --id area
iris-arc via claude "resume"
```

只有 verified 表示已完成。遇到 stale 時請重新測試。遇到 unresolved 時，請先檢查上次工作階段，再決定是否重試。

### 背景任務

加上 --background 即可在背景執行，用 wait 等待結果，或用 cancel 要求停止。

```sh
iris-arc resume --id area --background
iris-arc wait --id area
```

## 測試

| 每個平台的測試數 | 線上交接方向 | 持續整合平台 | 常駐服務 |
|---|---|---|---|
| 19/19 | 6/6 | 5/5 | 0 |

六個交接方向均使用真實 CLI，每個助手的本機審查額度為一次。測試未刻意耗盡帳戶額度。

呼叫 AI 可能消耗額度。請勿在提示中輸入金鑰。提交前請檢查掛鉤中的本機路徑。

```sh
cargo test --release --locked
```

## 中斷連線

```sh
iris-arc hooks remove
iris-arc hosts remove
```

