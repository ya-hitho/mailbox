#!/usr/bin/env bash
# Builds the AppImage on a developer machine, in the same container as the release workflow.
# The cargo cache and the build folder live in Docker volumes, so a second run is fast and
# nothing in the checkout is owned by root but dist/.
set -euo pipefail
cd "$(dirname "$0")/../.."
docker build -t mailbox-appimage packaging/appimage
docker run --rm \
  -v "$PWD:/src" \
  -v mailbox-appimage-cargo:/root/.cargo/registry \
  -v mailbox-appimage-target:/build \
  -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" \
  -e MAILBOX_GOOGLE_CLIENT_ID -e MAILBOX_GOOGLE_CLIENT_SECRET -e MAILBOX_MICROSOFT_CLIENT_ID \
  -e MAILBOX_LOGO_DEV_TOKEN -e MAILBOX_VERSION \
  mailbox-appimage bash -c "packaging/appimage/build.sh && chown -R $(id -u):$(id -g) dist"
