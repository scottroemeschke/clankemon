#!/bin/bash
# Builds Clankemon on Linux and puts it into ~/.local, with its icon and its entry in the menu of programs.
# Run it again after `git pull` to update it.
#   scripts/linux-install.sh             build it, install it, and start it
#   scripts/linux-install.sh --no-open   the same, but don't start it
#   scripts/linux-install.sh --remove    disconnect your agents, and take it away. Your clankemon stay
#   scripts/linux-install.sh --pack DIR  only build it, and make the file for downloading in DIR
#
# In that file, this script is called install.sh and lies next to the finished programs. Then it builds nothing.
#
# It never asks for your password. If something is missing, it says what, and how to get it.
# For tests: CLANKEMON_PREFIX is another folder than ~/.local, CARGO another way to run cargo, and CARGO_TARGET_DIR the
# folder that it builds in.
set -euo pipefail
cd "$(dirname "$0")"
finished=
if [ -x ./clankemon ] && [ -x ./clankemon-hook ]; then finished=1; else cd ..; fi

name=Clankemon
prefix=${CLANKEMON_PREFIX:-$HOME/.local}
program="$prefix/bin/clankemon"
hook="$prefix/bin/clankemon-hook"
entry="$prefix/share/applications/clankemon.desktop"
icons="$prefix/share/icons/hicolor"
licenses="$prefix/share/clankemon/THIRD-PARTY-LICENSES.txt"
drawings=crates/clankemon/icon
[ -z "$finished" ] || drawings=icon
# The program itself, and not the hook next to it.
running="^$program( |\$)"
target=${CARGO_TARGET_DIR:-target}
needs_gb=5
itself=https://github.com/scottroemeschke/clankemon/blob/main/docs/program/linux.md

say() { printf '%s\n' "$@"; }
stop() { { echo; say "$@"; } >&2; exit 1; }
# For the paths that we print: people read ~ more easily.
short() { case "$1" in "$HOME"/*) echo "~${1#"$HOME"}" ;; *) echo "$1" ;; esac; }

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
  [ -x "$program" ] || stop "There's no Clankemon in $(short "$prefix/bin")."
  quit || true
  # Your agents would call a program that isn't there anymore, so this comes first. It also takes away the file that
  # starts it with your computer.
  "$program" --leave ||
    stop "One of your agents couldn't be disconnected, so Clankemon is still there." \
      "Open it and disconnect them under Settings, Agents. Then run this again."
  rm -f "$program" "$hook" "$entry" "$icons"/*/apps/clankemon.png "$icons/scalable/apps/clankemon.svg" "$licenses"
  refresh
  say "Clankemon is gone, and your agents are disconnected." \
    "Your clankemon are still in ~/.clankemon. Delete that folder if you don't want them anymore."
}

check_linux() {
  [ "$(uname -s)" = Linux ] || stop "This script is only for Linux. On a Mac, it's scripts/mac-app.sh."
  [ "$(id -u)" != 0 ] || stop "Run it without sudo. It only installs Clankemon for you."
}

# Which family of Linux this is, by the tool that installs packages.
family() {
  local like=
  [ ! -r /etc/os-release ] || like=$(. /etc/os-release && echo "${ID:-} ${ID_LIKE:-}")
  case " $like " in
    *" debian "* | *" ubuntu "*) echo debian ;;
    *" fedora "* | *" rhel "*) echo fedora ;;
    *" arch "*) echo arch ;;
    *) echo other ;;
  esac
}

# What a missing part is called in each family: Debian and Ubuntu, Fedora, Arch.
package() {
  case "$1" in
    cc) say build-essential "gcc gcc-c++" base-devel ;;
    pkg-config) say pkg-config pkgconf-pkg-config pkgconf ;;
    xkbcommon) say libxkbcommon-dev libxkbcommon-devel libxkbcommon ;;
    xkbcommon-x11) say libxkbcommon-x11-dev libxkbcommon-x11-devel libxkbcommon-x11 ;;
    xcb) say libxcb1-dev libxcb-devel libxcb ;;
    fontconfig) say libfontconfig-dev fontconfig-devel fontconfig ;;
    freetype2) say libfreetype-dev freetype-devel freetype2 ;;
  esac
}

# Rust builds the program, and a few parts of it are in C. Those need a compiler, and the files of five libraries
# that every desktop has, but only for running.
check_tools() {
  local missing=() library
  command -v cc > /dev/null || command -v gcc > /dev/null || missing+=(cc)
  if command -v pkg-config > /dev/null; then
    for library in xkbcommon xkbcommon-x11 xcb fontconfig freetype2; do
      pkg-config --exists "$library" || missing+=("$library")
    done
  else
    # Without it, we can't look. So we ask for everything, and what's there already is skipped.
    missing+=(pkg-config xkbcommon xkbcommon-x11 xcb fontconfig freetype2)
  fi
  [ ${#missing[@]} -gt 0 ] || return 0
  local family column=1 install packages=() part
  family=$(family)
  case "$family" in
    debian) column=1 install="sudo apt install" ;;
    fedora) column=2 install="sudo dnf install" ;;
    arch) column=3 install="sudo pacman -S --needed" ;;
  esac
  for part in "${missing[@]}"; do packages+=("$(package "$part" | sed -n "${column}p")"); done
  if [ "$family" = other ]; then
    stop "A few things for building are missing: ${missing[*]}." \
      "I don't know how your Linux installs them. On Debian, they're called: ${packages[*]}" \
      "When they're there, run this script again."
  fi
  stop "A few things for building are missing. Get them with this:" "    $install ${packages[*]}" \
    "Then run this script again."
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
    stop "Your Rust is version $found, and Clankemon needs $needed. The one of your system is often too old." \
      "Get the newest one with this, and take what it suggests:" \
      "    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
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
  [ ! -d "$target/release" ] || return 0
  local free
  free=$(df -Pk . | awk 'NR == 2 { print int($4 / 1048576) }')
  [ "$free" -ge "$needs_gb" ] ||
    stop "Building needs about $needs_gb GB, and only $free GB are free. Make some room, then run this again."
}

