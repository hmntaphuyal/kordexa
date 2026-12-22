#!/usr/bin/env node
// Validates that a release artifact directory contains only expected Kordexa
// release filenames, no unrelated files, and (unless --allow-partial is given)
// every expected installer for the current project version.

import { lstatSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  CHECKSUM_FILE,
  REPO_ROOT,
  releaseArtifactSpecs,
} from './lib/release-artifacts.mjs';

const args = process.argv.slice(2);
const allowPartial = args.includes('--allow-partial');
const positional = args.filter((arg) => !arg.startsWith('--'));
const directory = resolve(REPO_ROOT, positional[0] ?? 'artifacts');

function fail(message) {
  console.error(`Artifact validation failed: ${message}`);
  process.exit(1);
}

const specs = releaseArtifactSpecs(REPO_ROOT);
const expectedNames = specs.artifacts.map((artifact) => artifact.name);

let entries;
try {
  entries = readdirSync(directory);
} catch (error) {
  fail(`cannot read ${directory}: ${error instanceof Error ? error.message : String(error)}`);
}

const unexpected = entries.filter(
  (name) => name !== CHECKSUM_FILE && !expectedNames.includes(name),
);
if (unexpected.length > 0) {
  fail(`unexpected entry/entries in ${directory}: ${unexpected.join(', ')}`);
}

const present = [];
const missing = [];
for (const name of expectedNames) {
  const path = resolve(directory, name);
  try {
    const status = lstatSync(path);
    if (!status.isFile()) {
      fail(`${path} is not a regular file`);
    }
    if (status.size === 0) {
      fail(`${path} is empty`);
    }
    present.push(name);
  } catch (error) {
    if (error && typeof error === 'object' && 'code' in error && error.code === 'ENOENT') {
      missing.push(name);
    } else {
      throw error;
    }
  }
}

if (present.length === 0) {
  fail(`no expected release artifacts found in ${directory}`);
}
if (!allowPartial && missing.length > 0) {
  fail(`missing expected release artifact(s): ${missing.join(', ')}`);
}

console.log(
  `Artifact validation passed in ${directory} (${present.length}/${expectedNames.length} expected):\n${present
    .map((name) => `  ${name}`)
    .join('\n')}`,
);
