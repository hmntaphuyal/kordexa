#!/usr/bin/env node
// Validates that a release artifact directory contains only expected Kordexa
// release files, no unrelated files, and (unless --allow-partial is given)
// every expected installer for the current project version. With --release it
// additionally requires all updater signatures and update-manifest.json and
// validates their contents against the current version.

import { existsSync, lstatSync, readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  CHECKSUM_FILE,
  REPO_ROOT,
  releaseArtifactSpecs,
  validateUpdateManifest,
  validateUpdaterSignature,
} from './lib/release-artifacts.mjs';

const args = process.argv.slice(2);
const allowPartial = args.includes('--allow-partial');
const requireRelease = args.includes('--release');
const positional = args.filter((arg) => !arg.startsWith('--'));
const directory = resolve(REPO_ROOT, positional[0] ?? 'artifacts');

function fail(message) {
  console.error(`Artifact validation failed: ${message}`);
  process.exit(1);
}

const specs = releaseArtifactSpecs(REPO_ROOT);
const expectedNames = specs.artifacts.map((artifact) => artifact.name);
const allowedNames = [
  ...specs.expectedReleaseNames,
  CHECKSUM_FILE,
];

let entries;
try {
  entries = readdirSync(directory);
} catch (error) {
  fail(`cannot read ${directory}: ${error instanceof Error ? error.message : String(error)}`);
}

const unexpected = entries.filter((name) => !allowedNames.includes(name));
if (unexpected.length > 0) {
  fail(`unexpected entry/entries in ${directory}: ${unexpected.join(', ')}`);
}

function requireRegularFile(name) {
  const path = resolve(directory, name);
  let status;
  try {
    status = lstatSync(path);
  } catch (error) {
    if (error && typeof error === 'object' && 'code' in error && error.code === 'ENOENT') {
      return false;
    }
    throw error;
  }
  if (!status.isFile()) {
    fail(`${path} is not a regular file`);
  }
  if (status.size === 0) {
    fail(`${path} is empty`);
  }
  return true;
}

const present = [];
const missing = [];
for (const name of expectedNames) {
  if (requireRegularFile(name)) {
    present.push(name);
  } else {
    missing.push(name);
  }
}

if (present.length === 0) {
  fail(`no expected release artifacts found in ${directory}`);
}
if (!allowPartial && missing.length > 0) {
  fail(`missing expected release artifact(s): ${missing.join(', ')}`);
}

const missingSignatures = [];
for (const artifact of specs.artifacts) {
  const signatureName = artifact.signatureName;
  if (!existsSync(resolve(directory, signatureName))) {
    missingSignatures.push(signatureName);
    continue;
  }
  if (!requireRegularFile(signatureName)) {
    continue;
  }
  try {
    const signatureText = readFileSync(resolve(directory, signatureName), 'utf8');
    validateUpdaterSignature(signatureText, specs.version, signatureName);
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
}

const manifestPath = resolve(directory, specs.manifestName);
const manifestPresent = existsSync(manifestPath);
if (manifestPresent) {
  if (!requireRegularFile(specs.manifestName)) {
    fail(`${manifestPath} is empty`);
  }
  try {
    const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
    validateUpdateManifest(manifest, specs, {
      repository: process.env.GITHUB_REPOSITORY || 'hmntaphuyal/kordexa',
      tag: process.env.RELEASE_TAG || `v${specs.version}`,
    });
  } catch (error) {
    fail(`invalid ${specs.manifestName}: ${error instanceof Error ? error.message : String(error)}`);
  }
}

if (requireRelease) {
  if (missing.length > 0) {
    fail(`missing expected release artifact(s): ${missing.join(', ')}`);
  }
  if (missingSignatures.length > 0) {
    fail(`missing updater signature file(s): ${missingSignatures.join(', ')}`);
  }
  if (!manifestPresent) {
    fail(`missing ${specs.manifestName}`);
  }
}

console.log(
  `Artifact validation passed in ${directory} (${present.length}/${expectedNames.length} installers${
    requireRelease ? ', signatures and update-manifest.json verified' : ''
  }):\n${present.map((name) => `  ${name}`).join('\n')}`,
);
