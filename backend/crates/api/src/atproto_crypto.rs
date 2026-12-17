//! Cryptographic primitives for AT Protocol repository identity and commits.

use hmac::{Hmac, Mac};
use k256::ecdsa::{
    Signature, SigningKey, VerifyingKey,
    signature::{Signer, Verifier},
};
use sha2::Sha256;
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;
const REPOSITORY_KEY_DOMAIN: &[u8] = b"baudeberries-atproto-repo-secp256k1-v1\0";
const SECP256K1_PUB_MULTICODEC: [u8; 2] = [0xe7, 0x01];

#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum AtprotoCryptoError {
    #[error("repository signing secret must contain at least 32 bytes")]
    InvalidSecret,
    #[error("repository DID is invalid")]
    InvalidDid,
    #[error("could not derive a secp256k1 signing key")]
    KeyDerivation,
    #[error("commit signature is invalid")]
    InvalidSignature,
    #[error("commit signature verification key is invalid")]
    InvalidPublicKey,
}

/// Derives a stable per-DID secp256k1 repository key from a protected master secret.
///
/// Keep the input secret outside source control and distinct from user passwords.
pub fn derive_repository_signing_key(
    master_secret: &[u8],
    did: &str,
) -> Result<SigningKey, AtprotoCryptoError> {
    if master_secret.len() < 32 {
        return Err(AtprotoCryptoError::InvalidSecret);
    }
    if !did.starts_with("did:") || did.len() > 2048 || did.chars().any(char::is_control) {
        return Err(AtprotoCryptoError::InvalidDid);
    }

    derive_key_with(|counter| {
        let mut mac = HmacSha256::new_from_slice(master_secret)
            .map_err(|_| AtprotoCryptoError::KeyDerivation)?;
        mac.update(REPOSITORY_KEY_DOMAIN);
        mac.update(did.as_bytes());
        mac.update(&[counter]);
        let seed = mac.finalize().into_bytes();
        Ok(SigningKey::from_slice(&seed).ok())
    })
}

fn derive_key_with(
    mut derive: impl FnMut(u8) -> Result<Option<SigningKey>, AtprotoCryptoError>,
) -> Result<SigningKey, AtprotoCryptoError> {
    for counter in 0_u8..=u8::MAX {
        if let Some(key) = derive(counter)? {
            return Ok(key);
        }
    }
    Err(AtprotoCryptoError::KeyDerivation)
}

/// Signs an unsigned AT Protocol commit's canonical DAG-CBOR bytes.
pub fn sign_commit(key: &SigningKey, unsigned_commit: &[u8]) -> Vec<u8> {
    let signature: Signature = key.sign(unsigned_commit);
    signature.to_bytes().to_vec()
}

/// Verifies a 64-byte secp256k1 signature over canonical commit bytes.
pub fn verify_commit_signature(
    public_key_sec1: &[u8],
    unsigned_commit: &[u8],
    signature: &[u8],
) -> Result<(), AtprotoCryptoError> {
    let public_key = VerifyingKey::from_sec1_bytes(public_key_sec1)
        .map_err(|_| AtprotoCryptoError::InvalidPublicKey)?;
    let signature =
        Signature::from_slice(signature).map_err(|_| AtprotoCryptoError::InvalidSignature)?;
    if signature.normalize_s().is_some() {
        return Err(AtprotoCryptoError::InvalidSignature);
    }
    public_key
        .verify(unsigned_commit, &signature)
        .map_err(|_| AtprotoCryptoError::InvalidSignature)
}

/// Verifies a compact, low-S P-256 signature used by external repositories.
pub fn verify_p256_signature(
    public_key_sec1: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), AtprotoCryptoError> {
    use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
    let key = VerifyingKey::from_sec1_bytes(public_key_sec1)
        .map_err(|_| AtprotoCryptoError::InvalidPublicKey)?;
    let signature =
        Signature::from_slice(signature).map_err(|_| AtprotoCryptoError::InvalidSignature)?;
    if signature.normalize_s().is_some() {
        return Err(AtprotoCryptoError::InvalidSignature);
    }
    key.verify(message, &signature)
        .map_err(|_| AtprotoCryptoError::InvalidSignature)
}

/// Returns the DID Multikey public key (`z` base58btc, secp256k1-pub multicodec).
pub fn repository_public_key_multibase(key: &SigningKey) -> String {
    let mut multicodec_key = SECP256K1_PUB_MULTICODEC.to_vec();
    multicodec_key.extend_from_slice(key.verifying_key().to_encoded_point(true).as_bytes());
    multibase::encode(multibase::Base::Base58Btc, multicodec_key)
}

