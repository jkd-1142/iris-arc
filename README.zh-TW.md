<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

[![CI](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml/badge.svg)](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml) ![Rust](https://img.shields.io/badge/Rust-2.0.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

# 切換助手。 保留進度。

在同一個 Git 儲存庫中，讓 Claude Code、Codex 和 Antigravity 接續工作。Iris Arc 會在本機儲存進度，重新測試程式碼後再確認完成。

![Claude Code 預覽修改，Codex 接手後通過兩項測試](site/demo.gif)

*CLI 交接模擬*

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

## 在空白 Git 儲存庫中試用

此 JavaScript 範例需要 Node.js 24。請只在可信任的儲存庫中執行測試。

```sh
iris-arc code 'area(3,4) => 12; area(8,5) => 40' --id area --preview
iris-arc plan --id area
iris-arc resume --id area --apply
iris-arc report --id area
```

預覽會列出兩個預計建立的檔案。請先使用 `plan` 檢查，再執行 `--apply`。兩項測試都通過後，報告會顯示 `verified`。

![套用變更前後的 area 任務](site/area.svg)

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
| 21/21 | 6/6 | 5/5 | 0 |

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

## 繼續已取消的任務

一般的繼續指令會略過已取消的任務。先檢查計畫，再指定 ID 重新開啟。若結果是 preview，請先確認再使用 --apply。若狀態為 unresolved，請勿直接重送。

```powershell
iris-arc plan --id sq
iris-arc resume --id sq --retry-cancelled
```

## 診斷 Claude 掛鉤

掛鉤只處理 UserPromptSubmit 事件，cwd 必須位於已連線的儲存庫內，且提示只能包含繼續指令。其他輸入會被略過。以下 PowerShell 7 範例不會變更任務。設定 IRIS_ARC_HOOK_DEBUG=1 可在標準錯誤輸出查看略過原因，不會記錄提示內容。

```powershell
@{hook_event_name="UserPromptSubmit"; cwd=$PWD.Path; prompt="resume"} | ConvertTo-Json -Compress | iris-arc hook claude --diagnose
```

## 授權條款與致謝

[Apache License 2.0](LICENSE) · [聲明](NOTICE) · [第三方致謝](THIRD-PARTY.md)

## 作者

[JKD-1142](https://github.com/JKD-1142)
