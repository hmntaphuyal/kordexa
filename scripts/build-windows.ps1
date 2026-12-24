#requires -Version 5.1
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

if (-not ($args -contains "--skip-install")) {
  npm ci
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

node scripts/check-versions.mjs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Release builds set TAURI_SIGNING_PRIVATE_KEY (and optional password) so the
# NSIS installer and its updater signature are produced. Ordinary CI/local
# builds without secrets remain unsigned and do not enable updater signing.
if ($env:TAURI_SIGNING_PRIVATE_KEY) {
  Write-Host "Updater signing enabled (TAURI_SIGNING_PRIVATE_KEY is set)."
  npm run tauri build -- --bundles nsis --config src-tauri/tauri.updater.conf.json
} else {
  Write-Host "Updater signing not requested; building unsigned installer (no TAURI_SIGNING_PRIVATE_KEY)."
  npm run tauri build -- --bundles nsis
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

node scripts/stage-artifacts.mjs windows
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
