#!/bin/bash
# Builds Clankemon on your Mac and puts it into ~/Applications. Run it again after `git pull` to update it.
#   scripts/mac-app.sh             build it, install it, and open it
#   scripts/mac-app.sh --no-open   the same, but don't open it
#   scripts/mac-app.sh --remove    disconnect your agents, and take it away. Your clankemon stay
#   scripts/mac-app.sh --pack DIR  only build it, and make the file for downloading in DIR
#
# With a certificate of your own, such as the free one from Xcode, macOS doesn't ask for your password after an update:
#   SIGN_WITH="Apple Development: you@example.com" scripts/mac-app.sh
# This has to work with the Bash of macOS, which is version 3.2.
set -euo pipefail
cd "$(dirname "$0")/.."

name=Clankemon
id=com.clankemon.desktop
app="$HOME/Applications/$name.app"
# The program itself, and not the hook next to it.
running="^$app/Contents/MacOS/clankemon( |\$)"
oldest_mac=13
needs_gb=5

say() { printf '%s\n' "$@"; }
stop() { { echo; say "$@"; } >&2; exit 1; }

# Ends the one that runs from this place, and says if there was one. It saves after everything that happens, so nothing
# gets lost.
quit() {
  pgrep -f "$running" > /dev/null || return 1
  pkill -f "$running" || true
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    pgrep -f "$running" > /dev/null || return 0
    sleep 0.3
  done
  stop "Clankemon doesn't quit. Quit it from its menu, then run this again."
}

remove() {
  [ -d "$app" ] || stop "There's no Clankemon in ~/Applications."
  quit || true
  # Your agents would call a program that isn't there anymore, so this comes first.
  "$app/Contents/MacOS/clankemon" --leave ||
    stop "One of your agents couldn't be disconnected, so Clankemon is still there." \
      "Open it and disconnect them under Settings, Agents. Then run this again."
  rm -rf "$app"
  say "Clankemon is gone, and your agents are disconnected." \
    "Your clankemon are still in ~/.clankemon. Delete that folder if you don't want them anymore."
}

check_mac() {
  [ "$(uname -s)" = Darwin ] || stop "This script is only for a Mac."
  [ "$(id -u)" != 0 ] || stop "Run it without sudo. It only installs Clankemon for you."
  local version
  version=$(sw_vers -productVersion)
  [ "${version%%.*}" -ge "$oldest_mac" ] ||
    stop "Clankemon needs macOS $oldest_mac or newer, and this is macOS $version."
}

check_tools() {
  # Without them, a window opens that offers them. Ours says what to do afterwards.
  if ! xcode-select -p > /dev/null 2>&1 || ! xcrun --find clang > /dev/null 2>&1; then
    stop "Apple's command line tools are missing. Get them with this, and click Install:" \
      "    xcode-select --install" "When they're there, run this script again."
  fi
}

check_rust() {
  # A terminal that was open before Rust was installed doesn't find it.
  command -v cargo > /dev/null || export PATH="$HOME/.cargo/bin:$PATH"
  command -v cargo > /dev/null ||
    stop "Rust is missing. Get it with this, and take what it suggests:" \
      "    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" "Then run this script again."
  local needed found
  needed=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
  # In this folder, rustup takes the version that we need, and gets it first if it isn't there.
  found=$(rustc --version 2> /dev/null | awk '{ print $2 }') || true
  if [ -z "$found" ] && command -v rustup > /dev/null; then
    rustup toolchain install
    found=$(rustc --version | awk '{ print $2 }')
  fi
  [ -n "$found" ] || stop "Rust is there, but it doesn't start. This says why:" "    rustc --version"
  is_at_least "$found" "$needed" ||
    stop "Your Rust is version $found, and Clankemon needs $needed. Update it with this:" \
      "    rustup update" "If you got Rust from Homebrew, it's: brew upgrade rust"
}

# Whether version $1 isn't older than $2.
is_at_least() {
  awk -v found="$1" -v needed="$2" 'BEGIN {
    split(found, f, "[.-]"); split(needed, n, "[.-]")
    for (i = 1; i <= 3; i++) if (f[i] + 0 != n[i] + 0) exit f[i] + 0 < n[i] + 0
    exit 0
  }'
}

check_room() {
  # The next time, most of it is already there.
  [ ! -d target/release ] || return 0
  local free
  free=$(df -k . | awk 'NR == 2 { print int($4 / 1048576) }')
  [ "$free" -ge "$needs_gb" ] ||
    stop "Building needs about $needs_gb GB, and only $free GB are free. Make some room, then run this again."
}

# Makes the whole program in another place first. So if something goes wrong, the old one is still there.
make_app() {
  local new="$1" version
  version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
  rm -rf "$new"
  mkdir -p "$new/Contents/MacOS" "$new/Contents/Resources"
  cp target/release/clankemon target/release/clankemon-hook "$new/Contents/MacOS/"
  cp crates/clankemon/icon/icon.icns "$new/Contents/Resources/"
  [ -z "${2:-}" ] || cp "$2" "$new/Contents/Resources/"
  sed "s/VERSION/$version/" installer/Info.plist > "$new/Contents/Info.plist"
  # `-` is no certificate. A Mac with Apple's chip starts nothing without at least that.
  codesign --force --sign "${SIGN_WITH:--}" --identifier "$id.hook" "$new/Contents/MacOS/clankemon-hook"
  codesign --force --sign "${SIGN_WITH:--}" "$new"
  codesign --verify --strict "$new"
}

build() {
  check_mac
  check_tools
  check_rust
  check_room
  say "Building Clankemon. The first time, that takes about 10 minutes."
  # You may have another folder in your own settings, and then this wouldn't find the programs.
  MACOSX_DEPLOYMENT_TARGET=$oldest_mac.0 \
    cargo build --locked --release --target-dir target -p clankemon -p clankemon-hook
}

# The whole program as a .zip. Its name says the version and the processor.
pack() {
  local out="$1" version file licenses=target/THIRD-PARTY-LICENSES.txt
  build
  cargo run --quiet --locked --target-dir target -p clankemon-tools -- licenses mac "$licenses"
  make_app "target/$name.app" "$licenses"
  version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
  file="$out/$name-$version-mac-$(uname -m).zip"
  mkdir -p "$out"
  # Only this one keeps what a program on a Mac needs.
  ditto -c -k --keepParent "target/$name.app" "$file"
  rm -rf "target/$name.app"
  say "It's in $file"
}

install() {
  build
  make_app "target/$name.app"
  local was_there=
  [ ! -d "$app" ] || was_there=1
  quit && opens=1 || true
  mkdir -p "$HOME/Applications"
  rm -rf "$app"
  mv "target/$name.app" "$app"
  if [ -n "$was_there" ]; then say "Clankemon is updated."; else say "Clankemon is in ~/Applications."; fi
  [ -z "$opens" ] || open "$app"
}

opens=1
case "${1:-}" in
  "") install ;;
  --no-open) opens= && install ;;
  --remove) check_mac && remove ;;
  --pack) pack "${2:?a folder for the file}" ;;
  *) stop "I only know --no-open, --remove and --pack." ;;
esac
