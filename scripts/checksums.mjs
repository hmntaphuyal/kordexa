#!/usr/bin/env node
// Writes SHA256SUMS.txt for all files in a directory (default: artifacts).

import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const directory = resolve(root, process.argv[2] ?? 'artifacts');
const files = readdirSync(directory)
  .filter((name) => name !== 'SHA256SUMS.txt')
  .map((name) => resolve(directory, name))
  .filter((path) => statSync(path).isFile())
  .sort();

if (files.length === 0) {
  console.error(`No release artifacts found in ${directory}.`);
  process.exit(1);
}

const lines = files.map((path) => {
  const digest = createHash('sha256').update(readFileSync(path)).digest('hex');
  return `${digest}  ${basename(path)}`;
});
const output = resolve(directory, 'SHA256SUMS.txt');
writeFileSync(output, `${lines.join('\n')}\n`);
console.log(`Wrote ${output}`);
