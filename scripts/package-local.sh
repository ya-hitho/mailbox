#!/usr/bin/env bash
# Builds Mailbox release for this Arch Linux machine and packs dist/mailbox-<version>-<arch>.tar.gz.
# The version is derived from the commit count unless MAILBOX_VERSION is set.
set -euo pipefail
cd "$(dirname "$0")/.."

sha=$(git rev-parse HEAD)
short=${sha:0:12}
version=${MAILBOX_VERSION:-0.2.$(git rev-list --count HEAD~1)}
arch=$(uname -m)
out=${OUT:-dist}

# The repository and this machine do not use sccache or a wrapper.
export MAILBOX_VERSION=$version
export MAILBOX_BUILD_COMMIT=$sha
export CARGO_BUILD_RUSTC_WRAPPER=${CARGO_BUILD_RUSTC_WRAPPER:-}
export RUSTC_WRAPPER=${RUSTC_WRAPPER:-}
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6}

cargo build --release --locked -p mailbox --bin mailbox

mkdir -p "$out"
stage=$(mktemp -d "$out/.stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT
appdir="$stage/opt/mailbox"
install -Dm755 target/release/mailbox "$appdir/usr/bin/mailbox"
install -Dm644 crates/desktop/data/email.mailbox.Mailbox.desktop \
  "$appdir/usr/share/applications/email.mailbox.Mailbox.desktop"
install -d "$appdir/usr/share/icons"
cp -r crates/desktop/data/icons/hicolor "$appdir/usr/share/icons/"
install -d "$appdir/usr/share/metainfo"
sed "s|<releases>|&\n    <release version=\"$version\" date=\"$(date -u +%F)\"/>|" \
  crates/desktop/data/email.mailbox.Mailbox.metainfo.xml \
  > "$appdir/usr/share/metainfo/email.mailbox.Mailbox.metainfo.xml"
install -Dm644 crates/desktop/data/email.mailbox.Mailbox.service \
  "$appdir/usr/share/dbus-1/services/email.mailbox.Mailbox.service"
install -Dm644 LICENSE "$appdir/usr/share/licenses/mailbox/LICENSE"
install -d "$appdir/usr/share/mailbox"
printf '%s\n' "$sha" > "$appdir/usr/share/mailbox/build-commit"

# Root-level links so `tar -C / -xzf` makes the command, desktop entry and icon usable.
install -d "$stage/usr/bin" "$stage/usr/share/applications" "$stage/usr/share/icons" \
  "$stage/usr/share/metainfo" "$stage/usr/share/dbus-1/services"
ln -s /opt/mailbox/usr/bin/mailbox "$stage/usr/bin/mailbox"
install -Dm644 "$appdir/usr/share/applications/email.mailbox.Mailbox.desktop" \
  "$stage/usr/share/applications/email.mailbox.Mailbox.desktop"
cp -r "$appdir/usr/share/icons/hicolor" "$stage/usr/share/icons/"
install -Dm644 "$appdir/usr/share/metainfo/email.mailbox.Mailbox.metainfo.xml" \
  "$stage/usr/share/metainfo/email.mailbox.Mailbox.metainfo.xml"
install -Dm644 "$appdir/usr/share/dbus-1/services/email.mailbox.Mailbox.service" \
  "$stage/usr/share/dbus-1/services/email.mailbox.Mailbox.service"

tarball="$out/mailbox-$version-$arch.tar.gz"
tmp="$out/.mailbox-$version-$arch.tar.gz.tmp"
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "$tmp" opt usr
mv "$tmp" "$tarball"
(cd "$out" && sha256sum "mailbox-$version-$arch.tar.gz" > SHA256SUMS)
printf '%s %s %s\n' "$version" "$sha" "$arch" > "$out/.build-info"
rm -rf "$stage"
trap - EXIT
echo "built $tarball (version $version, commit $short, Arch Linux $arch)"
