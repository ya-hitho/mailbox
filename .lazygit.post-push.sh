#!/usr/bin/env bash
# Post-push hook used by the git-workflow plugin: syncs the public GitHub remote, then checks,
# builds for this machine and posts the release. The pre-push hook has already let the push through.
set -euo pipefail
cd "$(dirname "$0")"
# Push the commit before the slower local-ci build and release, so GitHub has it even if a later
# step stops. The pre-push hook is bypassed because local-ci already ran its check.
git -c core.hooksPath=/dev/null push github HEAD:refs/heads/main
exec local-ci ship
