#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

if [[ "${1:-}" != "--skip-install" ]]; then
  npm ci
fi

node scripts/check-versions.mjs

# Build only the Debian package. RPM and AppImage packaging are intentionally
# not published by the release workflow.
npm run tauri build -- --bundles deb

node scripts/stage-artifacts.mjs linux
