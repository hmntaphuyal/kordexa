// Shared release artifact/checksum helpers used by checksums.mjs and
// stage-artifacts.mjs. Only known Kordexa release artifacts for the current
// project version are ever included in SHA256SUMS.txt; unrelated files in the
// output directory are ignored (or rejected with --strict).

import { createHash, createPublicKey, verify as verifySignature } from 'node:crypto';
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
export const UPDATE_MANIFEST_FILE = 'update-manifest.json';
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

  const artifacts = [
    {
      key: 'deb',
      platform: 'Debian/Ubuntu',
      name: `Kordexa_${version}_amd64.deb`,
      updaterTarget: 'linux-x86_64-deb',
    },
    {
      key: 'rpm',
      platform: 'Fedora/RHEL-family',
      name: `Kordexa-${version}-${rpmRelease}.x86_64.rpm`,
      updaterTarget: 'linux-x86_64-rpm',
    },
    {
      key: 'exe',
      platform: 'Windows',
      name: 'Kordexa-Setup-x64.exe',
      updaterTarget: 'windows-x86_64-nsis',
    },
  ].map((artifact) => ({
    ...artifact,
    signatureName: `${artifact.name}.sig`,
  }));

  return {
    version,
    rpmRelease,
    artifacts,
    manifestName: UPDATE_MANIFEST_FILE,
    signatureNames: artifacts.map((artifact) => artifact.signatureName),
    expectedReleaseNames: [
      ...artifacts.map((artifact) => artifact.name),
      ...artifacts.map((artifact) => artifact.signatureName),
      UPDATE_MANIFEST_FILE,
    ],
  };
}

const ED25519_SPKI_PREFIX = Buffer.from('302a300506032b6570032100', 'hex');

function decodeStrictBase64(value, label) {
  if (
    typeof value !== 'string' ||
    value.length === 0 ||
    !/^[A-Za-z0-9+/]+={0,2}$/.test(value)
  ) {
    throw new Error(`${label} is not valid base64.`);
  }
  const decoded = Buffer.from(value, 'base64');
  if (decoded.length === 0) {
    throw new Error(`${label} decoded to an empty value.`);
  }
  return decoded;
}

/**
 * Loads the embedded Tauri updater public key from tauri.conf.json. Only the
 * public key is present in the repository; the matching private key stays
 * outside Git and is supplied to tagged builds as a GitHub Actions secret.
 */
export function loadUpdaterPublicKey(root = REPO_ROOT) {
  const configPath = resolve(root, 'src-tauri/tauri.conf.json');
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  const encodedKey = config.plugins?.updater?.pubkey;
  if (typeof encodedKey !== 'string' || encodedKey.trim().length === 0) {
    throw new Error('tauri.conf.json does not embed an updater public key.');
  }
  const keyText = Buffer.from(encodedKey.trim(), 'base64').toString('utf8');
  const keyLine = keyText
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find((line) => line.length > 0 && !line.startsWith('untrusted comment:'));
  if (!keyLine) {
    throw new Error('Embedded updater public key is missing its base64 key line.');
  }
  const keyBin = decodeStrictBase64(keyLine, 'Embedded updater public key');
  if (keyBin.length !== 42) {
    throw new Error(
      `Embedded updater public key must decode to 42 bytes; got ${keyBin.length}.`,
    );
  }
  const algorithm = keyBin.subarray(0, 2).toString('ascii');
  if (algorithm !== 'Ed' && algorithm !== 'ED') {
    throw new Error(`Unsupported updater public key algorithm: ${algorithm}.`);
  }
  return {
    keyId: keyBin.subarray(2, 10),
    keyObject: createPublicKey({
      key: Buffer.concat([
        ED25519_SPKI_PREFIX,
        keyBin.subarray(10, 42),
      ]),
      format: 'der',
      type: 'spki',
    }),
  };
}

/**
 * Validates a Tauri updater `.sig` file (or manifest signature value). Tauri
 * writes a base64 minisign signature whose decoded trusted comment embeds the
 * signed application version (required by `requireSignedVersion`). The
 * signature and global trusted-comment signature are verified against the
 * embedded updater public key; when `data` is supplied, the exact package
 * bytes are verified too.
 */
