#!/usr/bin/env node
// Generates and verifies SHA256SUMS.txt for the Kordexa release installers.
// Only the known release artifacts for the current project version are
// included; unrelated files are ignored unless --strict is passed.

import { resolve } from 'node:path';
import {
  CHECKSUM_FILE,
  REPO_ROOT,
  releaseArtifactSpecs,
  writeChecksums,
} from './lib/release-artifacts.mjs';

const args = process.argv.slice(2);
const strict = args.includes('--strict');
const positional = args.filter((arg) => !arg.startsWith('--'));
const directory = resolve(REPO_ROOT, positional[0] ?? 'artifacts');

try {
  const specs = releaseArtifactSpecs(REPO_ROOT);
  const result = writeChecksums(directory, { specs, requireAll: true, strict });
  if (result.missing.length > 0) {
    throw new Error(`Missing expected release artifacts: ${result.missing.join(', ')}`);
  }
  console.log(
    `Wrote and verified ${result.output} for Kordexa ${specs.version}:\n${result.artifactNames
      .sort()
      .map((name) => `  ${name}`)
      .join('\n')}`,
  );
  console.log(`Checksum file: ${resolve(directory, CHECKSUM_FILE)}`);
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
