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
    #[test]
    fn rejects_tampered_tokens_and_malformed_mac_parameters() {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        let authority = k256::ecdsa::SigningKey::from_slice(&[3; 32]).unwrap();
        let recipient = SecretKey::from_slice(&[4; 32]).unwrap();
        let kid = public_did(&recipient.public_key());
        let token = space_credential(&authority, "did:example:a", "space", &kid, 10, "id").unwrap();
        let (head, _) = token.rsplit_once('.').unwrap();
        let invalid = format!("{head}.{}", URL_SAFE_NO_PAD.encode([0; 64]));
        assert!(
            verify_token(
                &invalid,
                authority.verifying_key().to_encoded_point(true).as_bytes(),
                false,
                "atproto-space-credential+jwt",
                20
            )
            .is_none()
        );
        let (share, _) = encapsulate(&recipient, &recipient.public_key());
        let params =
            format!("(\"atproto-space-record\";sf);keyid=\"{share}\";tag=\"atproto-space-record\"");
        assert!(record_mac(&format!("sig={params}"), &recipient, "uri", "cid").is_some());
        for accept in [
            format!("BAD={params}"),
            format!("={params}"),
            format!("sig={}", params.replace("tag=", "wrong=")),
        ] {
            assert!(record_mac(&accept, &recipient, "uri", "cid").is_none());
        }
        assert!(derive_kem_key(&[0; 31], "did:example:a").is_none());
        assert!(derive_kem_key(&[0; 32], "not-a-did").is_none());
    }
    use super::*;
    #[test]
    fn rejects_invalid_delegations_credentials_and_signature_parameters() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use p256::ecdsa::{Signature, SigningKey, signature::Signer};
        let authority = k256::ecdsa::SigningKey::from_slice(&[3; 32]).unwrap();
        let syncer = SigningKey::from_slice(&[4; 32]).unwrap();
        let key = SecretKey::from_slice(&[4; 32]).unwrap();
        let kid = public_did(&key.public_key());
        assert!(
            delegation_token(&authority, "invalid", "space", "did:example:a", 10, "id").is_none()
        );
        assert!(
            delegation_token(
                &authority,
                "did:example:a",
                "space",
                "did:example:b",
                u64::MAX,
                "id"
            )
            .is_none()
        );
        assert!(
            space_credential(&authority, "did:example:a", "space", "invalid", 10, "id").is_none()
        );
        assert!(
            space_credential(&authority, "did:example:a", "space", &kid, u64::MAX, "id").is_none()
        );
        let token = space_credential(&authority, "did:example:a", "space", &kid, 10, "id").unwrap();
        let public = authority.verifying_key().to_encoded_point(true);
        assert!(
            verify_token(
                &token,
                public.as_bytes(),
                false,
                "atproto-space-credential+jwt",
                20
            )
            .is_some()
        );
        for invalid in ["", "a.b", "a.b.c.d", &"x".repeat(4097)] {
            assert!(
                verify_token(
                    invalid,
                    public.as_bytes(),
                    false,
                    "atproto-space-credential+jwt",
                    20
                )
                .is_none()
            );
        }
        assert!(verify_token(&token, public.as_bytes(), false, "unknown", 20).is_none());
        let params =
            "(\"authorization\" \"atproto-space-audience\");tag=\"atproto-space-credential\"";
        let base = "\"authorization\": DPoP token\n\"atproto-space-audience\": audience\n\"@signature-params\": ".to_owned() + params;
        let signature: Signature = syncer.sign(base.as_bytes());
        let sig = format!("sig=:{}:", STANDARD.encode(signature.to_bytes()));
        let input = format!("sig={params}");
        assert!(verify_credential_proof(
            "DPoP token",
            "audience",
            &input,
            &sig,
            &kid
        ));
        for (authorization, audience, input, signature, key_id) in [
            (
                "bad\nheader",
                "audience",
                input.as_str(),
                sig.as_str(),
                kid.as_str(),
            ),
            (
                "DPoP token",
                "bad\rheader",
                input.as_str(),
                sig.as_str(),
                kid.as_str(),
            ),
            (
                "DPoP token",
                "audience",
                "missing",
                sig.as_str(),
                kid.as_str(),
            ),
            (
                "DPoP token",
                "audience",
                "BAD=wrong",
                sig.as_str(),
                kid.as_str(),
            ),
            (
                "DPoP token",
                "audience",
                input.as_str(),
                "sig=:invalid:",
                kid.as_str(),
            ),
            (
                "DPoP token",
                "audience",
                input.as_str(),
                sig.as_str(),
                "did:key:invalid",
            ),
            (
                "DPoP changed",
                "audience",
                input.as_str(),
                sig.as_str(),
                kid.as_str(),
            ),
        ] {
            assert!(!verify_credential_proof(
                authorization,
                audience,
                input,
                signature,
                key_id
            ));
        }
    }
    #[test]
    fn rejects_noncanonical_and_invalid_key_shares() {
        let key = SecretKey::from_slice(&[7; 32]).unwrap();
        let did = public_did(&key.public_key());
        assert!(parse_did(&did).is_some());
        for invalid in [
            String::new(),
            "did:key:invalid".to_owned(),
            format!("{did}#fragment"),
            format!("{did} "),
            did.replacen("did:key:", "did:web:", 1),
            format!(
                "did:key:{}",
                multibase::encode(multibase::Base::Base58Btc, [0xed, 0x01, 1, 2])
            ),
        ] {
            assert!(parse_did(&invalid).is_none(), "{invalid}");
            assert!(decapsulate(&key, &invalid).is_none());
        }
    }

    #[test]
    fn commit_mac_binds_repository_space_revision_and_digest() {
        let recipient = SecretKey::from_slice(&[3; 32]).unwrap();
        let ephemeral = SecretKey::from_slice(&[4; 32]).unwrap();
        let (share, _) = encapsulate(&ephemeral, &recipient.public_key());
        let accept = format!(
            "sig=(\"atproto-space-commit\";sf);keyid=\"{share}\";tag=\"atproto-space-commit\""
        );
        let base = commit_mac(
            &accept,
            &recipient,
            "did:example:alice",
            "space",
            "rev",
            &[1; 32],
        )
        .unwrap();
        assert_eq!(
            base,
            commit_mac(
                &accept,
                &recipient,
                "did:example:alice",
                "space",
                "rev",
                &[1; 32]
            )
            .unwrap()
        );
        for (repo, space, rev, digest) in [
            ("did:example:bob", "space", "rev", [1; 32]),
            ("did:example:alice", "other", "rev", [1; 32]),
            ("did:example:alice", "space", "other", [1; 32]),
            ("did:example:alice", "space", "rev", [2; 32]),
        ] {
            assert_ne!(
                base.2,
                commit_mac(&accept, &recipient, repo, space, rev, &digest)
                    .unwrap()
                    .2
            );
        }
        assert!(commit_mac(&accept, &recipient, "bad\"repo", "space", "rev", &[1; 32]).is_none());
        assert!(
            commit_mac(
                &accept.replace("tag=", "wrong="),
                &recipient,
                "repo",
                "space",
                "rev",
                &[1; 32]
            )
            .is_none()
        );
        assert!(
            commit_mac(&accept, &ephemeral, "repo", "space", "rev", &[1; 32])
                .is_some_and(|v| v.2 != base.2)
        );
    }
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

