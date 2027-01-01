#!/usr/bin/env bash
# Copies site/ into an empty folder, with the files that the website had before. Cloudflare only hands out what's in
# the newest version, and a page that somebody opened before it still loads its own files when they scroll.
#   server/website/with-old-files.sh <folder>
# It's only about files with a hash in their name, so an old one never replaces a new one. They're from the last five
# changes of these files on main, as far as the history here goes back.
set -euo pipefail
to=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
cp -R site/. "$to"
hashed=(site/art/h site/music site/video)
old=0
for commit in $(git log --first-parent -n 6 --format=%H -- "${hashed[@]}"); do
  while IFS= read -r file; do
    [ ! -e "$to/${file#site/}" ] || continue
    mkdir -p "$(dirname "$to/${file#site/}")"
    git show "$commit:$file" > "$to/${file#site/}"
    old=$((old + 1))
  done < <(git ls-tree -r --name-only "$commit" -- "${hashed[@]}")
done
echo "The website, with $old files from before."
