<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Iris Arc is a command-line tool that lets Claude Code, Codex and Antigravity pick up the same coding task in a Git repository.

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.0.4-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

I love vibe coding things I need and little projects that just sound fun. I have subscriptions to Claude, ChatGPT and Antigravity, so I often switch between their coding agents. Every time I hit a limit, I had to copy notes between chats and explain what I’d already done.

I built **Iris Arc** so I could pick up where I left off. Give it a try and let me know how it goes!

# Agent hit its limit? Pick up in Codex.

Or switch to Claude Code or Antigravity. Open the same connected repository and type **`resume`**. Any of the three can start or continue a saved task.

![Claude Code builds the login form, Codex adds password reset and Antigravity finishes the email template.](site/handoff-en.svg)

## How Iris Arc keeps context small

Two built-in rules apply automatically. No plugin installation or extra prompt is needed. Only for repositories using automatic handoff, run `iris-arc connect` again in each existing repository to refresh the project instructions. If the updated instructions make a verified coding task `stale`, run `iris-arc recheck --id login` with your own task ID to verify it again.

- **[Caveman](https://github.com/juliusbrussee/caveman)** — Keep only the context needed for the next step. `status` returns up to 2,000 characters per task, including its state and available test counts. Use `--full` for history and details.
- **[Ponytail](https://github.com/dietrichgebert/ponytail)** — Look for existing code and tests before editing. Reuse helpers, fix the cause with a small change and avoid unnecessary dependencies.

Iris Arc borrows and adapts guidance from both skills for editing and reviewing code. It does not bundle their full plugins or compress private chats.

## Quick start

Git and a trusted repository. Sign in to the agents you want to use. No GitHub login or GitHub CLI required.

**Windows x64** · Open PowerShell from Start

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Linux / macOS** · x64, ARM64 · curl

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

For manual use, skip this step. To enable automatic handoff, run `iris-arc connect` once in the project. Open another agent in the same repository and type `resume` to continue a saved task.

### Let your agent set it up

```text
Install Iris Arc from https://github.com/jkd-1142/iris-arc using the Quick start for my OS.
Check Git and inspect the installer first.
Ask before enabling automatic resume. If I have not opted in, skip connect and run only iris-arc doctor.
If approved, run iris-arc connect --agent <name> in this repo, replacing <name> with your own CLI name (claude, codex or agy). Then run iris-arc doctor.
Tell me which files changed and which agents are available.
Do not commit or push.
```

<details>
<summary>Manual mode and multi-file changes</summary>

For explicit CLI control, skip `connect` in a new repository. `iris-arc connect --manual` removes matching Iris Arc hooks and managed resume instructions. Plain `connect` enables automatic handoff.

Use only trusted repositories. Iris Arc runs project tests in temporary copies, including the final check and `recheck`. Node runs with a restricted environment. Ignored dependencies and local data may be missing. Tests can still access absolute paths and network services. Use disposable data and an isolated machine for risky projects.

Example with Node.js tests and a signed-in Antigravity CLI. `--include-source` sends excerpts to the selected provider and calls can consume quota. Review the plan before applying.

```sh
iris-arc code "Make deliveryTotal add the fee and bulkCost multiply price by quantity" --id shipping --host agy --adapter cli --scope cart.js,tax.js --test shipping.test.js --include-source --allow-host agy --preview
iris-arc plan --id shipping
iris-arc resume --id shipping --host agy --apply --include-source --allow-host agy
```

For CLI-generated edits, list up to eight exact file paths with `--scope` instead of `--file`. Up to 16 replacements are allowed. Large files use excerpts around identifiers in the goal. Each source file must be under 2,000,000 bytes. A failed trial leaves the originals unchanged. To request a new proposal, rerun the first command with `resume --id shipping` in place of `code "…" --id shipping` and repeat the needed permissions. `unresolved` requires checking the previous session first.

</details>

## Tools

Replace `login` with your task ID. Use your own task description in place of `<goal>`.

| Command | What it does |
| --- | --- |
| `iris-arc doctor` | Check available agent CLIs |
| `iris-arc connect --manual` | Use manual mode without automatic resume |
| `iris-arc connect` | Connect this repository |
| `iris-arc code "<goal>" --id login --preview` | Preview a new task |
| `iris-arc status --id login` | Check progress |
| `iris-arc status --id login --full` | Show the detailed task record |
| `iris-arc skills list` | List built-in and installed skills |
| `iris-arc skills inspect caveman` | Read the context rule |
| `iris-arc skills inspect ponytail` | Read the coding rule |
| `iris-arc plan --id login` | Inspect the plan |
| `iris-arc roles` | Show assigned roles |
| `iris-arc roles say "agy lead" --save` | Set Antigravity as project lead |
| `iris-arc resume --host claude --id login` | Resume a specific task as Claude Code |
| `iris-arc resume --id login --apply` | Apply a reviewed preview |
| `iris-arc wait --id login` | Wait for a background task |
| `iris-arc report --id login` | Show results and token usage by agent |
| `iris-arc cancel --id login` | Request cancellation |
| `iris-arc resume --id login --retry-cancelled` | Reopen a cancelled task |
| `iris-arc resume --id login --retry-unresolved` | Clear an unresolved CLI call after checking the previous session |

## How it works

**Who leads?** The first agent identified during setup or the first task becomes the project lead. For example, `iris-arc connect --agent codex` identifies Codex while connecting all three agents. If the first task has no identifiable host, Iris Arc picks once at random from the CLIs it finds. With none available, it stays local.

Switching agents changes who works on the task. To change the project lead, run `iris-arc roles say "agy lead" --save`. Use `claude`, `codex` or `agy`. Explicit task roles take priority.

1. Start a task with `iris-arc code` or `iris-arc run`. Iris Arc records the task ID and current step in SQLite on your machine.
2. A project hook or agent instruction handles `resume`. If several tasks are open, select one by ID.
3. The next agent uses the saved task and working files. Private chat history stays with the original agent. If a request is `unresolved`, check the previous session before retrying.

## Performance

The v2.0.3 binaries are **3.14–3.37 MiB**. For one verified Windows task with two tests, `status` returned **193 characters**, compared with 2,263 in v2.0.2. `status --full` returned 1,030. This comparison measures JSON length before reconnecting, not billed tokens.

Token counts come from provider responses. Missing counts appear as `unknown`. Shorter status output does not guarantee a lower bill.


## License and credits

Iris Arc adapts two MIT-licensed skills

- [Caveman](https://github.com/JuliusBrussee/caveman/blob/8b0c1d3699b8d83e87fe4605b378da20c41555e0/skills/caveman/SKILL.md) © 2026 Julius Brussee — for concise context and reports
- [Ponytail](https://github.com/DietrichGebert/ponytail/blob/356918eba965ee1eac64bd3a7f0dd02108350de5/skills/ponytail/SKILL.md) © 2026 DietrichGebert — for minimal changes and code reuse

[Original copyright notices and MIT terms](NOTICE) · [Apache License 2.0](LICENSE) · [Third-party credits](THIRD-PARTY.md)

## Author

[JKD-1142](https://github.com/JKD-1142)
