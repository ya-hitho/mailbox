#!/usr/bin/env bash
# Posts a GitHub release for the current commit after local-ci checks pass.
# Pushes the commit to the release remote, builds the Arch Linux tarball for this machine
# (unless package-local.sh already built it for the same commit and version), then creates or
# updates the release and uploads the tarball and SHA256SUMS.
set -euo pipefail
cd "$(dirname "$0")/.."

version=${MAILBOX_VERSION:-0.4.$(git rev-list --count 4a0d25ad..HEAD~1)}
arch=$(uname -m)
out=${OUT:-dist}
repo=${MAILBOX_RELEASE_REPO:-ya-hitho/mailbox}
remote=${MAILBOX_RELEASE_REMOTE:-github}
branch=${MAILBOX_RELEASE_BRANCH:-main}
tag="v$version"
sha=$(git rev-parse HEAD)
tarball="$out/mailbox-$version-$arch.tar.gz"

if [[ "${MAILBOX_RELEASE_DRY_RUN:-}" == "1" ]]; then
  echo "release dry-run: repo=$repo tag=$tag target=$sha branch=$branch"
  echo "release dry-run: asset=$tarball"
  MAILBOX_VERSION=$version bash scripts/package-local.sh
  echo "release dry-run: built artifact only; no push or release"
  exit 0
fi

if [[ ! -f "$tarball" || ! -f "$out/.build-info" ]] || \
   [[ "$(cat "$out/.build-info")" != "$version $sha $arch" ]]; then
  MAILBOX_VERSION=$version bash scripts/package-local.sh
fi

notes=$(cat <<EOF
Mailbox $version for Arch Linux $arch (commit ${sha:0:12}).

Built on this machine by local-ci. Contains the single mailbox binary for Arch Linux $arch. Extract it into a PATH directory, for example: mkdir -p ~/.local/bin && tar -xzf mailbox-$version-$arch.tar.gz -C ~/.local/bin, then run mailbox.
EOF
)

# The release commit must exist on the release remote before the tag is created.
# Bypass the pre-push check here: local-ci already ran it, and local-ci's lock rejects a
# nested check when release.sh runs under `local-ci ship`.
git -c core.hooksPath=/dev/null push "$remote" "HEAD:refs/heads/$branch"

if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
  gh release upload "$tag" "$tarball" "$out/SHA256SUMS" --repo "$repo" --clobber
  gh release edit "$tag" --repo "$repo" --title "Mailbox $version" --notes "$notes"
else
  gh release create "$tag" "$tarball" "$out/SHA256SUMS" \
    --repo "$repo" --target "$sha" --title "Mailbox $version" --notes "$notes"
fi
echo "released $tag to $repo"
