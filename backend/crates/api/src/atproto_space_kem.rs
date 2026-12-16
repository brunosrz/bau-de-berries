//! AT Protocol space synchronization KEM, RFC 9180 export-only P-256 suite.
//! Each sender must generate a fresh ephemeral key for every request.
use hmac::{Hmac, Mac};
use p256::{PublicKey, SecretKey, ecdh::diffie_hellman, elliptic_curve::sec1::ToEncodedPoint};
use sha2::Sha256;

const KEM: &[u8] = b"KEM\x00\x10";
const SUITE: &[u8] = b"HPKE\x00\x10\x00\x01\xff\xff";

fn extract(id: &[u8], salt: &[u8], label: &[u8], input: &[u8]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(salt).expect("HMAC accepts any key");
    for part in [b"HPKE-v1".as_slice(), id, label, input] {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

// All exports in this suite are exactly one SHA-256 block.
fn expand(id: &[u8], prk: &[u8], label: &[u8], info: &[u8]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(prk).expect("HMAC accepts any key");
    for part in [b"\x00\x20".as_slice(), b"HPKE-v1", id, label, info, b"\x01"] {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

fn derive(dh: &[u8], enc: &[u8], recipient: &[u8]) -> [u8; 32] {
    let prk = extract(KEM, &[], b"eae_prk", dh);
    let kem = expand(KEM, &prk, b"shared_secret", &[enc, recipient].concat());
    let context = [
        &[0u8][..],
        &extract(SUITE, &[], b"psk_id_hash", &[]),
        &extract(SUITE, &[], b"info_hash", b"atproto-mac"),
    ]
    .concat();
    let secret = extract(SUITE, &kem, b"secret", &[]);
    let exporter = expand(SUITE, &secret, b"exp", &context);
    expand(SUITE, &exporter, b"sec", &[])
}

pub fn public_did(key: &PublicKey) -> String {
    let point = key.to_encoded_point(true);
    let bytes = [b"\x80\x24".as_slice(), point.as_bytes()].concat();
    format!(
        "did:key:{}",
        multibase::encode(multibase::Base::Base58Btc, bytes)
    )
}

pub fn parse_did(did: &str) -> Option<PublicKey> {
    let encoded = did.strip_prefix("did:key:")?;
    let (base, bytes) = multibase::decode(encoded).ok()?;
    if base != multibase::Base::Base58Btc || !bytes.starts_with(&[0x80, 0x24]) {
        return None;
    }
    let key = PublicKey::from_sec1_bytes(&bytes[2..]).ok()?;
    (public_did(&key) == did).then_some(key)
}

pub fn encapsulate(ephemeral: &SecretKey, recipient: &PublicKey) -> (String, [u8; 32]) {
    let enc = ephemeral.public_key();
    let dh = diffie_hellman(ephemeral.to_nonzero_scalar(), recipient.as_affine());
    let secret = derive(
        dh.raw_secret_bytes(),
        enc.to_encoded_point(false).as_bytes(),
        recipient.to_encoded_point(false).as_bytes(),
    );
    (public_did(&enc), secret)
}

pub fn decapsulate(recipient: &SecretKey, key_share: &str) -> Option<[u8; 32]> {
    let enc = parse_did(key_share)?;
    let dh = diffie_hellman(recipient.to_nonzero_scalar(), enc.as_affine());
    Some(derive(
        dh.raw_secret_bytes(),
        enc.to_encoded_point(false).as_bytes(),
        recipient.public_key().to_encoded_point(false).as_bytes(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interoperable_p256_export() {
        let mut a = [0u8; 32];
        a[31] = 1;
        let mut b = [0u8; 32];
        b[31] = 2;
        let a = SecretKey::from_slice(&a).unwrap();
        let b = SecretKey::from_slice(&b).unwrap();
        let (share, secret) = encapsulate(&a, &b.public_key());
        // Independently computed with Node crypto ECDH and RFC 9180 HKDF.
        assert_eq!(
            secret,
            [
                0xcd, 0x66, 0x60, 0xad, 0x07, 0xca, 0xbd, 0xb1, 0x5c, 0x42, 0x2a, 0x2a, 0x73, 0x8e,
                0x23, 0x40, 0xf9, 0xd7, 0xc8, 0x03, 0xbe, 0xff, 0xbb, 0x83, 0x6b, 0x48, 0x56, 0x95,
                0x9a, 0x46, 0xeb, 0x90
            ]
        );
        assert_eq!(decapsulate(&b, &share), Some(secret));
        assert!(decapsulate(&b, "did:key:invalid").is_none());
        assert_ne!(decapsulate(&a, &share), Some(secret));
    }
}

/// Issue a short-lived delegation bound to a specific space host.
pub fn delegation_token(
    key: &k256::ecdsa::SigningKey,
    issuer: &str,
    space: &str,
    authority: &str,
    now: u64,
    jti: &str,
) -> Option<String> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    if !issuer.starts_with("did:") || !authority.starts_with("did:") || jti.is_empty() {
        return None;
    }
    let header = URL_SAFE_NO_PAD
        .encode(br##"{"alg":"ES256K","typ":"atproto-space-delegation+jwt","kid":"#atproto"}"##);
    let claims = serde_json::json!({
        "iss":issuer, "sub":space, "aud":format!("{authority}#atproto_pds"),
        "iat":now, "exp":now.checked_add(60)?, "jti":jti,
    });
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).ok()?);
    let input = format!("{header}.{payload}");
    let signature = crate::atproto_crypto::sign_commit(key, input.as_bytes());
    Some(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}
