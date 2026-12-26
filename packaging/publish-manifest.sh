#!/usr/bin/env bash
# Writes the Homebrew cask or the Scoop manifest of a release into a clone of the tap or the
# bucket, and commits it there. It does not push. The release workflow runs it and pushes
# (docs/release.md); by hand, check the commit, then push it yourself.
#   packaging/publish-manifest.sh homebrew <version> <clone> [SHA256SUMS]   Casks/mailbox.rb
#   packaging/publish-manifest.sh scoop <version> <clone> [SHA256SUMS]      bucket/mailbox.json
# Without a SHA256SUMS file it reads the release's.
set -euo pipefail
kind=${1:?homebrew or scoop}
version=${2:?version, e.g. 0.1.0}
clone=${3:?path of the clone}
here=$(cd "$(dirname "$0")" && pwd)
if [ -n "${4:-}" ]; then
  sums=$(cat "$4")
else
  sums=$(curl -sSfL "https://github.com/ya-hitho/mailbox/releases/download/v$version/SHA256SUMS")
fi

case $kind in
  homebrew)
    template=$here/homebrew/mailbox.rb out=Casks/mailbox.rb
    files=("macos-arm64:Mailbox-$version-macos-arm64.dmg" "macos-x86_64:Mailbox-$version-macos-x86_64.dmg")
    ;;
  scoop)
    template=$here/scoop/mailbox.json out=bucket/mailbox.json
    files=("windows-x86_64:Mailbox-$version-windows-x86_64-Portable.zip" "windows-arm64:Mailbox-$version-windows-arm64-Portable.zip")
    ;;
  *) echo "unknown kind: $kind" >&2; exit 1 ;;
esac

edits=(-e "s/@VERSION@/$version/g")
for entry in "${files[@]}"; do
  key=${entry%%:*} file=${entry#*:}
  sum=$(awk -v f="$file" '$2 == f { print $1 }' <<<"$sums")
  [ -n "$sum" ] || { echo "no $file in SHA256SUMS" >&2; exit 1; }
  edits+=(-e "s/@SHA_$key@/$sum/g")
done
mkdir -p "$clone/$(dirname "$out")"
sed "${edits[@]}" "$template" > "$clone/$out"
if grep -q '@[A-Za-z0-9_-]*@' "$clone/$out"; then
  echo "a placeholder is left in $out" >&2
  exit 1
fi
cd "$clone"
git add "$out"
if git diff --cached --quiet; then
  echo "$out is already at $version"
  exit 0
fi
git commit -m "mailbox $version"
echo "committed $out in $clone; check it, then push"
