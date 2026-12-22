// Shared release artifact/checksum helpers used by checksums.mjs and
// stage-artifacts.mjs. Only known Kordexa release artifacts for the current
// project version are ever included in SHA256SUMS.txt; unrelated files in the
// output directory are ignored (or rejected with --strict).

import { createHash } from 'node:crypto';
import {
  existsSync,
  lstatSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from 'node:fs';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const CHECKSUM_FILE = 'SHA256SUMS.txt';
export const REPO_ROOT = resolve(fileURLToPath(new URL('../..', import.meta.url)));

function safeFilePart(value, label) {
  if (
    typeof value !== 'string' ||
    value.length === 0 ||
    value.includes('/') ||
    value.includes('\\') ||
    value === '.' ||
    value === '..'
  ) {
    throw new Error(`Invalid or missing ${label}: ${String(value)}`);
  }
  return value;
}

export function releaseArtifactSpecs(root) {
  const packageJson = JSON.parse(readFileSync(resolve(root, 'package.json'), 'utf8'));
  const tauriConfig = JSON.parse(
    readFileSync(resolve(root, 'src-tauri/tauri.conf.json'), 'utf8'),
  );
  const version = safeFilePart(packageJson.version, 'package.json version');
  const rpmRelease = safeFilePart(
    tauriConfig.bundle?.linux?.rpm?.release || '1',
    'RPM release',
  );

  return {
    version,
    rpmRelease,
    artifacts: [
      {
        key: 'deb',
        platform: 'Debian/Ubuntu',
        name: `Kordexa_${version}_amd64.deb`,
      },
      {
        key: 'rpm',
        platform: 'Fedora/RHEL-family',
        name: `Kordexa-${version}-${rpmRelease}.x86_64.rpm`,
      },
      {
        key: 'exe',
        platform: 'Windows',
        name: 'Kordexa-Setup-x64.exe',
      },
    ],
  };
}

export function sha256File(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function isRegularFile(path) {
  try {
    return lstatSync(path).isFile();
  } catch {
    return false;
  }
}

export function checksumContent(directory, artifactNames) {
  const lines = [...artifactNames]
    .sort()
    .map((name) => {
      const path = resolve(directory, name);
      const status = lstatSync(path);
      if (!status.isFile()) {
        throw new Error(`Release artifact is not a regular file: ${path}`);
      }
      return `${sha256File(path)}  ${basename(name)}`;
    });
  return `${lines.join('\n')}\n`;
}

export function writeChecksums(directory, options = {}) {
  const {
    specs = releaseArtifactSpecs(REPO_ROOT),
    requireAll = true,
    strict = false,
  } = options;
  const expectedNames = specs.artifacts.map((artifact) => artifact.name);
  if (new Set(expectedNames).size !== expectedNames.length) {
    throw new Error('Expected release artifact names must be unique.');
  }

  const missing = expectedNames.filter(
    (name) => !isRegularFile(resolve(directory, name)),
  );
  const present = expectedNames.filter((name) =>
    isRegularFile(resolve(directory, name)),
  );

  if (requireAll && missing.length > 0) {
    throw new Error(
      `Missing expected release artifact(s) in ${directory}: ${missing.join(', ')}`,
    );
  }
  if (!requireAll && present.length === 0) {
    throw new Error(
      `No expected release artifacts found in ${directory}. Expected one of: ${expectedNames.join(', ')}`,
    );
  }

  if (strict && existsSync(directory)) {
    const unexpected = readdirSync(directory).filter(
      (name) => name !== CHECKSUM_FILE && !expectedNames.includes(name),
    );
    if (unexpected.length > 0) {
      throw new Error(
        `Unexpected entry/entries in release artifact directory ${directory}: ${unexpected.join(', ')}`,
      );
    }
  }

  const output = resolve(directory, CHECKSUM_FILE);
  const content = checksumContent(directory, present);
  writeFileSync(output, content);

  // Verify the file we just wrote by re-reading it and re-hashing every entry.
  const written = readFileSync(output, 'utf8');
  if (written !== content) {
    throw new Error(
      `Checksum verification failed: ${output} content changed while writing.`,
    );
  }
  const lines = written.trimEnd().split('\n');
  if (lines.length !== present.length) {
    throw new Error(
      `Checksum verification failed: unexpected entry count in ${output}.`,
    );
  }
  const seen = new Set();
  for (const line of lines) {
    const match = /^([0-9a-f]{64})  ([^/\s]+)$/.exec(line);
    if (!match) {
      throw new Error(
        `Checksum verification failed: malformed line in ${output}: ${line}`,
      );
    }
    const [, digest, name] = match;
    if (!present.includes(name) || seen.has(name)) {
      throw new Error(
        `Checksum verification failed: unexpected or duplicate entry ${name}.`,
      );
    }
    seen.add(name);
    if (sha256File(resolve(directory, name)) !== digest) {
      throw new Error(`Checksum verification failed: hash mismatch for ${name}.`);
    }
  }
  if (seen.size !== present.length) {
    throw new Error(`Checksum verification failed: missing entries in ${output}.`);
  }

  return { output, artifactNames: present, missing };
}
