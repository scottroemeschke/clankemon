#!/usr/bin/env bash
# Says for which systems the program has to be built again. It reads the names of the changed files, one per line:
#   git diff --name-only HEAD^1 HEAD | scripts/what-changed.sh
# checks.yml asks it with each pull request, because Macs are few at GitHub.
set -euo pipefail
files=$(cat)
desktop='crates/clankemon-desktop/src'
program='^(crates/|mods/|Cargo\.toml$|Cargo\.lock$|rust-toolchain\.toml$)'
# $1: the system. $2: the files that only the others have. $3: what else belongs to it.
says() {
  # Not -q after the pipe: it stops at the first line, and with many files, the grep before it then fails.
  if grep -E "$program" <<< "$files" | grep -vE "^$desktop/($2)\.rs$" > /dev/null || grep -qE "^($3)$" <<< "$files"; then
    echo "$1=true"
  else
    echo "$1=false"
  fi
}
says linux 'mac|autostart_mac|windows|start_menu' 'scripts/linux-install\.sh|\.github/workflows/linux\.yml'
says windows 'mac|autostart_mac|linux|autostart_linux|linux_[a-z0-9]+' '\.github/workflows/windows\.yml'
says mac 'linux|autostart_linux|linux_[a-z0-9]+|windows|start_menu' 'scripts/mac-app\.sh|\.github/workflows/mac\.yml'
