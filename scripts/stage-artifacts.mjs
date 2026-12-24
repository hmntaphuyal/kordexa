#!/usr/bin/env node
// Copies a built installer into artifacts/ under its stable public release
// filename and updates artifacts/SHA256SUMS.txt with only known Kordexa release
// files for the current project version.

import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
} from 'node:fs';
import { basename, resolve } from 'node:path';
import {
  REPO_ROOT,
  UPDATE_MANIFEST_FILE,
  releaseArtifactSpecs,
  validateUpdaterSignature,
  writeChecksums,
} from './lib/release-artifacts.mjs';

const platformArg = process.argv[2];
const platformAliases = {
  linux: 'deb',
  deb: 'deb',
  rpm: 'rpm',
  windows: 'exe',
  exe: 'exe',
};
const platform = platformAliases[platformArg];
if (!platform) {
  console.error(
    'Usage: node scripts/stage-artifacts.mjs <deb|linux|rpm|windows|exe>',
  );
  process.exit(1);
}

const specs = releaseArtifactSpecs(REPO_ROOT);
const artifactsDir = resolve(REPO_ROOT, 'artifacts');
const expectedNames = Object.fromEntries(
  specs.artifacts.map((artifact) => [artifact.key, artifact.name]),
);

function fail(message) {
  console.error(message);
  process.exit(1);
}

function findFiles(dir, extension) {
  if (!existsSync(dir)) {
    return [];
  }
  const matches = [];
  for (const entry of readdirSync(dir)) {
    const fullPath = resolve(dir, entry);
    const status = statSync(fullPath);
    if (status.isDirectory()) {
      matches.push(...findFiles(fullPath, extension));
    } else if (entry.toLowerCase().endsWith(extension)) {
      matches.push(fullPath);
    }
  }
  return matches;
}

function newest(files) {
  return files.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
}

const targetRoots = [
  resolve(REPO_ROOT, 'src-tauri/target'),
  resolve(REPO_ROOT, 'src-tauri/target/x86_64-pc-windows-msvc'),
];

function bundleCandidates(bundleDir, extension) {
  const candidates = targetRoots
    .map((dir) => newest(findFiles(resolve(dir, 'release/bundle', bundleDir), extension)))
    .filter(Boolean);
  return newest(candidates);
}

let source;
let destinationName;

if (platform === 'deb') {
  source = bundleCandidates('deb', '.deb');
  if (!source) {
    fail('No Debian package found under src-tauri/target/release/bundle/deb.');
  }
  destinationName = expectedNames.deb;
  if (basename(source) !== destinationName) {
    fail(
      `Unexpected Debian package filename '${basename(source)}'; expected '${destinationName}'.`,
    );
  }
} else if (platform === 'rpm') {
  source = bundleCandidates('rpm', '.rpm');
  if (!source) {
    fail('No RPM package found under src-tauri/target/release/bundle/rpm.');
  }
  destinationName = expectedNames.rpm;
  if (basename(source) !== destinationName) {
    fail(
      `Unexpected RPM package filename '${basename(source)}'; expected '${destinationName}'.`,
    );
  }
} else {
  source = bundleCandidates('nsis', '.exe');
  if (!source) {
    fail('No NSIS installer found under a release bundle/nsis directory.');
  }
  const expectedSourceName = `Kordexa_${specs.version}_x64-setup.exe`;
  if (basename(source) !== expectedSourceName) {
    fail(
      `Unexpected NSIS installer filename '${basename(source)}'; expected '${expectedSourceName}'.`,
    );
  }
  destinationName = expectedNames.exe;
}

mkdirSync(artifactsDir, { recursive: true });

// Remove stale installers/signatures from older versions so artifacts/
// cannot be mistaken for the current release. Also drop any previous manifest
// (it is regenerated at publish time). Keep current-version artifacts.
const expectedNamesSet = new Set([
  ...Object.values(expectedNames),
  ...specs.signatureNames,
]);
for (const entry of readdirSync(artifactsDir)) {
  if (
    entry !== 'SHA256SUMS.txt' &&
    entry !== UPDATE_MANIFEST_FILE &&
    !expectedNamesSet.has(entry) &&
    /^Kordexa[_-].*\.(?:deb|rpm|exe)(?:\.sig)?$/i.test(entry)
  ) {
    rmSync(resolve(artifactsDir, entry), { force: true });
    console.log(`Removed stale artifact: ${entry}`);
  }
}
const staleManifest = resolve(artifactsDir, UPDATE_MANIFEST_FILE);
if (existsSync(staleManifest)) {
  rmSync(staleManifest, { force: true });
  console.log(`Removed stale ${UPDATE_MANIFEST_FILE} (regenerated at publish time)`);
}

const destination = resolve(artifactsDir, destinationName);
if (resolve(source) !== destination) {
  copyFileSync(source, destination);
}
if (!statSync(destination).isFile() || statSync(destination).size === 0) {
  fail(`Staged artifact is missing or empty: ${destination}`);
}
console.log(`Staged ${platform} artifact: ${destination}`);

const signatureSource = `${source}.sig`;
const signatureDestination = resolve(artifactsDir, `${destinationName}.sig`);
const signingRequested = Boolean(
  (process.env.TAURI_SIGNING_PRIVATE_KEY || '').trim(),
);
if (existsSync(signatureSource)) {
  try {
    validateUpdaterSignature(
      readFileSync(signatureSource, 'utf8'),
      specs.version,
      `${basename(signatureSource)}`,
      { data: readFileSync(source) },
    );
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
  if (resolve(signatureSource) !== signatureDestination) {
    copyFileSync(signatureSource, signatureDestination);
  }
  // Re-verify the copied file and installer bytes in place so a truncated or
  // mismatched copy is never staged.
  try {
    validateUpdaterSignature(
      readFileSync(signatureDestination, 'utf8'),
      specs.version,
      `${basename(signatureDestination)}`,
      { data: readFileSync(destination) },
    );
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
  console.log(`Staged updater signature: ${signatureDestination}`);
} else if (signingRequested) {
  fail(
    `TAURI_SIGNING_PRIVATE_KEY is set but no updater signature was produced for ${source}. Ensure the build enables createUpdaterArtifacts and uses the matching signing key.`,
  );
} else {
  // Never leave a signature from an earlier signed build next to an unsigned
  // installer that replaced it.
  if (existsSync(signatureDestination)) {
    rmSync(signatureDestination, { force: true });
    console.log(`Removed stale updater signature: ${signatureDestination}`);
  }
  console.log(
    `No updater signature for ${destinationName} (unsigned local/CI build). Release builds must sign with Tauri signing secrets.`,
  );
}

try {
  const result = writeChecksums(artifactsDir, {
    specs,
    requireAll: false,
    strict: false,
  });
  console.log(
    `Wrote and verified ${result.output} (${result.artifactNames.length} file(s))`,
  );
} catch (error) {
  fail(error instanceof Error ? error.message : String(error));
}
