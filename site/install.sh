#!/bin/sh
set -eu
base=https://github.com/jkd-1142/iris-arc/releases/download/v2.1.1
command -v git >/dev/null || { echo 'Git required' >&2; exit 1; }
case "$(uname -s)" in Linux) os=linux;; Darwin) os=macos;; *) exit 1;; esac
case "$(uname -m)" in x86_64) arch=x64;; arm64|aarch64) arch=arm64;; *) exit 1;; esac
name=iris-arc-$os-$arch
dir="$HOME/.local/bin"
mkdir -p "$dir"
tmp=$(mktemp "$dir/.iris-arc.XXXXXXXX")
trap 'rm -f "$tmp"' EXIT
fetch() { curl -q -fsSL --proto '=https' --proto-redir '=https' "$@"; }
expected=$(fetch "$base/$name.sha256")
fetch "$base/$name" -o "$tmp"
if command -v sha256sum >/dev/null; then actual=$(sha256sum < "$tmp"); else actual=$(shasum -a 256 < "$tmp"); fi
[ "${actual%% *}" = "$expected" ] || { echo 'Checksum mismatch' >&2; exit 1; }
chmod 755 "$tmp"
[ "$("$tmp" --version)" = 'iris-arc 2.1.1' ] || exit 1
[ ! -d "$dir/iris-arc" ] || exit 1
mv -f "$tmp" "$dir/iris-arc"
"$dir/iris-arc" --version
case ":$PATH:" in
  *":$dir:"*) ;;
  *) case "${SHELL:-}" in
       */zsh) profile="$HOME/.zshrc";;
       */bash) profile="$HOME/.bashrc";;
       *) profile="$HOME/.profile";;
     esac
     line='export PATH="$HOME/.local/bin:$PATH"'
     grep -Fqx "$line" "$profile" 2>/dev/null || printf '\n%s\n' "$line" >> "$profile"
     echo 'Open a new terminal to use iris-arc.'
     ;;
esac
# Ask who may be called. A cancelled or failed setup keeps the installed program.
help=$("$dir/iris-arc" --help) || help=
case "${IRIS_ARC_NO_SETUP:-}:$help" in
  1:*) ;;
  *'iris-arc setup'*)
    later='Run "iris-arc setup" when you want to choose which AI CLIs it may call.'
    # With curl | sh, stdin is this script, so the questions are read from the terminal.
    if (exec </dev/tty) 2>/dev/null; then
      trap : INT
      "$dir/iris-arc" setup </dev/tty >/dev/null || echo "iris-arc is installed. $later"
      trap - INT
    else
      echo "No terminal for setup. $later"
    fi
    ;;
esac
