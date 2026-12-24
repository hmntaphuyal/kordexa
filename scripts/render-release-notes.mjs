#!/usr/bin/env node
// Renders release notes for a tag from docs/release-notes/<tag>.md when present,
// otherwise from docs/release-notes/TEMPLATE.md, and verifies required sections,
// install commands, unsigned-build transparency and checksum/signature wording.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { REPO_ROOT, releaseArtifactSpecs } from './lib/release-artifacts.mjs';

const tag = process.argv[2];
const outputArg = process.argv[3] ?? 'release-notes.md';

function fail(message) {
  console.error(`Release notes error: ${message}`);
  process.exit(1);
}

if (!tag || !/^v\d+\.\d+\.\d+/.test(tag)) {
  fail(`usage: node scripts/render-release-notes.mjs v<version> [output-file]`);
}

const specs = releaseArtifactSpecs(REPO_ROOT);
if (tag.replace(/^v/, '') !== specs.version) {
  fail(`tag ${tag} does not match project version ${specs.version}`);
}

const versionFile = resolve(REPO_ROOT, 'docs/release-notes', `${tag}.md`);
const templateFile = resolve(REPO_ROOT, 'docs/release-notes/TEMPLATE.md');
const source = existsSync(versionFile) ? versionFile : templateFile;
if (!existsSync(source)) {
  fail(`no release notes found at ${versionFile} and no template at ${templateFile}`);
}

const byKey = Object.fromEntries(specs.artifacts.map((artifact) => [artifact.key, artifact.name]));
const replacements = {
  TAG: tag,
  VERSION: specs.version,
  RPM_RELEASE: specs.rpmRelease,
  DEB_NAME: byKey.deb,
  RPM_NAME: byKey.rpm,
  EXE_NAME: byKey.exe,
  DEB_SIG: `${byKey.deb}.sig`,
  RPM_SIG: `${byKey.rpm}.sig`,
  EXE_SIG: `${byKey.exe}.sig`,
  MANIFEST_NAME: specs.manifestName,
};

let notes = readFileSync(source, 'utf8');
for (const [key, value] of Object.entries(replacements)) {
  notes = notes.replaceAll(`{{${key}}}`, value);
}
const unresolved = notes.match(/\{\{[A-Z0-9_]+\}\}/g);
if (unresolved) {
  fail(`unresolved placeholder(s) in ${source}: ${[...new Set(unresolved)].join(', ')}`);
}

const debInstall = `sudo apt install ./${byKey.deb}`;
const rpmInstall = `sudo dnf install ./${byKey.rpm}`;
const checks = [
  ["'## What's New' heading", /^## What's New\s*$/m.test(notes)],
  ["'## Downloads' heading", /^## Downloads\s*$/m.test(notes)],
  [`Debian/Ubuntu install command (${debInstall})`, notes.includes(debInstall)],
  [`RPM-family install command (${rpmInstall})`, notes.includes(rpmInstall)],
  [
    'Windows installer guidance',
    notes.includes(byKey.exe) && /Windows/i.test(notes),
  ],
  ['unsigned-build transparency', /unsigned/i.test(notes)],
  [
    'SHA-256 checksum vs digital-signature explanation',
    /SHA-?256/i.test(notes) && /digital signature/i.test(notes),
  ],
  ['updater manifest mention', notes.includes(specs.manifestName)],
  [
    'signed updater signature explanation',
    /\.sig\b/.test(notes) && /(signed updater|updater signature)/i.test(notes),
  ],
];
const failed = checks.filter(([, ok]) => !ok).map(([label]) => label);
if (failed.length > 0) {
  fail(`release notes ${source} are missing: ${failed.join('; ')}`);
}

const output = resolve(REPO_ROOT, outputArg);
writeFileSync(output, notes);
console.log(`Wrote release notes from ${source} to ${output}`);
