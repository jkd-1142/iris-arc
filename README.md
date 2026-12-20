<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

[English](README.md) · [Tiếng Việt](README.vi.md) · [繁體中文](README.zh-TW.md)

[![CI](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml/badge.svg)](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml) ![Rust](https://img.shields.io/badge/Rust-2.0.1-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc) [![Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-8b7cef)](LICENSE)

</div>

# Switch agents. Keep progress.

Continue work across Claude Code, Codex and Antigravity in one Git repository. Iris Arc saves the current step and checks the code before reporting success.

![Claude Code previews a change, Codex resumes and both tests pass](site/demo.gif)

*Simulated CLI handoff*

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

## Try in an empty Git repo

Use Node.js 24 for this JavaScript example. Run tests only in trusted repositories.

```sh
iris-arc code 'area(3,4) => 12; area(8,5) => 40' --id area --preview
iris-arc plan --id area
iris-arc resume --id area --apply
iris-arc report --id area
```

The preview lists two proposed files. Review them with `plan` before running `--apply`. The report shows `verified` when both tests pass.

![Area task before and after applying changes](site/area.svg)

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
| 21/21 | 6/6 | 5/5 | 0 |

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

## Resume a cancelled task

Normal resume skips cancelled tasks. Inspect the plan and explicitly reopen the ID. If the result is preview, review it before using --apply. Never resubmit an unresolved request blindly.

```powershell
iris-arc plan --id sq
iris-arc resume --id sq --retry-cancelled
```

## Diagnose Claude hooks

The hook expects UserPromptSubmit, a cwd inside the bound repository and a standalone resume phrase. Other inputs are ignored. Test in PowerShell 7 without changing tasks. Set IRIS_ARC_HOOK_DEBUG=1 for skip reasons on stderr without prompt contents.

```powershell
@{hook_event_name="UserPromptSubmit"; cwd=$PWD.Path; prompt="resume"} | ConvertTo-Json -Compress | iris-arc hook claude --diagnose
```

## License and credits

[Apache License 2.0](LICENSE) · [Notice](NOTICE) · [Third-party credits](THIRD-PARTY.md)

## Author

[JKD-1142](https://github.com/JKD-1142)
