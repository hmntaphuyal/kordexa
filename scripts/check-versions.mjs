#!/usr/bin/env node
// Verifies that every release-bearing version field matches, and optionally
// that a release tag (for example v0.1.0) matches the project version.

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const semverPattern =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

function fail(message) {
  console.error(`Version check failed: ${message}`);
  process.exit(1);
}

function readJson(path) {
  return JSON.parse(readFileSync(resolve(root, path), 'utf8'));
}

function cargoPackageVersion(toml) {
  // The first [package] table in Cargo.toml defines the Kordexa crate.
  const packageSection = toml.match(/(?:^|\n)\[package\]\s*([\s\S]*?)(?=\n\[|$)/);
  if (!packageSection) {
    fail('could not find [package] in src-tauri/Cargo.toml');
  }
  const version = packageSection[1].match(/^version\s*=\s*"([^"]+)"/m);
  if (!version) {
    fail('could not find package version in src-tauri/Cargo.toml');
  }
  return version[1];
}

function cargoLockVersion(lock) {
  const pattern = /\[\[package\]\]\s*\nname\s*=\s*"kordexa"\s*\nversion\s*=\s*"([^"]+)"/m;
  const match = lock.match(pattern);
  if (!match) {
    fail('could not find the kordexa package in src-tauri/Cargo.lock');
  }
  return match[1];
}

const packageJson = readJson('package.json');
const packageLock = readJson('package-lock.json');
const tauriConf = readJson('src-tauri/tauri.conf.json');
const cargoToml = readFileSync(resolve(root, 'src-tauri/Cargo.toml'), 'utf8');
const cargoLock = readFileSync(resolve(root, 'src-tauri/Cargo.lock'), 'utf8');

const versions = {
  'package.json': packageJson.version,
  'package-lock.json': packageLock.packages?.['']?.version,
  'src-tauri/Cargo.toml': cargoPackageVersion(cargoToml),
  'src-tauri/Cargo.lock': cargoLockVersion(cargoLock),
  'src-tauri/tauri.conf.json': tauriConf.version,
};

const version = versions['package.json'];
if (!version || !semverPattern.test(version)) {
  fail(`package.json version is not valid SemVer: ${String(version)}`);
}

for (const [file, value] of Object.entries(versions)) {
  if (value !== version) {
    fail(`${file} has version ${String(value)}, expected ${version}`);
  }
}

const tagIndex = process.argv.indexOf('--tag');
// Only infer a release tag from GitHub Actions metadata when the workflow is
// actually running for a tag. GITHUB_REF_NAME is also set to the branch name
// on branch pushes and pull requests.
const inferredTag =
  process.env.GITHUB_REF_TYPE === 'tag' ? process.env.GITHUB_REF_NAME : undefined;
const rawTag = tagIndex >= 0 ? process.argv[tagIndex + 1] : inferredTag;
if (rawTag) {
  const normalizedTag = rawTag.replace(/^v/, '');
  if (!/^v?\d+\.\d+\.\d+/.test(rawTag)) {
    fail(`release tag must look like v<semver>, got ${rawTag}`);
  }
  if (normalizedTag !== version) {
    fail(`release tag ${rawTag} does not match project version ${version}`);
  }
  console.log(`Tag ${rawTag} matches project version ${version}.`);
}

console.log(
  `Versions are consistent at ${version}:\n${Object.entries(versions)
    .map(([file, value]) => `  ${file}: ${value}`)
    .join('\n')}`,
);