# What the menu of programs shows. The path is in quotes, with a backslash before what would mean something else there.
write_entry() {
  local exec
  exec=$(printf '%s' "$program" | sed -e 's/[\\"`$]/\\&/g' -e 's/%/%%/g')
  mkdir -p "$(dirname "$entry")"
  cat > "$entry.new" << EOF
[Desktop Entry]
Type=Application
Name=$name
Comment=Your work with an AI coding agent hatches creatures that you collect
Exec="$exec"
Icon=clankemon
Terminal=false
Categories=Development;
Keywords=agent;creature;companion;
StartupNotify=false
StartupWMClass=clankemon
EOF
  mv "$entry.new" "$entry"
}

# Each size comes from the drawing that was made for it.
copy_icons() {
  local size
  for size in 16 32 192; do
    install -D -m 644 "$drawings/favicon-$size.png" "$icons/${size}x$size/apps/clankemon.png"
  done
  install -D -m 644 "$drawings/icon.svg" "$icons/scalable/apps/clankemon.svg"
}

# Some desktops only look at these folders when somebody tells them. If the tools aren't there, they look by themselves.
refresh() {
  ! command -v update-desktop-database > /dev/null || update-desktop-database -q "$prefix/share/applications" || true
  ! command -v gtk-update-icon-cache > /dev/null || gtk-update-icon-cache -q -t -f "$icons" 2> /dev/null || true
}

# A program can be replaced while it runs, if the new one comes in one step.
put() {
  install -D -m 755 "$1" "$2.new"
  mv "$2.new" "$2"
}

build() {
  check_tools
  check_rust
  check_room
  say "Building Clankemon. The first time, that takes about 10 minutes."
  # You may have another folder in your own settings, and then this wouldn't find the programs.
  ${CARGO:-cargo} build --locked --release --target-dir "$target" -p clankemon -p clankemon-hook
}

# A finished program needs five libraries that every desktop has, and a Linux that isn't older than the one it was
# built on.
check_libraries() {
  [ "$(uname -m)" = x86_64 ] ||
    stop "This download is for x86-64, and your computer is $(uname -m)." "You can build it yourself: $itself"
  local said missing
  said=$(ldd ./clankemon ./clankemon-hook 2>&1) || true
  case "$said" in
    *GLIBC_*"not found"*)
      stop "Your Linux is older than what this download needs, which is about Ubuntu 22.04 or Debian 12." \
        "You can build it yourself: $itself" ;;
  esac
  missing=$(awk '/not found/ { print "    " $1 }' <<< "$said" | sort -u)
  [ -z "$missing" ] || stop "Your Linux doesn't have these libraries:" "$missing" \
    "On Debian and Ubuntu, this gets them:" \
    "    sudo apt install libxkbcommon0 libxkbcommon-x11-0 libxcb1 libfontconfig1 libfreetype6" \
    "On Fedora: sudo dnf install libxkbcommon libxkbcommon-x11 libxcb fontconfig freetype" \
    "Then run this script again."
}

# One folder with everything in it, as a .tar.gz. Its name says the version and the processor.
pack() {
  local out="$1" version name folder
  [ -z "$finished" ] || stop "This is a download already."
  check_linux
  build
  version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
  name="Clankemon-$version-linux-$(uname -m)"
  folder="$target/$name"
  rm -rf "$folder"
  mkdir -p "$folder/icon" "$out"
  cp "$target/release/clankemon" "$target/release/clankemon-hook" LICENSE "$folder/"
  cp "$drawings"/favicon-{16,32,192}.png "$drawings/icon.svg" "$folder/icon/"
  install -m 755 scripts/linux-install.sh "$folder/install.sh"
  ${CARGO:-cargo} run --quiet --locked --target-dir "$target" -p clankemon-tools -- \
    licenses linux "$folder/THIRD-PARTY-LICENSES.txt"
  tar -C "$target" --owner=0 --group=0 --numeric-owner -czf "$out/$name.tar.gz" "$name"
  rm -rf "$folder"
  say "It's in $out/$name.tar.gz"
}

install_it() {
  local from=. was_there=
  check_linux
  if [ -n "$finished" ]; then
    check_libraries
  else
    # Alone in its line: before a `&&`, the script would go on without a program.
    build
    from="$target/release"
  fi
  [ ! -x "$program" ] || was_there=1
  quit || [ -z "$was_there" ] || opens=
  put "$from/clankemon-hook" "$hook"
  put "$from/clankemon" "$program"
  [ -z "$finished" ] || install -D -m 644 THIRD-PARTY-LICENSES.txt "$licenses"
  copy_icons
  write_entry
  refresh
  if [ -n "$was_there" ]; then
    say "Clankemon is updated."
  else
    say "Clankemon is in $(short "$prefix/bin"), and in your menu of programs."
  fi
  # Without a screen, for example over SSH, there's nothing to start it on.
  if [ -n "$opens" ] && [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    setsid "$program" > /dev/null 2>&1 < /dev/null &
  elif [ -z "$was_there" ]; then
    say "Start it from there, or with: $(short "$program")"
  fi
}

opens=1
case "${1:-}" in
  "") install_it ;;
  --no-open) opens= && install_it ;;
  --pack) pack "${2:?a folder for the file}" ;;
  --remove) check_linux && remove ;;
  *) stop "I only know --no-open, --remove and --pack." ;;
esac