#[derive(serde::Deserialize)]
pub struct SpaceTokenClaims {
    pub iss: String,
    pub sub: String,
    pub aud: Option<String>,
    pub iat: u64,
    pub exp: u64,
    pub jti: String,
    pub cnf: Option<Confirmation>,
}
#[derive(serde::Deserialize)]
pub struct Confirmation {
    pub kid: String,
}

/// Verify a bounded space JWT against the issuer's resolved repository key.
pub fn verify_token(
    token: &str,
    public_key: &[u8],
    p256: bool,
    typ: &str,
    now: u64,
) -> Option<SpaceTokenClaims> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    if token.len() > 4096 {
        return None;
    }
    let mut parts = token.split('.');
    let (header, payload, signature) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let h: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
    if h["alg"] != if p256 { "ES256" } else { "ES256K" }
        || h["typ"] != typ
        || h["kid"] != "#atproto"
    {
        return None;
    }
    let input = format!("{header}.{payload}");
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    if p256 {
        use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
        let key = VerifyingKey::from_sec1_bytes(public_key).ok()?;
        key.verify(input.as_bytes(), &Signature::from_slice(&signature).ok()?)
            .ok()?;
    } else {
        crate::atproto_crypto::verify_commit_signature(public_key, input.as_bytes(), &signature)
            .ok()?;
    }
    let c: SpaceTokenClaims =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    let max_age = match typ {
        "atproto-space-delegation+jwt" => 60,
        "atproto-space-credential+jwt" => 3600,
        _ => return None,
    };
    if !c.iss.starts_with("did:")
        || c.jti.is_empty()
        || c.jti.len() > 128
        || c.exp <= now
        || c.iat > now.saturating_add(5)
        || c.exp <= c.iat
        || c.exp - c.iat > max_age
    {
        return None;
    }
    Some(c)
}

