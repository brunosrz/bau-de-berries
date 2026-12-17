//! Verification of AT Protocol OAuth DPoP proofs (RFC 9449).
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use url::Url;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DpopError {
    #[error("invalid DPoP proof")]
    Invalid,
    #[error("DPoP nonce required")]
    Nonce,
    #[error("DPoP proof expired")]
    Expired,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    typ: String,
    alg: String,
    jwk: PublicJwk,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PublicJwk {
    crv: String,
    kty: String,
    x: String,
    y: String,
}

#[derive(Deserialize)]
struct Claims {
    htm: String,
    htu: String,
    iat: i64,
    jti: String,
    nonce: Option<String>,
    ath: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct VerifiedProof {
    pub thumbprint: String,
    pub jti: String,
    pub issued_at: i64,
}

fn decode(value: &str) -> Result<Vec<u8>, DpopError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| DpopError::Invalid)?;
    if URL_SAFE_NO_PAD.encode(&bytes) != value {
        return Err(DpopError::Invalid);
    }
    Ok(bytes)
}

/// Verify the proof against the actual request. The caller must atomically
/// consume (thumbprint, jti) before granting access to prevent replay.
pub fn verify(
    proof: &str,
    method: &str,
    request_url: &str,
    nonce: &str,
    access_token: Option<&str>,
    now: i64,
) -> Result<VerifiedProof, DpopError> {
    if proof.len() > 8192 || nonce.is_empty() {
        return Err(DpopError::Invalid);
    }
    let mut parts = proof.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(DpopError::Invalid);
    };
    let header_data: Header =
        serde_json::from_slice(&decode(header)?).map_err(|_| DpopError::Invalid)?;
    if header_data.typ != "dpop+jwt"
        || header_data.alg != "ES256"
        || header_data.jwk.crv != "P-256"
        || header_data.jwk.kty != "EC"
    {
        return Err(DpopError::Invalid);
    }
    let x = decode(&header_data.jwk.x)?;
    let y = decode(&header_data.jwk.y)?;
    if x.len() != 32 || y.len() != 32 {
        return Err(DpopError::Invalid);
    }
    let mut point = Vec::with_capacity(65);
    point.push(4);
    point.extend(x);
    point.extend(y);
    let key = VerifyingKey::from_sec1_bytes(&point).map_err(|_| DpopError::Invalid)?;
    let sig = Signature::from_slice(&decode(signature)?).map_err(|_| DpopError::Invalid)?;
    key.verify(format!("{header}.{payload}").as_bytes(), &sig)
        .map_err(|_| DpopError::Invalid)?;
    let claims: Claims =
        serde_json::from_slice(&decode(payload)?).map_err(|_| DpopError::Invalid)?;
    let mut url = Url::parse(request_url).map_err(|_| DpopError::Invalid)?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(DpopError::Invalid);
    }
    url.set_query(None);
    url.set_fragment(None);
    if claims.htm != method
        || claims.htu != url.as_str()
        || claims.jti.is_empty()
        || claims.jti.len() > 256
    {
        return Err(DpopError::Invalid);
    }
    if claims.iat < now.saturating_sub(300) || claims.iat > now.saturating_add(30) {
        return Err(DpopError::Expired);
    }
    if claims.nonce.as_deref() != Some(nonce) {
        return Err(DpopError::Nonce);
    }
    let expected_ath =
        access_token.map(|token| URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes())));
    if claims.ath != expected_ath {
        return Err(DpopError::Invalid);
    }
    // RFC 7638 requires lexicographic member ordering.
    let canonical = serde_json::to_vec(&header_data.jwk).map_err(|_| DpopError::Invalid)?;
    Ok(VerifiedProof {
        thumbprint: URL_SAFE_NO_PAD.encode(Sha256::digest(canonical)),
        jti: claims.jti,
        issued_at: claims.iat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Signer};

    fn proof(claims: serde_json::Value) -> String {
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let point = key.verifying_key().to_encoded_point(false);
        let header = serde_json::json!({"typ":"dpop+jwt","alg":"ES256","jwk":{
            "crv":"P-256","kty":"EC",
            "x":URL_SAFE_NO_PAD.encode(point.x().unwrap()),
            "y":URL_SAFE_NO_PAD.encode(point.y().unwrap())
        }});
        let header = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap());
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
        let signing = format!("{header}.{payload}");
        let sig: Signature = key.sign(signing.as_bytes());
        format!("{signing}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
    }

    #[test]
    fn rejects_malformed_public_keys_and_proof_segments() {
        let claims = serde_json::json!({"htm":"GET","htu":"https://api.example/x",
            "iat":1000,"jti":"id","nonce":"nonce"});
        let valid = proof(claims);
        let parts: Vec<_> = valid.split('.').collect();
        let header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        for (field, value) in [
            ("typ", serde_json::json!("JWT")),
            ("alg", serde_json::json!("none")),
            (
                "jwk",
                serde_json::json!({"crv":"P-384","kty":"EC","x":"AA","y":"AA"}),
            ),
            (
                "jwk",
                serde_json::json!({"crv":"P-256","kty":"RSA","x":"AA","y":"AA"}),
            ),
            (
                "jwk",
                serde_json::json!({"crv":"P-256","kty":"EC","x":"AA","y":"AA"}),
            ),
            (
                "jwk",
                serde_json::json!({"crv":"P-256","kty":"EC","x":"!","y":"AA"}),
            ),
        ] {
            let mut changed = header.clone();
            changed[field] = value;
            let encoded = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&changed).unwrap());
            let token = format!("{encoded}.{}.{}", parts[1], parts[2]);
            assert_eq!(
                verify(&token, "GET", "https://api.example/x", "nonce", None, 1000),
                Err(DpopError::Invalid)
            );
        }
        for token in [
            format!("{}.!.{}", parts[0], parts[2]),
            format!("{}.{}.AA", parts[0], parts[1]),
            format!(
                "{}.{}.{}",
                parts[0],
                parts[1],
                URL_SAFE_NO_PAD.encode([0; 64])
            ),
        ] {
            assert_eq!(
                verify(&token, "GET", "https://api.example/x", "nonce", None, 1000),
                Err(DpopError::Invalid)
            );
        }
        assert_eq!(
            verify(&valid, "GET", "https://api.example/x", "", None, 1000),
            Err(DpopError::Invalid)
        );
        assert_eq!(
            verify(
                &"a".repeat(8193),
                "GET",
                "https://api.example/x",
                "nonce",
                None,
                1000
            ),
            Err(DpopError::Invalid)
        );
    }

    #[test]
    fn verifies_bound_proof_and_rejects_mismatches() {
        let ath = URL_SAFE_NO_PAD.encode(Sha256::digest(b"access"));
        let claims = serde_json::json!({"htm":"POST","htu":"https://api.example/xrpc/test",
            "iat":1000,"jti":"unique","nonce":"server","ath":ath});
        let proof = proof(claims);
        let url = "https://api.example/xrpc/test?ignored=1";
        let result = verify(&proof, "POST", url, "server", Some("access"), 1000).unwrap();
        assert_eq!(result.jti, "unique");
        assert!(!result.thumbprint.is_empty());
        assert_eq!(
            verify(&proof, "GET", url, "server", Some("access"), 1000),
            Err(DpopError::Invalid)
        );
        assert_eq!(
            verify(&proof, "POST", url, "other", Some("access"), 1000),
            Err(DpopError::Nonce)
        );
        assert_eq!(
            verify(&proof, "POST", url, "server", Some("wrong"), 1000),
            Err(DpopError::Invalid)
        );
        assert_eq!(
            verify(&proof, "POST", url, "server", Some("access"), 1400),
            Err(DpopError::Expired)
        );
        assert_eq!(
            verify("bad", "POST", url, "server", None, 1000),
            Err(DpopError::Invalid)
        );
    }

    #[test]
    fn rejects_invalid_proof_structure_urls_and_claims() {
        let claims = serde_json::json!({"htm":"GET","htu":"https://api.example/x",
            "iat":1000,"jti":"id","nonce":"nonce"});
        let valid = proof(claims.clone());
        assert!(verify(&valid, "GET", "https://api.example/x", "nonce", None, 1000).is_ok());
        for invalid in ["a.b", "a.b.c.d", "!.e30.AA", "e30.e30.AA"] {
            assert_eq!(
                verify(invalid, "GET", "https://api.example/x", "nonce", None, 1000),
                Err(DpopError::Invalid)
            );
        }
        assert_eq!(
            verify(&valid, "GET", "not a url", "nonce", None, 1000),
            Err(DpopError::Invalid)
        );
        assert_eq!(
            verify(
                &valid,
                "GET",
                "https://user@api.example/x",
                "nonce",
                None,
                1000
            ),
            Err(DpopError::Invalid)
        );
        for (field, value) in [
            ("jti", serde_json::json!("")),
            ("htu", serde_json::json!("https://other.example/x")),
            ("htm", serde_json::json!("POST")),
        ] {
            let mut changed = claims.clone();
            changed[field] = value;
            assert_eq!(
                verify(
                    &proof(changed),
                    "GET",
                    "https://api.example/x",
                    "nonce",
                    None,
                    1000
                ),
                Err(DpopError::Invalid)
            );
        }
    }
}
