#!/usr/bin/env bash
# Installs the locally built Mailbox tarball on this machine under ~/.local, without root.
# The binary goes to ~/.local/bin/mailbox. The desktop entry, icons, D-Bus service and
# metadata come from the repository so the app appears in launchers and can notify.
set -euo pipefail
cd "$(dirname "$0")/.."

out=${OUT:-dist}
sha=$(git rev-parse HEAD)
arch=$(uname -m)
prefix=${MAILBOX_LOCAL_PREFIX:-$HOME/.local}
bin_dir="$prefix/bin"
data_dir="$prefix/share"
bin="$bin_dir/mailbox"

if [[ ! -f "$out/.build-info" ]]; then
  echo "install-local: no build info in $out; run bash scripts/package-local.sh first" >&2
  exit 1
fi
read -r version built_sha built_arch < "$out/.build-info"
tarball="$out/mailbox-$version-$arch.tar.gz"
if [[ "$built_sha" != "$sha" || "$built_arch" != "$arch" || ! -f "$tarball" ]]; then
  echo "install-local: $tarball is not the build for $sha $arch; run bash scripts/package-local.sh first" >&2
  exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

tar -xOf "$tarball" mailbox > "$tmp/mailbox"
chmod 755 "$tmp/mailbox"
install -d "$bin_dir" "$data_dir/applications" "$data_dir/icons/hicolor" \
  "$data_dir/metainfo" "$data_dir/dbus-1/services" "$data_dir/licenses/mailbox" \
  "$data_dir/mailbox"
install -m 755 "$tmp/mailbox" "$bin_dir/.mailbox.new.$$"
mv -f "$bin_dir/.mailbox.new.$$" "$bin"

desktop="$data_dir/applications/email.mailbox.Mailbox.desktop"
sed "s|^Exec=mailbox|Exec=\"$bin\"|" \
  crates/desktop/data/email.mailbox.Mailbox.desktop > "$tmp/email.mailbox.Mailbox.desktop"
mv -f "$tmp/email.mailbox.Mailbox.desktop" "$desktop"

service="$data_dir/dbus-1/services/email.mailbox.Mailbox.service"
printf '[D-BUS Service]\nName=email.mailbox.Mailbox\nExec="%s" --background\n' "$bin" \
  > "$tmp/email.mailbox.Mailbox.service"
mv -f "$tmp/email.mailbox.Mailbox.service" "$service"

cp -a crates/desktop/data/icons/hicolor/. "$data_dir/icons/hicolor/"
sed "s|<releases>|&\n    <release version=\"$version\" date=\"$(date -u +%F)\"/>|" \
  crates/desktop/data/email.mailbox.Mailbox.metainfo.xml \
  > "$tmp/email.mailbox.Mailbox.metainfo.xml"
mv -f "$tmp/email.mailbox.Mailbox.metainfo.xml" \
  "$data_dir/metainfo/email.mailbox.Mailbox.metainfo.xml"
install -m 644 LICENSE "$data_dir/licenses/mailbox/LICENSE"
printf '%s\n' "$sha" > "$tmp/build-commit"
mv -f "$tmp/build-commit" "$data_dir/mailbox/build-commit"
printf '%s\n' "$version" > "$tmp/version"
mv -f "$tmp/version" "$data_dir/mailbox/version"

# Best-effort desktop refreshes so launchers and D-Bus activation see the new files.
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$data_dir/applications" >/dev/null 2>&1 || true
fi
if [[ -f "$data_dir/icons/hicolor/icon-theme.cache" ]] \
   && command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t -q "$data_dir/icons/hicolor" >/dev/null 2>&1 || true
else
  touch "$data_dir/icons/hicolor"
fi
if [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]] && command -v dbus-send >/dev/null 2>&1; then
  dbus-send --session --type=method_call --dest=org.freedesktop.DBus / \
    org.freedesktop.DBus.ReloadConfig >/dev/null 2>&1 || true
fi

if ! cmp -s "$tmp/mailbox" "$bin"; then
  echo "install-local: installed binary does not match $tarball" >&2
  exit 1
fi
echo "installed Mailbox $version to $bin (commit ${sha:0:12})"