/// Issue an authority-signed credential bound to a syncer's P-256 key.
pub fn space_credential(
    key: &k256::ecdsa::SigningKey,
    authority: &str,
    space: &str,
    key_id: &str,
    now: u64,
    jti: &str,
) -> Option<String> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    parse_did(key_id)?;
    let header = URL_SAFE_NO_PAD
        .encode(br##"{"alg":"ES256K","typ":"atproto-space-credential+jwt","kid":"#atproto"}"##);
    let payload = serde_json::json!({"iss":authority,"sub":space,"cnf":{"kid":key_id},
        "iat":now,"exp":now.checked_add(600)?,"jti":jti});
    let input = format!(
        "{header}.{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).ok()?)
    );
    let signature = crate::atproto_crypto::sign_commit(key, input.as_bytes());
    Some(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// Derive an independent per-account KEM key. The repository signing key is
/// never reused for ECDH.
pub fn derive_kem_key(master: &[u8], did: &str) -> Option<SecretKey> {
    if master.len() < 32
        || !did.starts_with("did:")
        || did.len() > 2048
        || did.chars().any(char::is_control)
    {
        return None;
    }
    for counter in 0u8..=255 {
        let mut mac = Hmac::<Sha256>::new_from_slice(master).ok()?;
        mac.update(b"baudeberries-atproto-space-kem-p256-v1\0");
        mac.update(did.as_bytes());
        mac.update(&[counter]);
        if let Ok(key) = SecretKey::from_slice(&mac.finalize().into_bytes()) {
            return Some(key);
        }
    }
    None
}

/// Verify the RFC 9421 signature proving possession of the credential key.
/// Accept the canonical profile generated by the reference AT Protocol SDK.
pub fn verify_credential_proof(
    authorization: &str,
    audience: &str,
    input: &str,
    signature: &str,
    key_id: &str,
) -> bool {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
    let params = "(\"authorization\" \"atproto-space-audience\");tag=\"atproto-space-credential\"";
    if authorization.contains(['\r', '\n']) || audience.contains(['\r', '\n']) {
        return false;
    }
    let Some((label, actual)) = input.split_once('=') else {
        return false;
    };
    if actual != params
        || label.is_empty()
        || label.len() > 64
        || !label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return false;
    }
    let Some(sig) = signature
        .strip_prefix(&format!("{label}=:"))
        .and_then(|s| s.strip_suffix(':'))
        .and_then(|s| STANDARD.decode(s).ok())
        .and_then(|s| Signature::from_slice(&s).ok())
    else {
        return false;
    };
    let Some(key) = parse_did(key_id)
        .and_then(|k| VerifyingKey::from_sec1_bytes(k.to_encoded_point(true).as_bytes()).ok())
    else {
        return false;
    };
    let base = format!(
        "\"authorization\": {}\n\"atproto-space-audience\": {}\n\"@signature-params\": {params}",
        authorization.trim(),
        audience.trim()
    );
    key.verify(base.as_bytes(), &sig).is_ok()
}

/// Produce the reference SDK's RFC 9421 record MAC headers.
pub fn record_mac(
    accept: &str,
    key: &SecretKey,
    uri: &str,
    cid: &str,
) -> Option<(String, String, String)> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if accept.len() > 1024
        || uri.contains(['"', '\r', '\n', '\\'])
        || cid.contains(['"', '\r', '\n', '\\'])
    {
        return None;
    }
    let (label, params) = accept.split_once('=')?;
    if label.is_empty()
        || label.len() > 64
        || !label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return None;
    }
    let prefix = "(\"atproto-space-record\";sf);keyid=\"";
    let rest = params.strip_prefix(prefix)?;
    let (share, suffix) = rest.split_once('"')?;
    if suffix != ";tag=\"atproto-space-record\"" {
        return None;
    }
    let secret = decapsulate(key, share)?;
    let header = format!("uri=\"{uri}\", cid=\"{cid}\"");
    let base = format!("\"atproto-space-record\";sf: {header}\n\"@signature-params\": {params}");
    let mut mac = Hmac::<Sha256>::new_from_slice(&secret).ok()?;
    mac.update(base.as_bytes());
    Some((
        header,
        format!("{label}={params}"),
        format!("{label}=:{}:", STANDARD.encode(mac.finalize().into_bytes())),
    ))
}

/// AT Protocol space repository set hash (BLAKE3 XOF, 1024 little-endian lanes).
pub struct LtHash([u16; 1024]);

impl Default for LtHash {
    fn default() -> Self {
        Self([0; 1024])
    }
}

impl LtHash {
    pub fn update(&mut self, collection: &str, rkey: &str, cid: &str, remove: bool) {
        let element = format!("{collection}/{rkey}/{cid}");
        self.apply(&element, remove);
    }

