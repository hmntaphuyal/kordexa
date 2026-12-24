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

# Remove release staging files from older versions (and any Windows installer,
# which a Linux build never produces) so stale packages cannot survive into the
# new release while current-version Linux artifacts are preserved across builds.
if [[ -d "$REPO_ROOT/artifacts" ]]; then
  version="$(node -p "require('./package.json').version")"
  rpm_release="$(node -p "require('./src-tauri/tauri.conf.json').bundle.linux.rpm.release || '1'")"
  find "$REPO_ROOT/artifacts" -mindepth 1 -maxdepth 1 \
    \( -name 'Kordexa_*.deb' ! -name "Kordexa_${version}_amd64.deb" \
       -o -name 'Kordexa-*.rpm' ! -name "Kordexa-${version}-${rpm_release}.x86_64.rpm" \
       -o -name 'Kordexa-Setup-*.exe' -o -name 'SHA256SUMS.txt' \) \
    -delete
fi

# Release builds set TAURI_SIGNING_PRIVATE_KEY (and optionally its password).
# Ordinary CI/local builds without secrets remain unsigned and do not enable
# updater artifact signing, so builds never fail just because secrets are absent.
signing_config=()
if [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
  signing_config=(--config src-tauri/tauri.updater.conf.json)
  echo "Updater signing enabled (TAURI_SIGNING_PRIVATE_KEY is set)."
else
  echo "Updater signing not requested; building unsigned installer (no TAURI_SIGNING_PRIVATE_KEY)."
fi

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
  npm run tauri build -- --bundles "$target" "${signing_config[@]}"
  node scripts/stage-artifacts.mjs "$target"
done
