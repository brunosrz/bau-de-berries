//! Verification of AT Protocol service JWTs issued by a local repository.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;

#[derive(Deserialize)]
struct Header {
    alg: String,
    typ: String,
    kid: String,
}

#[derive(Deserialize)]
pub struct Claims {
    pub iss: String,
    aud: String,
    lxm: String,
    iat: u64,
    exp: u64,
    jti: String,
}

/// Decode bounded claims before looking up the issuer's public key.
pub fn verify(
    token: &str,
    audience: &str,
    method: &str,
    now: u64,
    public_key: &[u8],
) -> Option<Claims> {
    verify_with_key(token, audience, method, now, public_key, false)
}

pub fn verify_with_key(
    token: &str, audience: &str, method: &str, now: u64, public_key: &[u8], p256: bool,
) -> Option<Claims> {
    if token.len() > 4096 {
        return None;
    }
    let mut parts = token.split('.');
    let header = parts.next()?;
    let payload = parts.next()?;
    let signature = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let h: Header = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
    if h.alg != if p256 { "ES256" } else { "ES256K" } || h.typ != "JWT" || h.kid != "#atproto" {
        return None;
    }
    let sig = URL_SAFE_NO_PAD.decode(signature).ok()?;
    let input = format!("{header}.{payload}");
    if p256 {
        use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
        VerifyingKey::from_sec1_bytes(public_key).ok()?
            .verify(input.as_bytes(), &Signature::from_slice(&sig).ok()?).ok()?;
    } else {
        crate::atproto_crypto::verify_commit_signature(public_key, input.as_bytes(), &sig).ok()?;
    }
    let c: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    if c.aud != audience
        || c.lxm != method
        || c.exp <= now
        || c.iat > now.saturating_add(30)
        || c.exp <= c.iat
        || c.exp - c.iat > 3600
        || c.jti.is_empty()
        || c.jti.len() > 128
        || !c.iss.starts_with("did:")
        || c.iss.len() > 2048
    {
        return None;
    }
    Some(c)
}

/// The issuer is untrusted until the signature and local account are verified.
pub fn untrusted_issuer(token: &str) -> Option<String> {
    if token.len() > 4096 {
        return None;
    }
    let mut parts = token.split('.');
    parts.next()?;
    let payload: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts.next()?).ok()?).ok()?;
    let issuer = payload["iss"].as_str()?;
    (issuer.starts_with("did:") && issuer.len() <= 2048).then(|| issuer.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_signature_audience_method_and_expiration() {
        let key = k256::ecdsa::SigningKey::from_slice(&[7; 32]).unwrap();
        let h = URL_SAFE_NO_PAD.encode(br##"{"alg":"ES256K","typ":"JWT","kid":"#atproto"}"##);
        let p = URL_SAFE_NO_PAD.encode(br#"{"iss":"did:web:example.com","aud":"did:web:api.example#video","lxm":"app.bsky.video.uploadVideo","iat":100,"exp":160,"jti":"one"}"#);
        let input = format!("{h}.{p}");
        let sig = crate::atproto_crypto::sign_commit(&key, input.as_bytes());
        let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig));
        let public = key.verifying_key().to_encoded_point(true);
        let check =
            |aud, method, time| verify(&token, aud, method, time, public.as_bytes()).is_some();
        assert!(check(
            "did:web:api.example#video",
            "app.bsky.video.uploadVideo",
            120
        ));
        assert!(!check(
            "did:web:other#video",
            "app.bsky.video.uploadVideo",
            120
        ));
        assert!(!check(
            "did:web:api.example#video",
            "app.bsky.video.getUploadLimits",
            120
        ));
        assert!(!check(
            "did:web:api.example#video",
            "app.bsky.video.uploadVideo",
            160
        ));
        assert!(
            verify(
                &token,
                "did:web:api.example#video",
                "app.bsky.video.uploadVideo",
                120,
                &[0; 33]
            )
            .is_none()
        );
    }
}
