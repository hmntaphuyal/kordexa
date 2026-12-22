#!/usr/bin/env bash
# Validates a built Kordexa RPM package on a Debian/Ubuntu host without
# installing it. Uses rpm's query tools with a temporary rpmdb (so no host rpm
# database or root access is needed), plus desktop-file-validate.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

VERSION="$(node -p "require('./package.json').version")"
RPM_RELEASE="$(node -p "require('./src-tauri/tauri.conf.json').bundle.linux.rpm.release || '1'")"
EXPECTED_NAME="Kordexa-${VERSION}-${RPM_RELEASE}.x86_64.rpm"
RPM_PATH="${1:-artifacts/${EXPECTED_NAME}}"

fail() {
  echo "RPM validation failed: $*" >&2
  exit 1
}

for tool in rpm rpm2cpio cpio desktop-file-validate file; do
  command -v "$tool" >/dev/null 2>&1 || fail "required tool '$tool' is not installed."
done

[[ -f "$RPM_PATH" ]] || fail "package not found: $RPM_PATH"
[[ "$(basename "$RPM_PATH")" == "$EXPECTED_NAME" ]] || \
  fail "unexpected filename '$(basename "$RPM_PATH")', expected '${EXPECTED_NAME}'"
RPM_PATH="$(realpath "$RPM_PATH")"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
RPMDB="$TMP_DIR/rpmdb"
mkdir -p "$RPMDB" "$TMP_DIR/extract"
rpm_cmd() { rpm --dbpath "$RPMDB" "$@"; }

echo "Validating ${RPM_PATH}"

# 1. Package header metadata.
META="$(rpm_cmd -qp --queryformat '%{NAME}|%{EPOCH}|%{VERSION}|%{RELEASE}|%{ARCH}|%{LICENSE}|%{URL}|%{SUMMARY}|%{DESCRIPTION}' "$RPM_PATH")"
IFS='|' read -r NAME EPOCH PVER PREL ARCH LICENSE URL SUMMARY DESCRIPTION <<<"$META"
[[ "$NAME" == "kordexa" ]] || fail "unexpected Name '${NAME}' (expected kordexa)"
[[ "$EPOCH" == "0" || "$EPOCH" == "(none)" ]] || fail "unexpected Epoch '${EPOCH}'"
[[ "$PVER" == "$VERSION" ]] || fail "version '${PVER}' does not match project version '${VERSION}'"
[[ "$PREL" == "$RPM_RELEASE" ]] || fail "release '${PREL}' does not match configured release '${RPM_RELEASE}'"
[[ "$ARCH" == "x86_64" ]] || fail "architecture '${ARCH}' is not x86_64"
[[ "$LICENSE" == "Apache-2.0" ]] || fail "license '${LICENSE}' is not Apache-2.0"
[[ "$URL" == "https://github.com/hmntaphuyal/kordexa" ]] || fail "unexpected URL '${URL}'"
[[ -n "$SUMMARY" ]] || fail "summary is empty"
[[ -n "$DESCRIPTION" ]] || fail "description is empty"

# 2. Installed file layout: exactly the expected runtime files, no dev files.
EXPECTED_FILES="$(cat <<'EOF'
/usr/bin/kordexa
/usr/lib/Kordexa
/usr/lib/Kordexa/gstreamer-1.0
/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so
/usr/share/applications/Kordexa.desktop
/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md
/usr/share/icons/hicolor/128x128/apps/kordexa.png
/usr/share/icons/hicolor/256x256@2/apps/kordexa.png
/usr/share/icons/hicolor/32x32/apps/kordexa.png
/usr/share/icons/hicolor/512x512/apps/kordexa.png
/usr/share/icons/hicolor/64x64/apps/kordexa.png
/usr/share/licenses/kordexa/LICENSE
EOF
)"
ACTUAL_FILES="$(rpm_cmd -qpl "$RPM_PATH" | LC_ALL=C sort)"
if [[ "$ACTUAL_FILES" != "$(printf '%s\n' "$EXPECTED_FILES" | LC_ALL=C sort)" ]]; then
  echo "Expected files:" >&2
  printf '%s\n' "$EXPECTED_FILES" | LC_ALL=C sort >&2
  echo "Actual files:" >&2
  printf '%s\n' "$ACTUAL_FILES" >&2
  fail "RPM file list differs from the expected runtime layout."
fi
if rpm_cmd -qpl "$RPM_PATH" | grep -Eiq '(^|/)(target|node_modules|src|src-tauri|\.git)(/|$)|\.(rs|ts|tsx|map)$|Cargo\.(toml|lock)$|package(-lock)?\.json$'; then
  fail "development-only files were found in the RPM."
fi

# 3. Required runtime dependency declarations and no development packages.
mapfile -t CONFIGURED_DEPS < <(node -e "const c=require('./src-tauri/tauri.conf.json'); for (const d of c.bundle.linux.rpm.depends || []) console.log(d)")
REQUIRES="$(rpm_cmd -qpR "$RPM_PATH")"
for dep in "${CONFIGURED_DEPS[@]}"; do
  grep -Fxq "$dep" <<<"$REQUIRES" || fail "missing configured runtime dependency '${dep}'"
