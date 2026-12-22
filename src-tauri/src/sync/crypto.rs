//! Cryptographic primitives for Kordexa Global Configuration Sync.
//!
//! Uses only well-reviewed, standard RustCrypto crates:
//! - `getrandom` for OS CSPRNG random IDs, salts, and master keys.
//! - `sha2` (SHA-256) for integrity digests and key fingerprints.
//! - `hkdf` (HKDF-SHA256) for domain-separated key derivation.
//! - `hmac` (HMAC-SHA256) for package/version authentication & verification.
//!
//! No custom cryptographic algorithm is implemented. Group secrets live only in
//! the OS credential store via `CredentialStore`, never in SQLite or logs.
//!
//! **Security limitation note:** The offline crate cache available in this build
//! provides symmetric MACs (HMAC-SHA256) and HKDF-SHA256. Asymmetric per-device
//! Ed25519 signatures and TLS 1.3 transport encryption are documented upgrade
//! points in `docs/SYNC_ARCHITECTURE.md` once online crates are enabled.

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::error::AppError;

type HmacSha256 = Hmac<Sha256>;

pub fn random_bytes(len: usize) -> Result<Vec<u8>, AppError> {
    let mut buf = vec![0u8; len];
    getrandom::fill(&mut buf).map_err(|error| {
        AppError::Credential(format!("Secure random generation failed: {error}"))
    })?;
    Ok(buf)
}

pub fn random_hex(bytes: usize) -> Result<String, AppError> {
    Ok(hex::encode(random_bytes(bytes)?))
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// Generates a strong random 256-bit group master secret (hex encoded).
pub fn generate_group_secret() -> Result<String, AppError> {
    random_hex(32)
}

/// Generates a unique 10-character uppercase alphanumeric Group ID starting with `HP-K-`
/// (example: `HP-K-7A9Q2`). Note: Group ID is an identifier, NEVER a password.
pub fn generate_group_id() -> Result<String, AppError> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let bytes = random_bytes(5)?;
    let mut id = String::with_capacity(10);
    id.push_str("HP-K-");
    for b in bytes {
        id.push(ALPHABET[(b as usize) % ALPHABET.len()] as char);
    }
    Ok(id)
}

/// Derives a domain-separated 32-byte key from the group master secret.
pub fn derive_key(
    master_secret: &str,
    group_id: &str,
    purpose: &str,
) -> Result<[u8; 32], AppError> {
    let salt = format!("kordexa-sync-v1:{group_id}");
    let hkdf = Hkdf::<Sha256>::new(Some(salt.as_bytes()), master_secret.as_bytes());
    let mut okm = [0u8; 32];
    hkdf.expand(purpose.as_bytes(), &mut okm)
        .map_err(|_| AppError::Credential("Key derivation failed.".to_string()))?;
    Ok(okm)
}

/// Computes a non-secret fingerprint for display/comparison (safe to store in SQLite).
pub fn key_fingerprint(master_secret: &str, group_id: &str) -> Result<String, AppError> {
    let key = derive_key(master_secret, group_id, "fingerprint")?;
    Ok(sha256_hex(&key)[..16].to_string())
}

/// Computes an HMAC-SHA256 signature over `payload` using a derived signing key.
pub fn sign_payload(
    master_secret: &str,
    group_id: &str,
    key_version: u32,
    payload: &[u8],
) -> Result<String, AppError> {
    let purpose = format!("package-signing:v{key_version}");
    let key = derive_key(master_secret, group_id, &purpose)?;
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&key)
        .map_err(|_| AppError::Credential("Unable to initialize signing key.".to_string()))?;
    mac.update(payload);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

/// Constant-time HMAC-SHA256 verification.
pub fn verify_payload(
    master_secret: &str,
    group_id: &str,
    key_version: u32,
    payload: &[u8],
    expected_signature_hex: &str,
) -> Result<bool, AppError> {
    let expected = match hex::decode(expected_signature_hex) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(false),
    };
    let purpose = format!("package-signing:v{key_version}");
    let key = derive_key(master_secret, group_id, &purpose)?;
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&key)
        .map_err(|_| AppError::Credential("Unable to initialize verification key.".to_string()))?;
    mac.update(payload);
    Ok(mac.verify_slice(&expected).is_ok())
}

/// Signs an arbitrary payload with a domain-separated purpose such as a join request.
pub fn sign_with_purpose(
    master_secret: &str,
    group_id: &str,
    purpose: &str,
    payload: &[u8],
) -> Result<String, AppError> {
    let key = derive_key(master_secret, group_id, purpose)?;
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&key)
        .map_err(|_| AppError::Credential("Unable to initialize signing key.".to_string()))?;
    mac.update(payload);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

/// Constant-time verification for a domain-separated payload signature.
pub fn verify_with_purpose(
    master_secret: &str,
    group_id: &str,
    purpose: &str,
    payload: &[u8],
    expected_signature_hex: &str,
) -> Result<bool, AppError> {
    let expected = match hex::decode(expected_signature_hex) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(false),
    };
    let key = derive_key(master_secret, group_id, purpose)?;
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(&key)
        .map_err(|_| AppError::Credential("Unable to initialize verification key.".to_string()))?;
    mac.update(payload);
    Ok(mac.verify_slice(&expected).is_ok())
}

/// Computes a per-device authentication token bound to `(group_id, member_id, device_id)`.
#[allow(dead_code)]
pub fn derive_device_token(
    master_secret: &str,
    group_id: &str,
    member_id: &str,
    device_id: &str,
) -> Result<String, AppError> {
    let purpose = format!("device-auth:{member_id}:{device_id}");
    Ok(hex::encode(derive_key(master_secret, group_id, &purpose)?))
}

/// Builds a keyring reference for a sync group's master secret.
pub fn group_secret_ref(group_id: &str, key_version: u32) -> String {
    format!("sync-group:{group_id}:v{key_version}")
}
