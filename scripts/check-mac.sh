#!/usr/bin/env bash
# Checks from Linux whether everything still compiles for a Mac: scripts/check-mac.sh [clippy or check] [options for cargo]
# It needs `rustup target add aarch64-apple-darwin`. CARGO says which cargo to use.
#
# Nothing of this can run. There's no compiler for Apple's C and none for its graphics here, so the parts that need them
# get empty files. Rust doesn't look into them until it links, and that never happens.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo=${CARGO:-cargo}
what=${1:-clippy}
[ $# -eq 0 ] || shift
[ $# -gt 0 ] || set -- --workspace --all-targets
[ "$what" != clippy ] || set -- "$@" -- -D warnings

tools="${XDG_CACHE_HOME:-$HOME/.cache}/clankemon/mac/empty-tools"
mkdir -p "$tools"
cat > "$tools/cc" <<'CC'
#!/bin/sh
# Pretends to compile: makes an empty file.
while [ $# -gt 0 ]; do [ "$1" != -o ] || : > "$2"; shift; done
CC
cat > "$tools/ar" <<'AR'
#!/bin/sh
for file; do case $file in *.a) : > "$file" ;; esac; done
AR
chmod +x "$tools/cc" "$tools/ar"
export CC_aarch64_apple_darwin="$tools/cc" CXX_aarch64_apple_darwin="$tools/cc" AR_aarch64_apple_darwin="$tools/ar"

log="$tools/last.log"
run() { "$cargo" "$what" --target aarch64-apple-darwin "$@" 2>&1 | tee "$log"; }
if ! run "$@"; then
  # GPUI makes this file on a Mac only. The error says where it should be.
  missing=$(sed -n "s/.*couldn't read \`\(.*stitched_shaders\.metal\)\`.*/\1/p" "$log" | head -n 1)
  [ -n "$missing" ] || exit 1
  : > "$missing"
  run "$@"
fi