    fn apply(&mut self, element: &str, remove: bool) {
        let mut expanded = [0u8; 2048];
        blake3::Hasher::new()
            .update(element.as_bytes())
            .finalize_xof()
            .fill(&mut expanded);
        for (lane, bytes) in self.0.iter_mut().zip(expanded.as_chunks::<2>().0) {
            let value = u16::from_le_bytes([bytes[0], bytes[1]]);
            *lane = if remove {
                lane.wrapping_sub(value)
            } else {
                lane.wrapping_add(value)
            };
        }
    }

    pub fn digest(&self) -> [u8; 32] {
        use sha2::Digest;
        let mut hash = Sha256::new();
        for lane in self.0 {
            hash.update(lane.to_le_bytes());
        }
        hash.finalize().into()
    }
}

#[cfg(test)]
mod lthash_tests {
    use super::LtHash;
    #[test]
    fn matches_reference_and_reverses_updates() {
        let mut vector = LtHash::default();
        vector.apply("one", false);
        vector.apply("two", false);
        let hex = vector
            .digest()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        assert_eq!(
            hex,
            "ae05cb6d224379d9710c290c8529945c5b0e0fde9ead30b9699057ce701c63e7"
        );
        let mut hash = LtHash::default();
        // Reference hashes strings directly. For the record format the same
        // property holds for any collection, key and CID.
        hash.update("com.example.note", "a", "cid-a", false);
        hash.update("com.example.note", "b", "cid-b", false);
        let mut reverse = LtHash::default();
        reverse.update("com.example.note", "b", "cid-b", false);
        reverse.update("com.example.note", "a", "cid-a", false);
        assert_eq!(hash.digest(), reverse.digest());
        hash.update("com.example.note", "a", "cid-a", true);
        hash.update("com.example.note", "b", "cid-b", true);
        assert_eq!(hash.digest(), LtHash::default().digest());
    }
}

/// MAC a space commit using the reference SDK's structured field format.
pub fn commit_mac(
    accept: &str,
    key: &SecretKey,
    repo: &str,
    space: &str,
    rev: &str,
    digest: &[u8; 32],
) -> Option<(String, String, String)> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if accept.len() > 1024
        || [repo, space, rev]
            .iter()
            .any(|v| v.contains(['"', '\r', '\n', '\\']))
    {
        return None;
    }
    let (label, params) = accept.split_once('=')?;
    if label.is_empty()
        || label.len() > 64
        || !label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return None;
    }
    let rest = params.strip_prefix("(\"atproto-space-commit\";sf);keyid=\"")?;
    let (share, suffix) = rest.split_once('"')?;
    if suffix != ";tag=\"atproto-space-commit\"" {
        return None;
    }
    let secret = decapsulate(key, share)?;
    let header = format!(
        "ver=1, repo=\"{repo}\", space=\"{space}\", rev=\"{rev}\", data=:{}:",
        STANDARD.encode(digest)
    );
    let base = format!("\"atproto-space-commit\";sf: {header}\n\"@signature-params\": {params}");
    let mut mac = Hmac::<Sha256>::new_from_slice(&secret).ok()?;
    mac.update(base.as_bytes());
    Some((
        header,
        format!("{label}={params}"),
        format!("{label}=:{}:", STANDARD.encode(mac.finalize().into_bytes())),
    ))
}

#[cfg(test)]
mod token_tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use p256::ecdsa::{Signature, SigningKey, signature::Signer};

    #[test]
    fn verifies_external_p256_delegations_without_algorithm_confusion() {
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let header = URL_SAFE_NO_PAD
            .encode(br##"{"alg":"ES256","typ":"atproto-space-delegation+jwt","kid":"#atproto"}"##);
        let payload = URL_SAFE_NO_PAD.encode(br#"{"iss":"did:example:alice","sub":"at:space/did:example:bob/com.example.group/key","aud":"did:example:bob#atproto_pds","iat":100,"exp":160,"jti":"one"}"#);
        let input = format!("{header}.{payload}");
        let sig: Signature = key.sign(input.as_bytes());
        let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()));
        let public = key.verifying_key().to_encoded_point(true);
        assert!(
            verify_token(
                &token,
                public.as_bytes(),
                true,
                "atproto-space-delegation+jwt",
                120
            )
            .is_some()
        );
        assert!(
            verify_token(
                &token,
                public.as_bytes(),
                false,
                "atproto-space-delegation+jwt",
                120
            )
            .is_none()
        );
        assert!(
            verify_token(
                &token,
                public.as_bytes(),
                true,
                "atproto-space-credential+jwt",
                120
            )
            .is_none()
        );
        assert!(
            verify_token(
                &token,
                public.as_bytes(),
                true,
                "atproto-space-delegation+jwt",
                160
            )
            .is_none()
        );
    }
}