#[cfg(test)]
mod tests {
    #[test]
    fn key_derivation_retries_and_reports_exhaustion_or_provider_failure() {
        use super::{AtprotoCryptoError, SigningKey, derive_key_with, verify_p256_signature};
        let mut attempts = 0;
        let key = derive_key_with(|counter| {
            attempts += 1;
            Ok((counter == 2).then(|| SigningKey::from_slice(&[1; 32]).unwrap()))
        });
        assert!(key.is_ok());
        assert_eq!(attempts, 3);
        let mut attempts = 0;
        assert!(matches!(
            derive_key_with(|_| {
                attempts += 1;
                Ok(None)
            }),
            Err(AtprotoCryptoError::KeyDerivation)
        ));
        assert_eq!(attempts, 256);
        assert!(matches!(
            derive_key_with(|_| Err(AtprotoCryptoError::KeyDerivation)),
            Err(AtprotoCryptoError::KeyDerivation)
        ));
        assert_eq!(
            verify_p256_signature(&[0; 33], b"message", &[0; 64]),
            Err(AtprotoCryptoError::InvalidPublicKey)
        );
    }
    use super::{
        AtprotoCryptoError, derive_repository_signing_key, repository_public_key_multibase,
        sign_commit, verify_commit_signature,
    };

    // Upstream vectors from Bluesky Social PBC and contributors, MIT.
    // Source: atproto/packages/crypto/tests/signature-fixtures.json at a0c2f47a.
    #[test]
    fn verifies_upstream_signature_vectors_and_rejects_tampering() {
        use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
        use serde::Deserialize;
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Vector {
            algorithm: String,
            public_key_multibase: String,
            message_base64: String,
            signature_base64: String,
            valid_signature: bool,
        }
        let vectors: Vec<Vector> = serde_json::from_str(include_str!(
            "../tests/fixtures/bluesky-signature-fixtures.json"
        ))
        .unwrap();
        assert_eq!(vectors.len(), 6);
        for vector in vectors {
            let (_, key) = multibase::decode(&vector.public_key_multibase).unwrap();
            let message = STANDARD_NO_PAD.decode(&vector.message_base64).unwrap();
            let signature = STANDARD_NO_PAD.decode(&vector.signature_base64).unwrap();
            let verify = |message: &[u8]| match vector.algorithm.as_str() {
                "ES256" => super::verify_p256_signature(&key, message, &signature),
                "ES256K" => verify_commit_signature(&key, message, &signature),
                _ => panic!("unexpected fixture algorithm"),
            };
            assert_eq!(
                verify(&message).is_ok(),
                vector.valid_signature,
                "{} key {:?} signature length {}",
                vector.algorithm,
                &key[..2],
                signature.len()
            );
            let mut altered = message;
            altered.push(0);
            assert!(verify(&altered).is_err());
        }
    }

    #[test]
    fn derives_stable_keys_per_did_and_signs_verifiable_commit_bytes() {
        let did = "did:web:api.baudeberries.com:users:account-a";
        let key = derive_repository_signing_key(&[0x42; 32], did).unwrap();
        let repeated = derive_repository_signing_key(&[0x42; 32], did).unwrap();
        let other_account = derive_repository_signing_key(
            &[0x42; 32],
            "did:web:api.baudeberries.com:users:account-b",
        )
        .unwrap();
        assert_eq!(key.to_bytes(), repeated.to_bytes());
        assert_ne!(key.to_bytes(), other_account.to_bytes());

        let unsigned_commit = b"canonical unsigned commit bytes";
        let signature = sign_commit(&key, unsigned_commit);
        assert_eq!(signature.len(), 64);
        assert_eq!(
            verify_commit_signature(
                key.verifying_key().to_encoded_point(true).as_bytes(),
                unsigned_commit,
                &signature,
            ),
            Ok(())
        );
        assert_eq!(
            verify_commit_signature(
                key.verifying_key().to_encoded_point(true).as_bytes(),
                b"modified commit",
                &signature,
            ),
            Err(AtprotoCryptoError::InvalidSignature)
        );
    }

    #[test]
    fn emits_secp256k1_did_multikey_public_key() {
        let key = derive_repository_signing_key(
            &[0x24; 32],
            "did:web:api.baudeberries.com:users:account-c",
        )
        .unwrap();
        let multibase = repository_public_key_multibase(&key);
        assert!(multibase.starts_with('z'));
        let (_, decoded) = multibase::decode(multibase).unwrap();
        assert_eq!(&decoded[..2], &[0xe7, 0x01]);
        assert_eq!(
            &decoded[2..],
            key.verifying_key().to_encoded_point(true).as_bytes()
        );
    }

    #[test]
    fn rejects_short_secrets_and_invalid_dids() {
        assert!(matches!(
            derive_repository_signing_key(b"short", "did:web:example.com"),
            Err(AtprotoCryptoError::InvalidSecret)
        ));
        assert!(matches!(
            derive_repository_signing_key(&[0; 32], "https://example.com"),
            Err(AtprotoCryptoError::InvalidDid)
        ));
    }
}
