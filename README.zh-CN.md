<div align="center">
<img src="site/arc.svg" alt="Iris Arc" width="100%">

[Tiếng Việt](README.md) · [English](README.en.md) · [简体中文](README.zh-CN.md)

[![CI](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml/badge.svg)](https://github.com/jkd-1142/iris-arc/actions/workflows/native.yml) ![Rust](https://img.shields.io/badge/Rust-2.0.0-f19665) ![SQLite](https://img.shields.io/badge/SQLite-local-6ed6bc)

</div>

# 切换助手。 保留进度。

在同一个 Git 仓库中，让 Claude Code、Codex 和 Antigravity 接续工作。Iris Arc 在本地保存进度，重新测试代码后再确认完成。

## 从 GitHub Releases 安装

需要 Git 和已登录且有权访问此私有仓库的 GitHub CLI。安装程序自动选择架构，校验 SHA-256 并安装到当前用户目录。请重新打开终端。

**Windows x64 · PowerShell**

```powershell
gh release download v2.0.0 -R jkd-1142/iris-arc -p install.ps1 -O - | Out-String | Invoke-Expression
```

**Ubuntu 24.04 / macOS 15 · x64 + ARM64**

```sh
gh release download v2.0.0 -R jkd-1142/iris-arc -p install.sh -O - | sh
```

[查看安装脚本](site/install.ps1) · [Shell](site/install.sh) · [GitHub Releases](https://github.com/jkd-1142/iris-arc/releases)

## 在空 Git 仓库中试用

此 JavaScript 示例需要 Node.js 24。只在可信的仓库中运行测试。

```sh
iris-arc code 'area(3,4) => 12; area(8,5) => 40' --id area --preview
iris-arc plan --id area
iris-arc resume --id area --apply
iris-arc report --id area
```

## 首次连接

```sh
iris-arc --version
iris-arc doctor
iris-arc connect
```

**继续** · Claude Code / Codex / Antigravity

SQLite 在本地保存进度。有多个任务时，请选择任务 ID。发生冲突时保留原文件。

### 跟踪与接管

```sh
iris-arc status
iris-arc resume --id area
iris-arc via claude "resume"
```

只有 verified 表示已完成。遇到 stale 时请重新测试。遇到 unresolved 时，请先检查上次会话，再决定是否重试。

### 后台任务

添加 --background 在后台运行，用 wait 等待结果或用 cancel 请求停止。

```sh
iris-arc resume --id area --background
iris-arc wait --id area
```

## 测试

| 每个平台的测试数 | 在线交接方向 | 持续集成平台 | 常驻服务 |
|---|---|---|---|
| 19/19 | 6/6 | 5/5 | 0 |

六个交接方向均使用真实 CLI，每个助手的本地评审预算为一次。测试没有刻意耗尽账户额度。

调用真实 AI 可能消耗额度。请勿在提示中输入密钥。提交前请检查钩子中的本地路径。

```sh
cargo test --release --locked
```

## 断开连接

```sh
iris-arc hooks remove
iris-arc hosts remove
```

