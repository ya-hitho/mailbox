#!/usr/bin/env bash
# Post-push hook used by the git-workflow plugin: checks, builds for this machine and posts the
# release. The pre-push hook has already let the push through.
set -euo pipefail
cd "$(dirname "$0")"
exec local-ci ship