export function validateUpdaterSignature(signatureText, version, label = 'signature', options = {}) {
  if (typeof signatureText !== 'string' || signatureText.trim().length === 0) {
    throw new Error(`${label} is empty.`);
  }
  const compact = signatureText.trim();
  if (compact.length > 4096) {
    throw new Error(`${label} is unexpectedly large.`);
  }
  const decoded = decodeStrictBase64(compact, label).toString('utf8');
  const lines = decoded.replace(/\r\n/g, '\n').trimEnd().split('\n');
  if (
    lines.length !== 4 ||
    !lines[0].startsWith('untrusted comment: signature from tauri') ||
    !lines[2].startsWith('trusted comment: ')
  ) {
    throw new Error(`${label} is not a Tauri minisign signature.`);
  }

  const signatureBin = decodeStrictBase64(lines[1], `${label} signature line`);
  if (signatureBin.length !== 74) {
    throw new Error(`${label} signature line must decode to 74 bytes.`);
  }
  const algorithm = signatureBin.subarray(0, 2).toString('ascii');
  if (algorithm !== 'ED' && algorithm !== 'Ed') {
    throw new Error(`${label} uses an unsupported minisign algorithm.`);
  }
  const keyId = signatureBin.subarray(2, 10);
  const signature = signatureBin.subarray(10, 74);
  const globalSignature = decodeStrictBase64(
    lines[3],
    `${label} global signature line`,
  );
  if (globalSignature.length !== 64) {
    throw new Error(`${label} global signature must decode to 64 bytes.`);
  }

  const trustedComment = lines[2].slice('trusted comment: '.length);
  const versionToken = `version:${version}`;
  if (!trustedComment.split('\t').includes(versionToken)) {
    throw new Error(`${label} is not signed for version ${version}.`);
  }

  const root = options.root ?? REPO_ROOT;
  const publicKey = loadUpdaterPublicKey(root);
  if (!keyId.equals(publicKey.keyId)) {
    throw new Error(
      `${label} was created with a different signing key than the embedded updater public key.`,
    );
  }

  // Verify the global signature over the signature bytes and trusted comment
  // (without the "trusted comment: " prefix) exactly as minisign does.
  const globalPayload = Buffer.concat([
    signature,
    Buffer.from(trustedComment, 'utf8'),
  ]);
  if (!verifySignature(null, globalPayload, publicKey.keyObject, globalSignature)) {
    throw new Error(`${label} trusted comment signature is invalid.`);
  }

  if (options.data !== undefined) {
    if (!Buffer.isBuffer(options.data) && !(options.data instanceof Uint8Array)) {
      throw new Error(`${label} verification data must be a Buffer or Uint8Array.`);
    }
    const data = Buffer.isBuffer(options.data)
      ? options.data
      : Buffer.from(options.data);
    const signedData =
      algorithm === 'ED'
        ? createHash('blake2b512').update(data).digest()
        : data;
    if (!verifySignature(null, signedData, publicKey.keyObject, signature)) {
      throw new Error(
        `${label} signature does not match the installer bytes (wrong signing key or modified file).`,
      );
    }
  }

  return compact;
}

/**
 * Validates the generated static updater manifest consumed by
 * tauri-plugin-updater. Every platform must point at the expected HTTPS
 * GitHub Release asset and carry a matching signed version.
 */
