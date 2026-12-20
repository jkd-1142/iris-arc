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

## 快速開始

需要 Git 和可信任的儲存庫。請先登入要使用的 AI 助手。無需 GitHub 帳號或 GitHub CLI。

**Windows x64** · 從開始功能表開啟 PowerShell

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Linux / macOS** · x64, ARM64 · curl

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

在專案中執行一次 `iris-arc connect`。在同一個儲存庫開啟另一個助手，輸入 `resume` 即可繼續已儲存的任務。

### 交給 AI 助手設定

```text
請依照 https://github.com/jkd-1142/iris-arc 上適用於我的作業系統的快速開始指南安裝 Iris Arc。
先檢查 Git 並閱讀安裝指令碼。
在此儲存庫執行 iris-arc connect 和 iris-arc doctor，列出變更的檔案及可用的助手。
請勿提交或推送。
```

## 工具

將 `login` 換成你的任務 ID。 將 `<goal>` 換成你的任務描述。

| 指令 | 功能 |
| --- | --- |
| `iris-arc doctor` | 檢查可用的助手 CLI |
| `iris-arc connect` | 連線目前的儲存庫 |
| `iris-arc code "<goal>" --id login --preview` | 預覽新任務 |
| `iris-arc status --id login` | 查看進度 |
| `iris-arc plan --id login` | 查看計畫 |
| `iris-arc via codex "resume" --id login` | 由 Codex 接手 |
| `iris-arc resume --id login --apply` | 套用已檢閱的變更 |
| `iris-arc wait --id login` | 等候背景任務 |
| `iris-arc report --id login` | 查看結果 |
| `iris-arc cancel --id login` | 要求取消 |
| `iris-arc resume --id login --retry-cancelled` | 重新開啟已取消的任務 |

## 運作方式

1. Iris Arc 將任務 ID 和目前步驟存入本機的 SQLite 資料庫。
2. 專案掛鉤或助手指示會處理 `resume`。若有多個任務，請選擇一個 ID。
3. 新助手會使用已儲存的進度與工作檔案。私人聊天記錄仍留在原助手。若狀態為 `unresolved`，請先檢查上一個工作階段。

## 效能

v2.0.1 執行檔大小為 **3.12–3.35 MiB**。在一台 Windows x64 電腦的小型儲存庫中執行 `iris-arc status --id <id>` 31 次，含程序啟動時間的中位數為 **423 毫秒**。此數據僅涵蓋本機查詢，AI 回應時間依服務提供者而異。


## 授權條款與致謝

[Apache License 2.0](LICENSE) · [聲明](NOTICE) · [第三方致謝](THIRD-PARTY.md)

## 作者

[JKD-1142](https://github.com/JKD-1142)
