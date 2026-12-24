#!/usr/bin/env node
// Generates the static Tauri updater manifest (update-manifest.json) for a
// signed release from the staged installers and their `.sig` files. The
// manifest points at the exact GitHub Release asset URLs for this tag and is
// validated again by validate-artifacts.mjs --release before publication.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
  REPO_ROOT,
  releaseArtifactSpecs,
  validateUpdateManifest,
  validateUpdaterSignature,
} from './lib/release-artifacts.mjs';

function fail(message) {
  console.error(`Update manifest generation failed: ${message}`);
  process.exit(1);
}

const args = process.argv.slice(2);
let directoryArg = null;
let tagArg = null;
let repository = process.env.GITHUB_REPOSITORY || 'hmntaphuyal/kordexa';
let notesFile = null;
let publishedAt = new Date().toISOString();

for (let index = 0; index < args.length; index += 1) {
  const arg = args[index];
  if (arg === '--tag') {
    tagArg = args[++index];
  } else if (arg === '--repository') {
    repository = args[++index];
  } else if (arg === '--notes-file') {
    notesFile = args[++index];
  } else if (arg === '--published-at') {
    publishedAt = args[++index];
  } else if (!arg.startsWith('--') && directoryArg === null) {
    directoryArg = arg;
  } else {
    fail(`unexpected argument: ${arg}`);
  }
}

if (!repository || !/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repository)) {
  fail(`invalid repository: ${String(repository)}`);
}

const specs = releaseArtifactSpecs(REPO_ROOT);
const tag = tagArg ?? `v${specs.version}`;
if (tag.replace(/^v/, '') !== specs.version) {
  fail(`tag ${tag} does not match project version ${specs.version}`);
}
if (typeof publishedAt !== 'string' || Number.isNaN(Date.parse(publishedAt))) {
  fail(`invalid --published-at timestamp: ${String(publishedAt)}`);
}
const timestamp = new Date(publishedAt).toISOString();
const directory = resolve(REPO_ROOT, directoryArg ?? 'artifacts');

let notes = `Kordexa ${specs.version} is now available.`;
if (notesFile) {
  const source = resolve(REPO_ROOT, notesFile);
  if (!existsSync(source)) {
    fail(`notes file not found: ${source}`);
  }
  notes = readFileSync(source, 'utf8').trim();
}
if (!notes) {
  fail('release notes are empty');
}

const platforms = {};
for (const artifact of specs.artifacts) {
  const installerPath = resolve(directory, artifact.name);
  const signaturePath = resolve(directory, artifact.signatureName);
  if (!existsSync(installerPath)) {
    fail(`missing installer: ${installerPath}`);
  }
  if (!existsSync(signaturePath)) {
    fail(
      `missing updater signature: ${signaturePath} (release builds must be signed with TAURI_SIGNING_PRIVATE_KEY)`,
    );
  }
  let signature;
  try {
    signature = validateUpdaterSignature(
      readFileSync(signaturePath, 'utf8'),
      specs.version,
      artifact.signatureName,
    );
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
  platforms[artifact.updaterTarget] = {
    signature,
    url: `https://github.com/${repository}/releases/download/${tag}/${artifact.name}`,
  };
}

const manifest = {
  version: specs.version,
  notes,
  pub_date: timestamp,
  platforms,
};

try {
  validateUpdateManifest(manifest, specs, { repository, tag });
} catch (error) {
  fail(error instanceof Error ? error.message : String(error));
}

const output = resolve(directory, specs.manifestName);
writeFileSync(output, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`Wrote ${output} for Kordexa ${specs.version} (${tag}):`);
console.log(`  ${Object.keys(platforms).join(', ')}`);