done
grep -Eq 'libwebkit2gtk-4\.1\.so\.0|^webkit2gtk4\.1$' <<<"$REQUIRES" || \
  fail "WebKitGTK 4.1 dependency is not declared"
if grep -Eiq '(-devel|-dev)$' <<<"$REQUIRES"; then
  fail "development package dependency found in Requires."
fi

# 4. File permissions and ownership: root:root, 0755 executables/dirs, 0644 data,
# and no setuid/setgid/sticky or group/world-writable entries.
DUMP="$(rpm_cmd -qp --dump "$RPM_PATH")"
while read -r path _size _mtime _digest mode user group _rest; do
  [[ -n "$path" ]] || continue
  case "$path" in
    /usr/bin/kordexa|/usr/lib/Kordexa/gstreamer-1.0/libgsttauriasset.so)
      expected_mode="0100755"
      ;;
    /usr/lib/Kordexa|/usr/lib/Kordexa/gstreamer-1.0)
      expected_mode="040755"
      ;;
    *)
      expected_mode="0100644"
      ;;
  esac
  [[ "$mode" == "$expected_mode" ]] || \
    fail "${path} has mode ${mode}; expected ${expected_mode}"
  [[ "$user" == "root" && "$group" == "root" ]] || \
    fail "${path} is owned by ${user}:${group}; expected root:root"
done <<<"$DUMP"

# 5. Extract and validate the desktop entry and executable format.
(
  cd "$TMP_DIR/extract"
  rpm2cpio "$RPM_PATH" 2>/dev/null | cpio -id --quiet
) || fail "could not extract RPM payload."
[[ -f "$TMP_DIR/extract/usr/share/applications/Kordexa.desktop" ]] || fail "desktop entry missing from payload."
desktop-file-validate "$TMP_DIR/extract/usr/share/applications/Kordexa.desktop" || \
  fail "desktop-file-validate rejected Kordexa.desktop."
grep -Fxq 'Exec=kordexa' "$TMP_DIR/extract/usr/share/applications/Kordexa.desktop" || fail "desktop Exec is not kordexa"
grep -Fxq 'Icon=kordexa' "$TMP_DIR/extract/usr/share/applications/Kordexa.desktop" || fail "desktop Icon is not kordexa"
grep -Fxq 'StartupWMClass=kordexa' "$TMP_DIR/extract/usr/share/applications/Kordexa.desktop" || fail "desktop StartupWMClass is not kordexa"
grep -Eq '^Categories=.*Network' "$TMP_DIR/extract/usr/share/applications/Kordexa.desktop" || fail "desktop Categories missing Network"
file "$TMP_DIR/extract/usr/bin/kordexa" | grep -q 'ELF 64-bit.*x86-64' || fail "installed executable is not an x86-64 ELF binary"
cmp -s "$TMP_DIR/extract/usr/share/licenses/kordexa/LICENSE" "$REPO_ROOT/LICENSE" || fail "installed LICENSE does not match repository LICENSE"
cmp -s "$TMP_DIR/extract/usr/share/doc/kordexa/THIRD_PARTY_NOTICES.md" "$REPO_ROOT/THIRD_PARTY_NOTICES.md" || \
  fail "installed THIRD_PARTY_NOTICES.md does not match repository file"

# 6. Digest verification (unsigned package; internal digests must verify).
DIGESTS="$(rpm_cmd -Kv "$RPM_PATH" 2>&1 || true)"
if grep -q 'NOT OK' <<<"$DIGESTS"; then
  echo "$DIGESTS" >&2
  fail "RPM digest verification failed."
fi
grep -q 'Payload SHA256 digest: OK' <<<"$DIGESTS" || {
  echo "$DIGESTS" >&2
  fail "payload digest was not verified as OK."
}

# 7. Optional rpmlint check (not installed on every Debian/Ubuntu host).
if command -v rpmlint >/dev/null 2>&1; then
  RPMLINT_OUTPUT="$(rpmlint "$RPM_PATH" 2>&1 || true)"
  if grep -Eq ':[[:space:]]+E:' <<<"$RPMLINT_OUTPUT"; then
    echo "$RPMLINT_OUTPUT" >&2
    fail "rpmlint reported package errors."
  fi
  echo "rpmlint output (warnings are informational):"
  echo "$RPMLINT_OUTPUT" | sed 's/^/  /'
else
  echo "rpmlint is not installed; skipping optional rpmlint check."
fi

echo "RPM metadata:"
rpm_cmd -qpi "$RPM_PATH" | sed 's/^/  /'
echo "RPM requirements:"
rpm_cmd -qpR "$RPM_PATH" | sed 's/^/  /'
echo "RPM package header fields (vendor/packager empty means Tauri RPM bundler does not set them):"
rpm_cmd -qp --queryformat '  Vendor: [%{VENDOR}]\n  Packager: [%{PACKAGER}]\n  Group: [%{GROUP}]\n' "$RPM_PATH"
echo "RPM validation passed for ${RPM_PATH}"
