#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

# RPM entries inherit source file modes, so keep generated package metadata
# deterministic (0755 for executables, 0644 for data files) regardless of the
# caller's umask.
umask 022

usage() {
  cat <<'EOF'
Usage: ./scripts/build-linux.sh [deb|rpm|all] [--skip-install]

Builds and stages Kordexa Linux installers into artifacts/.
  deb   Debian/Ubuntu .deb package (default)
  rpm   Fedora/RHEL-family .rpm package (built with Tauri's Rust RPM bundler;
        rpmbuild is not required)
  all   Build and stage both .deb and .rpm

--skip-install skips `npm ci`.
EOF
}

targets=()
skip_install=false
for arg in "$@"; do
  case "$arg" in
    --skip-install)
      skip_install=true
      ;;
    deb|linux)
      targets+=("deb")
      ;;
    rpm)
      targets+=("rpm")
      ;;
    all)
      targets+=("deb" "rpm")
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $arg" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if (( ${#targets[@]} == 0 )); then
  targets=("deb")
fi

if [[ "$skip_install" == false ]]; then
  npm ci
fi

node scripts/check-versions.mjs

normalize_rpm_inputs() {
  # Tauri's RPM bundler preserves source permissions. Normalize the packaged
  # inputs so a permissive local umask cannot leak into group-writable files.
  local data_files=(
    LICENSE
    THIRD_PARTY_NOTICES.md
    packaging/linux/kordexa.desktop.hbs
    src-tauri/icons/32x32.png
    src-tauri/icons/64x64.png
    src-tauri/icons/128x128.png
    src-tauri/icons/128x128@2x.png
    src-tauri/icons/icon.png
  )
  local file
  for file in "${data_files[@]}"; do
    if [[ -f "$file" ]]; then
      chmod 0644 "$file"
    fi
  done
  if [[ -f src-tauri/target/release/kordexa ]]; then
    chmod 0755 src-tauri/target/release/kordexa
  fi
}

for target in "${targets[@]}"; do
  if [[ "$target" == "rpm" ]]; then
    normalize_rpm_inputs
  fi
  echo "Building Kordexa Linux target: ${target}"
  npm run tauri build -- --bundles "$target"
  node scripts/stage-artifacts.mjs "$target"
done
