<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

[Tiếng Việt](README.md) · [English](README.en.md) · [繁體中文](README.zh-TW.md)

[![CI](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml/badge.svg)](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml) ![Rust](https://img.shields.io/badge/Rust-2.0.0-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc)

</div>

# Switch agents. Keep progress.

Continue work across Claude Code, Codex and Antigravity in one Git repository. Iris Arc saves the current step and checks the code before reporting success.

![Claude Code previews a change, Codex resumes and both tests pass](site/demo.gif)

*Simulated CLI handoff*

## Install from GitHub Releases

Requires Git. No GitHub account or GitHub CLI needed. The installer selects the architecture, verifies SHA-256 and installs for your account.

**Windows x64 · PowerShell**

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Ubuntu 24.04 / macOS 15 · x64 + ARM64**

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

[Inspect installers](site/install.ps1) · [Shell](site/install.sh) · [GitHub Releases](https://github.com/jkd-1142/iris-arc/releases)

## Try in an empty Git repo

Use Node.js 24 for this JavaScript example. Run tests only in trusted repositories.

```sh
iris-arc code 'area(3,4) => 12; area(8,5) => 40' --id area --preview
iris-arc plan --id area
iris-arc resume --id area --apply
iris-arc report --id area
```

## Connect once

```sh
iris-arc --version
iris-arc doctor
iris-arc connect
```

**resume** · Claude Code / Codex / Antigravity

SQLite keeps progress locally. Choose an ID when several tasks are open. Conflicting files stay untouched.

### Track and resume

```sh
iris-arc status
iris-arc resume --id area
iris-arc via claude "resume"
```

Only verified means complete. Rerun tests for stale results. For unresolved requests, check the previous session before resubmitting.

### Background tasks

Use --background to run a task, wait for results or cancel to request a stop.

```sh
iris-arc resume --id area --background
iris-arc wait --id area
```

## Tests

| Tests per platform | Live handoff directions | CI platforms | Always-on services |
|---|---|---|---|
| 19/19 | 6/6 | 5/5 | 0 |

Six live CLI handoffs used a local budget of one review per host. No account was deliberately exhausted.

Live AI calls may consume quota. Keep secrets out of prompts. Check hooks for local paths before committing.

```sh
cargo test --release --locked
```

## Disconnect

```sh
iris-arc hooks remove
iris-arc hosts remove
```

