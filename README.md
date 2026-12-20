<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

Iris Arc is a command-line tool that lets Claude Code, Codex and Antigravity pick up the same coding task in a Git repository.

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

![Rust](https://img.shields.io/badge/Rust-2.0.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

I built Iris Arc to avoid rewriting the same brief every time an agent hit a usage limit. It started as a Node.js prototype. The current Rust CLI saves task progress in a local SQLite database and uses project hooks and instructions to resume work.

# Claude hit its limit? Pick up in Codex.

Open Codex in the same connected repository and type **`resume`**. Iris Arc reads the saved task so Codex can continue without a recap.

![Claude Code reaches its limit while building a login form. Type resume in Codex to continue with password reset.](site/handoff-en.svg)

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

Run `iris-arc connect` once in the project. Open another agent in the same repository and type `resume` to continue a saved task.

### Let your agent set it up

```text
Install Iris Arc from https://github.com/jkd-1142/iris-arc using the Quick start for my OS.
Check Git and inspect the installer first.
In this repository run iris-arc connect and iris-arc doctor.
Tell me which files changed and which agents are available.
Do not commit or push.
```

## Tools

Replace `login` with your task ID. Use your own task description in place of `<goal>`.

| Command | What it does |
| --- | --- |
| `iris-arc doctor` | Check available agent CLIs |
| `iris-arc connect` | Connect this repository |
| `iris-arc code "<goal>" --id login --preview` | Preview a new task |
| `iris-arc status --id login` | Check progress |
| `iris-arc plan --id login` | Inspect the plan |
| `iris-arc via codex "resume" --id login` | Resume with Codex |
| `iris-arc resume --id login --apply` | Apply a reviewed preview |
| `iris-arc wait --id login` | Wait for a background task |
| `iris-arc report --id login` | Show the outcome |
| `iris-arc cancel --id login` | Request cancellation |
| `iris-arc resume --id login --retry-cancelled` | Reopen a cancelled task |

## How it works

1. Iris Arc records the task ID and current step in SQLite on your machine.
2. A project hook or agent instruction handles `resume`. If several tasks are open, select one by ID.
3. The next agent uses the saved task and working files. Private chat history stays with the original agent. If a request is `unresolved`, check the previous session before retrying.

## Performance

The v2.0.1 binaries range from **3.12 to 3.35 MiB**. On one Windows x64 machine, `iris-arc status --id <id>` took **423 ms** at the median of 31 runs in a small repository, including process startup. This measures local lookup only. AI response time varies by provider.


## License and credits

[Apache License 2.0](LICENSE) · [Notice](NOTICE) · [Third-party credits](THIRD-PARTY.md)

## Author

[JKD-1142](https://github.com/JKD-1142)
