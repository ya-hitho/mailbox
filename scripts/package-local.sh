#!/usr/bin/env bash
# Builds Mailbox (the Rune app) release for this Arch Linux machine and packs the single
# mailbox binary as dist/mailbox-<version>-<arch>.tar.gz. The 0.4 series starts at the Rune
# cutover commit (4a0d25ad); the patch number counts commits since then unless MAILBOX_VERSION is set.
set -euo pipefail
cd "$(dirname "$0")/.."

sha=$(git rev-parse HEAD)
short=${sha:0:12}
version=${MAILBOX_VERSION:-0.4.$(git rev-list --count 4a0d25ad..HEAD~1)}
arch=$(uname -m)
out=${OUT:-dist}

# The repository and this machine do not use sccache or a wrapper. Cargo keeps its
# build cache in target/, and incremental compilation reuses the changed crate's work.
# Two jobs keep a release build from occupying every CPU core on this machine.
export MAILBOX_VERSION=$version
export MAILBOX_BUILD_COMMIT=$sha
export CARGO_BUILD_RUSTC_WRAPPER=${CARGO_BUILD_RUSTC_WRAPPER:-}
export RUSTC_WRAPPER=${RUSTC_WRAPPER:-}
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export CARGO_INCREMENTAL=${CARGO_INCREMENTAL:-1}

cargo build --release --locked -p mailbox-rune --bin mailbox-rune --no-default-features

mkdir -p "$out"
tarball="$out/mailbox-$version-$arch.tar.gz"
tmp="$out/.mailbox-$version-$arch.tar.gz.tmp"
stage=$(mktemp -d "$out/.stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT
target_dir=${CARGO_TARGET_DIR:-target}
cp "$target_dir/release/mailbox-rune" "$stage/mailbox"
# Debug line tables make the binary about 1 GB; the release tarball ships the stripped binary.
strip --strip-debug "$stage/mailbox" 2>/dev/null || true
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "$tmp" mailbox
mv "$tmp" "$tarball"
rm -rf "$stage"
trap - EXIT
(cd "$out" && sha256sum "mailbox-$version-$arch.tar.gz" > SHA256SUMS)
printf '%s %s %s\n' "$version" "$sha" "$arch" > "$out/.build-info"
echo "built $tarball (version $version, commit $short, Arch Linux $arch, binary mailbox)"
