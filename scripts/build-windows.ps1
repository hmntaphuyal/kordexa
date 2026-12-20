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

# Build the native x64 Windows executable and NSIS installer only.
npm run tauri build -- --bundles nsis
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

node scripts/stage-artifacts.mjs windows
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
