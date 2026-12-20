#!/bin/sh
set -eu
base=https://github.com/jkd-1142/iris-arc/releases/download/v2.0.0
command -v git >/dev/null || { echo 'Git required' >&2; exit 1; }
case "$(uname -s)" in Linux) os=linux;; Darwin) os=macos;; *) exit 1;; esac
case "$(uname -m)" in x86_64) arch=x64;; arm64|aarch64) arch=arm64;; *) exit 1;; esac
name=iris-arc-$os-$arch
dir="$HOME/.local/bin"
mkdir -p "$dir"
tmp=$(mktemp "$dir/.iris-arc.XXXXXXXX")
trap 'rm -f "$tmp"' EXIT
fetch() { curl -q -fsSL --proto '=https' --proto-redir '=https' "$@"; }
if expected=$(fetch "$base/$name.sha256" 2>/dev/null); then
  fetch "$base/$name" -o "$tmp"
else
  expected=$(gh release download v2.0.0 -R jkd-1142/iris-arc -p "$name.sha256" -O -)
  gh release download v2.0.0 -R jkd-1142/iris-arc -p "$name" -O - > "$tmp"
fi
if command -v sha256sum >/dev/null; then actual=$(sha256sum < "$tmp"); else actual=$(shasum -a 256 < "$tmp"); fi
[ "${actual%% *}" = "$expected" ] || { echo 'Checksum mismatch' >&2; exit 1; }
chmod 755 "$tmp"
[ "$("$tmp" --version)" = 'iris-arc 2.0.0' ] || exit 1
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
