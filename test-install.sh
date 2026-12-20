#!/bin/sh
# Exercise the installer without changing the account or fetching a release.
set -eu
bin="$PWD/target/release/iris-arc"
test -x "$bin"
home=$(mktemp -d)
export HOME="$home"
export SHELL=/bin/bash
case "$(uname -s)" in Linux) platform=linux;; Darwin) platform=macos;; *) exit 1;; esac
case "$(uname -m)" in x86_64) cpu=x64;; arm64|aarch64) cpu=arm64;; *) exit 1;; esac
url="https://github.com/jkd-1142/iris-arc/releases/download/v2.0.1/iris-arc-$platform-$cpu"
if command -v sha256sum >/dev/null; then digest=$(sha256sum < "$bin"); else digest=$(shasum -a 256 < "$bin"); fi
curl() {
  while [ "$#" -gt 0 ]; do
    case "$1" in
      "$url.sha256") printf '%s\n' "${digest%% *}"; return;;
      "$url") test "$2" = "-o" && cp "$bin" "$3"; return;;
    esac
    shift
  done
  return 1
}
( . ./site/install.sh )
( . ./site/install.sh )
digest=bad
if ( . ./site/install.sh ); then exit 2; fi
cmp "$bin" "$HOME/.local/bin/iris-arc"
"$HOME/.local/bin/iris-arc" --version
