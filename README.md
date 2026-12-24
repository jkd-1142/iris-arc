<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Talk to one coding agent and let another write the code. Iris Arc is a command-line tool that connects Claude Code, Codex and Antigravity in one Git repository, using the logins you already have.

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.1.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

[Install](#quick-start) · [Delegate](#delegate) · [Switch agents](#switch-agents-when-one-hits-its-limit) · [Commands](#commands) · [How it works](#how-it-works)

</div>

I love vibe coding things I need and little projects that just sound fun. I have subscriptions to Claude, ChatGPT and Antigravity, so I often switch between their coding agents. Every time I hit a limit, I had to copy notes between chats and explain what I’d already done.

I built **Iris Arc** so I could pick up where I left off. Now the agent I’m talking to can also hand the coding to another one and check what comes back. Give it a try and let me know how it goes!

# Discuss in one agent. Another writes the code.

![You agree on a fix in Claude Code. Iris Arc sends it to Codex, Antigravity reviews the change, and the result returns to Claude Code.](site/demo-en.gif)

<sub>Recreated from a real 75-second run in a small test repository: Codex wrote the change and Antigravity approved it. The chat is shortened.</sub>

- **Questions stay in your chat.** Once you agree on a change, the installed skill tells your agent to run `iris-arc delegate`.
- **You choose the team.** Pick who leads, who writes the code and who reviews. Name an agent, such as “have agy do it”, to override that for one task.
- **No extra login.** Iris Arc calls the CLIs already signed in on your computer. It never asks for a key.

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

The installer then opens `iris-arc setup` and asks a few questions. Press Enter to accept a default. Nothing is written until you confirm.

| Question | Default |
| --- | --- |
| Which agents may be called? | All agents found |
| Who leads? | The agent you have open |
| Who writes the code? | A different agent, if there is one |
| Who reviews? | A third agent, if there is one |
| How much access does each one get? | `workspace`: this repository only |
| Which apps get the skill? | The agents you allowed |

Restart those apps afterwards. Run `iris-arc setup` again to change an answer, or `iris-arc setup --remove` to undo it. Set `IRIS_ARC_NO_SETUP=1` to skip the questions during installation.

### Let your agent set it up

```text
Install Iris Arc from https://github.com/jkd-1142/iris-arc using the Quick start for my OS.
Check Git and inspect the installer first.
Ask before enabling automatic resume. If I have not opted in, skip connect and run only iris-arc doctor.
If approved, run iris-arc connect --agent <name> in this repo, replacing <name> with your own CLI name (claude, codex or agy). Then run iris-arc doctor.
Tell me which files changed and which agents are available.
Do not commit or push.
```

## Delegate

You normally just say “fix it” in your agent. You can also run it yourself:

```sh
iris-arc delegate "Make slugify treat underscores like spaces. Add a test."
iris-arc delegate --to agy --prompt-file task.md
iris-arc delegate --continue ID "Also cover empty strings"
```

1. The worker edits the repository and runs the tests it can.
2. The reviewer reads the change without editing. If it finds problems, they go back to the same worker session, for up to two rounds in total by default.
3. Your agent gets a short result, checks the diff and reruns the tests.

If the worker hits its limit before changing anything, Iris Arc tries another allowed agent and tells you. If files were already changed, it stops and leaves them for you to check. It never reverts files, and it tells workers not to commit or push unless your task asks for it.

### Access and quota

- `workspace` is the default. Codex can edit and run tests in the repository. Antigravity cannot run commands, so it cannot run tests, and Claude Code may be unable to run some tests.
- `full` lets an agent run any command on this computer without asking, including outside the repository. It is only on if you choose it: `iris-arc setup --access agy=full`.
- Every call uses that account’s quota. Delegating moves work to another subscription. It does not promise fewer tokens overall, so tiny edits are better done directly.
- A worker’s test results are its own claim. Iris Arc labels them that way.

## Switch agents when one hits its limit

![Claude Code builds the login form, Codex adds password reset and Antigravity finishes the email template.](site/handoff-en.svg)

To hand over a saved task, run `iris-arc connect` once in the project. Then open another agent in the same repository and type **`resume`**. Any of the three can start or continue.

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

## How Iris Arc keeps context small

Two built-in rules apply automatically. No plugin installation or extra prompt is needed. Only for repositories using automatic handoff, run `iris-arc connect` again in each existing repository to refresh the project instructions. If the updated instructions make a verified coding task `stale`, run `iris-arc recheck --id login` with your own task ID to verify it again.

- **[Caveman](https://github.com/juliusbrussee/caveman)** — Keep only the context needed for the next step. `status` returns up to 2,000 characters per task, including its state and available test counts. Use `--full` for history and details.
- **[Ponytail](https://github.com/dietrichgebert/ponytail)** — Look for existing code and tests before editing. Reuse helpers, fix the cause with a small change and avoid unnecessary dependencies.

Iris Arc borrows and adapts guidance from both skills for editing and reviewing code. It does not bundle their full plugins or compress private chats.

## Commands

Replace `login` with your task ID. Use your own task description in place of `<goal>`.

| Command | What it does |
| --- | --- |
| `iris-arc doctor` | Check available agent CLIs |
| `iris-arc setup` | Choose who may be called, roles, access and skills |
| `iris-arc delegate "<task>"` | Send a task to the configured worker and review it |
| `iris-arc jobs` / `job ID` | List delegated jobs or show one in full |
| `iris-arc wait --id ID` / `cancel --id ID` | Wait for or stop a delegated job |
| `iris-arc delegate --continue ID "<follow-up>"` | Continue the same worker session |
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
