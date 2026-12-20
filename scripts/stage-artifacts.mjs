#!/usr/bin/env node
// Copies a built installer into artifacts/ using the public release filename
// and regenerates artifacts/SHA256SUMS.txt from every staged artifact.

import { createHash } from 'node:crypto';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const platform = process.argv[2];
if (platform !== 'linux' && platform !== 'windows') {
  console.error('Usage: node scripts/stage-artifacts.mjs <linux|windows>');
  process.exit(1);
}

const packageJson = JSON.parse(readFileSync(resolve(root, 'package.json'), 'utf8'));
const version = packageJson.version;
const artifactsDir = resolve(root, 'artifacts');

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

let source;
let destinationName;
const targetRoots = [
  resolve(root, 'src-tauri/target'),
  resolve(root, 'src-tauri/target/x86_64-pc-windows-msvc'),
];

if (platform === 'linux') {
  const candidates = targetRoots
    .map((dir) => newest(findFiles(resolve(dir, 'release/bundle/deb'), '.deb')))
    .filter(Boolean);
  source = newest(candidates);
  if (!source) {
    console.error('No Debian package found under src-tauri/target/release/bundle/deb.');
    process.exit(1);
  }
  const name = basename(source);
  destinationName = name.startsWith('Kordexa_') ? name : `Kordexa_${version}_amd64.deb`;
} else {
  const candidates = targetRoots
    .map((dir) => newest(findFiles(resolve(dir, 'release/bundle/nsis'), '.exe')))
    .filter(Boolean);
  source = newest(candidates);
  if (!source) {
    console.error('No NSIS installer found under a release bundle/nsis directory.');
    process.exit(1);
  }
  destinationName = 'Kordexa-Setup-x64.exe';
}

mkdirSync(artifactsDir, { recursive: true });
const destination = resolve(artifactsDir, destinationName);
if (resolve(source) !== destination) {
  copyFileSync(source, destination);
}
console.log(`Staged ${platform} artifact: ${destination}`);

const staged = readdirSync(artifactsDir)
  .filter((name) => name !== 'SHA256SUMS.txt')
  .map((name) => resolve(artifactsDir, name))
  .filter((path) => statSync(path).isFile())
  .sort();

const checksumLines = staged.map((path) => {
  const hash = createHash('sha256').update(readFileSync(path)).digest('hex');
  return `${hash}  ${basename(path)}`;
});
const checksumPath = resolve(artifactsDir, 'SHA256SUMS.txt');
writeFileSync(checksumPath, `${checksumLines.join('\n')}\n`);
console.log(`Wrote ${checksumPath}`);
