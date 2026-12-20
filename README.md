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

## Install from GitHub Releases

Requires Git. No GitHub account or GitHub CLI needed. The installer selects the architecture, verifies SHA-256 and installs for your account.

On Windows install from PowerShell opened via Start. Packaged apps can redirect files to their own LocalCache. If a normal terminal cannot find the command, reinstall there and check Get-Command iris-arc. Reconnect if the hook path changed.

**Windows x64 · PowerShell**

```powershell
irm https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.ps1 | iex
```

**Ubuntu 24.04 / macOS 15 · x64 + ARM64**

```sh
curl -fsSL https://raw.githubusercontent.com/jkd-1142/iris-arc/main/site/install.sh | sh && export PATH="$HOME/.local/bin:$PATH"
```

[Inspect installers](site/install.ps1) · [Shell](site/install.sh) · [GitHub Releases](https://github.com/jkd-1142/iris-arc/releases)

## Connect once

Run this once in your Git repository. Iris Arc works with Claude Code, Codex and Antigravity.

```sh
iris-arc connect
```

SQLite keeps progress locally. Choose an ID when several tasks are open. Conflicting files stay untouched.

Live AI calls may consume quota. Keep secrets out of prompts. Check hooks for local paths before committing.

<details>
<summary>More CLI commands and troubleshooting</summary>

### Track and resume

```sh
iris-arc status
iris-arc resume --id login
iris-arc via claude "resume"
```

Only verified means complete. Rerun tests for stale results. For unresolved requests, check the previous session before resubmitting.

### Background tasks

Use --background to run a task, wait for results or cancel to request a stop.

```sh
iris-arc resume --id login --background
iris-arc wait --id login
```

## Disconnect

```sh
iris-arc hooks remove
iris-arc hosts remove
```

## Resume a cancelled task

Normal resume skips cancelled tasks. Inspect the plan and explicitly reopen the ID. If the result is preview, review it before using --apply. Never resubmit an unresolved request blindly.

```powershell
iris-arc plan --id sq
iris-arc resume --id sq --retry-cancelled
```

</details>

## License and credits

[Apache License 2.0](LICENSE) · [Notice](NOTICE) · [Third-party credits](THIRD-PARTY.md)

## Author

[JKD-1142](https://github.com/JKD-1142)