export function validateUpdateManifest(manifest, specs, options = {}) {
  const {
    repository = 'hmntaphuyal/kordexa',
    tag = `v${specs.version}`,
    root = REPO_ROOT,
    directory = null,
  } = options;
  if (!manifest || typeof manifest !== 'object' || Array.isArray(manifest)) {
    throw new Error('Update manifest must be a JSON object.');
  }
  if (manifest.version !== specs.version) {
    throw new Error(
      `Update manifest version ${JSON.stringify(manifest.version)} does not match project version ${specs.version}.`,
    );
  }
  if (typeof manifest.notes !== 'string' || manifest.notes.trim().length === 0) {
    throw new Error('Update manifest notes must be a non-empty string.');
  }
  if (
    typeof manifest.pub_date !== 'string' ||
    Number.isNaN(Date.parse(manifest.pub_date))
  ) {
    throw new Error('Update manifest pub_date must be an ISO-8601 timestamp.');
  }
  const platforms = manifest.platforms;
  if (!platforms || typeof platforms !== 'object' || Array.isArray(platforms)) {
    throw new Error('Update manifest platforms must be an object.');
  }
  const expectedTargets = specs.artifacts.map((artifact) => artifact.updaterTarget).sort();
  const actualTargets = Object.keys(platforms).sort();
  if (JSON.stringify(actualTargets) !== JSON.stringify(expectedTargets)) {
    throw new Error(
      `Update manifest platforms mismatch. Expected ${expectedTargets.join(', ')}; found ${actualTargets.join(', ')}.`,
    );
  }
  for (const artifact of specs.artifacts) {
    const entry = platforms[artifact.updaterTarget];
    if (!entry || typeof entry !== 'object' || Array.isArray(entry)) {
      throw new Error(`Missing updater manifest entry for ${artifact.updaterTarget}.`);
    }
    const expectedUrl = `https://github.com/${repository}/releases/download/${tag}/${artifact.name}`;
    if (entry.url !== expectedUrl) {
      throw new Error(
        `Updater manifest URL for ${artifact.updaterTarget} must be ${expectedUrl}.`,
      );
    }
    const manifestSignature = validateUpdaterSignature(
      entry.signature,
      specs.version,
      `Updater manifest signature for ${artifact.updaterTarget}`,
      { root },
    );
    if (entry.signature !== manifestSignature) {
      throw new Error(
        `Updater manifest signature for ${artifact.updaterTarget} must not contain surrounding whitespace.`,
      );
    }
    if (directory) {
      const installerPath = resolve(directory, artifact.name);
      const signaturePath = resolve(directory, artifact.signatureName);
      if (!isRegularFile(installerPath)) {
        throw new Error(`Missing installer for updater manifest: ${installerPath}`);
      }
      if (!isRegularFile(signaturePath)) {
        throw new Error(`Missing updater signature: ${signaturePath}`);
      }
      const fileSignature = validateUpdaterSignature(
        readFileSync(signaturePath, 'utf8'),
        specs.version,
        artifact.signatureName,
        { root, data: readFileSync(installerPath) },
      );
      if (manifestSignature !== fileSignature) {
        throw new Error(
          `Updater manifest signature for ${artifact.updaterTarget} does not match ${artifact.signatureName}.`,
        );
      }
    }
  }
  return true;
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
    includeOptional = true,
  } = options;
  const expectedNames = specs.artifacts.map((artifact) => artifact.name);
  const optionalNames = includeOptional
    ? [...specs.signatureNames, specs.manifestName]
    : [];
  const allKnownNames = [...expectedNames, ...optionalNames];
  if (new Set(allKnownNames).size !== allKnownNames.length) {
    throw new Error('Expected release artifact names must be unique.');
  }

  const missing = expectedNames.filter(
    (name) => !isRegularFile(resolve(directory, name)),
  );
  const presentRequired = expectedNames.filter((name) =>
    isRegularFile(resolve(directory, name)),
  );
  const presentOptional = optionalNames.filter((name) =>
    isRegularFile(resolve(directory, name)),
  );
  const present = [...presentRequired, ...presentOptional];

  if (requireAll && missing.length > 0) {
    throw new Error(
      `Missing expected release artifact(s) in ${directory}: ${missing.join(', ')}`,
    );
  }
  if (!requireAll && presentRequired.length === 0) {
    throw new Error(
      `No expected release artifacts found in ${directory}. Expected one of: ${expectedNames.join(', ')}`,
    );
  }

  if (strict && existsSync(directory)) {
    const unexpected = readdirSync(directory).filter(
      (name) => name !== CHECKSUM_FILE && !allKnownNames.includes(name),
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
