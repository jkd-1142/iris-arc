<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

與一個助手討論，讓另一個助手寫程式。Iris Arc 是一款命令列工具，在同一個 Git 儲存庫中連結 Claude Code、Codex 和 Antigravity，直接沿用你現有的登入狀態。

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.1.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

[安裝](#快速開始) · [委派工作](#委派工作) · [切換助手](#額度用完時切換助手) · [指令](#指令) · [運作方式](#運作方式)

</div>

我喜歡用 vibe coding 做些自己需要或覺得有趣的東西。我訂閱了 Claude、ChatGPT 和 Antigravity，寫程式時常在 Claude Code、Codex 和 Antigravity 之間切換。最麻煩的是，每次額度用完，我都得複製對話，再向下一個助手解釋進度。

所以我寫了 **Iris Arc**，讓我換個助手就能從上次停下的地方繼續。現在，正在對話的助手還能把寫程式的工作交給另一個助手，再檢查結果。歡迎安裝試試，也跟我分享你的使用心得！

# 與一個助手討論，另一個助手寫程式。

![你在 Claude Code 中決定修改方式，Iris Arc 交給 Codex 撰寫，Antigravity 審查，結果再回到 Claude Code。](site/demo-zh-TW.gif)

<sub>依一次 75 秒的真實執行重現，使用小型測試儲存庫：Codex 完成修改，Antigravity 核准。對話內容經過精簡。</sub>

- **問題留在你的對話中。** 確定修改方式後，安裝的技能會指示目前的助手執行 `iris-arc delegate`。
- **由你決定分工。** 選擇誰統籌、誰寫程式、誰審查。也可以為單一工作指定助手，例如「交給 agy」。
- **無須另外登入。** Iris Arc 呼叫電腦上已登入的 CLI，不會要求輸入金鑰。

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

安裝程式接著會開啟 `iris-arc setup` 並詢問幾個問題。按 Enter 即採用預設值，確認前不會寫入任何內容。

| 問題 | 預設值 |
| --- | --- |
| 可以呼叫哪些助手？ | 所有找到的助手 |
| 由誰統籌？ | 目前開啟的助手 |
| 誰寫程式？ | 另一個助手（若有） |
| 誰審查？ | 第三個助手（若有） |
| 各助手有什麼權限？ | `workspace`：僅限此儲存庫 |
| 要在哪些應用程式安裝技能？ | 你允許的助手 |

完成後請重新啟動這些應用程式。再次執行 `iris-arc setup` 可變更選項，執行 `iris-arc setup --remove` 可移除。安裝時若要略過提問，請設定 `IRIS_ARC_NO_SETUP=1`。

### 交給 AI 助手設定

```text
請依照 https://github.com/jkd-1142/iris-arc 上適用於我的作業系統的快速開始指南安裝 Iris Arc。
先檢查 Git 並閱讀安裝指令碼。
啟用自動接手前請先詢問。尚未同意時，略過 connect，僅執行 iris-arc doctor。
若已同意，在此儲存庫執行 iris-arc connect --agent <名稱>，將 <名稱> 換成你自己的 CLI 名稱（claude、codex 或 agy）。接著執行 iris-arc doctor，列出變更的檔案和可用的助手。
請勿提交或推送。
```

## 委派工作

通常只要對助手說「修吧」。你也可以自行執行：

```sh
iris-arc delegate "Make slugify treat underscores like spaces. Add a test."
iris-arc delegate --to agy --prompt-file task.md
iris-arc delegate --continue ID "Also cover empty strings"
```

1. 負責寫程式的助手修改儲存庫，並執行其權限允許的測試。
2. 審查者只閱讀變更，不修改檔案。若發現問題，會送回同一個工作階段修正，預設總共最多兩輪。
3. 目前的助手收到簡短結果，檢查 diff 並重新執行測試。

若助手在修改檔案前就用完額度，Iris Arc 會改用另一個已允許的助手並告知你。若已有檔案變更，則會停止並保留變更供你檢查。Iris Arc 不會還原檔案，也會要求助手不要提交或推送，除非你的任務有此要求。

### 權限與額度

- 預設為 `workspace`。Codex 可在儲存庫中修改檔案並執行測試。Antigravity 不能執行指令，因此無法執行測試。Claude Code 可能無法執行部分測試。
- `full` 讓助手無需詢問即可在這台電腦執行任何指令，包括儲存庫以外。只有在你主動選擇時才會啟用：`iris-arc setup --access agy=full`。
- 每次呼叫都會使用該帳號的額度。委派可將工作移到另一個訂閱方案，但不保證總 token 數較少，因此小幅修改建議直接完成。
- 助手回報的測試結果僅為其自述，Iris Arc 會如此標示。

## 額度用完時切換助手

![Claude Code 建立登入表單，Codex 新增密碼重設功能，Antigravity 完成郵件範本。](site/handoff-zh-TW.svg)

若要交接已儲存的任務，請在專案中執行一次 `iris-arc connect`。接著在同一個儲存庫開啟另一個助手，輸入 **`resume`**。三個助手都能開始或接手任務。

<details>
<summary>手動模式與跨檔案修改</summary>

若只使用 CLI，新儲存庫可略過 `connect`。`iris-arc connect --manual` 會移除相符的 Iris Arc 掛鉤及接手指示。一般的 `connect` 會啟用自動接手。

請只在可信任的儲存庫使用。所有專案測試，包括最終驗證及 `recheck`，均在暫存副本執行。Node 的環境變數受到限制，Git 忽略的相依套件或資料可能缺失。測試仍能存取絕對路徑和網路服務。敏感專案請使用隔離環境及測試資料。

下例需要 Node.js 和已登入的 Antigravity CLI。`--include-source` 會傳送程式碼片段，可能消耗額度。套用前請先檢查計畫。

```sh
iris-arc code "Make deliveryTotal add the fee and bulkCost multiply price by quantity" --id shipping --host agy --adapter cli --scope cart.js,tax.js --test shipping.test.js --include-source --allow-host agy --preview
iris-arc plan --id shipping
iris-arc resume --id shipping --host agy --apply --include-source --allow-host agy
```

使用 AI CLI 時，以 `--scope` 取代 `--file`，最多指定 8 個檔案和 16 處替換。每個檔案須小於 2,000,000 位元組。大型檔案會根據目標中的函式名稱選取片段。試跑失敗會保留原檔。將第一行的 `code "…" --id shipping` 改為 `resume --id shipping` 並重新授權即可請求新提案。若為 `unresolved`，請先確認前一次工作階段。

</details>

## Iris Arc 如何精簡上下文

兩項內建規則會自動生效，無需安裝外掛或重複提示。僅在已啟用自動接手的儲存庫中執行 `iris-arc connect` 以更新專案指示。 若更新專案指示後，已驗證的程式開發任務變為 `stale`，請將 `login` 換成任務 ID，再執行 `iris-arc recheck --id login` 重新驗證。

- **[Caveman](https://github.com/juliusbrussee/caveman)** — 只保留下一步需要的資訊。`status` 為每個任務輸出最多 2,000 個字元，包含狀態和可用的測試統計。加上 `--full` 即可查看歷程與細節。
- **[Ponytail](https://github.com/dietrichgebert/ponytail)** — 先查找現有程式碼和測試，優先重用現有函式，用最小的變更解決根本問題，避免不必要的相依套件。

Iris Arc 借用並調整了這兩個技能的指引，用於修改與審查程式碼。Iris Arc 未打包完整的原始外掛，也不會壓縮私人對話。

## 指令

將 `login` 換成你的任務 ID。 將 `<goal>` 換成你的任務描述。

| 指令 | 功能 |
| --- | --- |
| `iris-arc doctor` | 檢查可用的助手 CLI |
| `iris-arc setup` | 選擇可呼叫的助手、角色、權限與技能 |
| `iris-arc delegate "<task>"` | 將工作交給設定的工作者並審查 |
| `iris-arc jobs` / `job ID` | 列出委派工作或查看單一工作詳情 |
| `iris-arc wait --id ID` / `cancel --id ID` | 等候或停止委派工作 |
| `iris-arc delegate --continue ID "<後續要求>"` | 延續同一個工作者工作階段 |
| `iris-arc connect --manual` | 切換至手動模式 |
| `iris-arc connect` | 連線目前的儲存庫 |
| `iris-arc code "<goal>" --id login --preview` | 預覽新任務 |
| `iris-arc status --id login` | 查看進度 |
| `iris-arc status --id login --full` | 查看任務詳情與歷程 |
| `iris-arc skills list` | 列出內建與已安裝的技能 |
| `iris-arc skills inspect caveman` | 查看精簡上下文規則 |
| `iris-arc skills inspect ponytail` | 查看精簡程式碼規則 |
| `iris-arc plan --id login` | 查看計畫 |
| `iris-arc roles` | 查看角色分配 |
| `iris-arc roles say "agy lead" --save` | 指定 Antigravity 統籌專案 |
| `iris-arc resume --host claude --id login` | 透過 Claude Code 接手指定任務 |
| `iris-arc resume --id login --apply` | 套用已檢閱的變更 |
| `iris-arc wait --id login` | 等候背景任務 |
| `iris-arc report --id login` | 查看結果與各助手的 token 用量 |
| `iris-arc cancel --id login` | 要求取消 |
| `iris-arc resume --id login --retry-cancelled` | 重新開啟已取消的任務 |
| `iris-arc resume --id login --retry-unresolved` | 確認前一次工作階段後，清除未決的 CLI 呼叫狀態 |

## 運作方式

**誰負責統籌？** 連線或開始任務時，Iris Arc 會記住首先辨識出的助手。例如，`iris-arc connect --agent codex` 表示目前使用 Codex，同時連線三個助手。若在第一個任務開始時仍無法辨識助手，系統會從找到的 CLI 隨機選擇一次。若沒有可用的 CLI，則維持本機模式。

切換執行任務的助手不會改變專案統籌者。執行 `iris-arc roles say "agy lead" --save` 即可重新指定。可使用 `claude`、`codex` 或 `agy`。個別任務的角色設定優先。

1. 使用 `iris-arc code` 或 `iris-arc run` 開始任務。Iris Arc 將任務 ID 和目前步驟存入本機的 SQLite 資料庫。
2. 專案掛鉤或助手指示會處理 `resume`。若有多個任務，請選擇一個 ID。
3. 新助手會使用已儲存的進度與工作檔案。私人聊天記錄仍留在原助手。若狀態為 `unresolved`，請先檢查上一個工作階段。

## 效能

v2.0.3 執行檔大小為 **3.14–3.37 MiB**。同一個通過兩項測試的 Windows 任務，`status` 從 v2.0.2 的 2,263 個字元縮短為 **193 個字元**。`status --full` 則輸出 1,030 個字元。這是重新連線前的 JSON 長度，並非計費的 token 數。

Token 用量來自服務提供者的回應。缺少資料時會顯示 `unknown`。較短的狀態報告不代表費用一定會降低。

## 授權條款與致謝

Iris Arc 借用並調整了以下兩個採用 MIT 授權的技能

- [Caveman](https://github.com/JuliusBrussee/caveman/blob/8b0c1d3699b8d83e87fe4605b378da20c41555e0/skills/caveman/SKILL.md) © 2026 Julius Brussee — 精簡上下文與報告
- [Ponytail](https://github.com/DietrichGebert/ponytail/blob/356918eba965ee1eac64bd3a7f0dd02108350de5/skills/ponytail/SKILL.md) © 2026 DietrichGebert — 重用現有程式碼並縮小修改範圍

[原始著作權聲明與 MIT 授權條款](NOTICE) · [Apache License 2.0](LICENSE) · [第三方致謝](THIRD-PARTY.md)

## 作者

[JKD-1142](https://github.com/JKD-1142)
