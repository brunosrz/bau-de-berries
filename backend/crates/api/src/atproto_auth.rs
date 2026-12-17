use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionClaims {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub iat: u64,
    pub exp: u64,
    pub jti: String,
    pub session_id: String,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub app_password_id: Option<String>,
    pub privileged: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenError {
    InvalidFormat,
    InvalidSignature,
    InvalidClaims,
}

pub fn issue_session_token(secret: &[u8], claims: &SessionClaims) -> Option<String> {
    if secret.len() < 32
        || claims.iss.is_empty()
        || claims.aud.is_empty()
        || claims.sub.is_empty()
        || claims.jti.is_empty()
        || claims.session_id.is_empty()
        || claims.exp <= claims.iat
    {
        return None;
    }

    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(claims).ok()?);
    let signing_input = format!("{header}.{payload}");
    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(signing_input.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Some(format!("{signing_input}.{signature}"))
}

pub fn verify_session_token(
    token: &str,
    secret: &[u8],
    now: u64,
    expected_audience: &str,
    expected_scope: &str,
) -> Result<SessionClaims, TokenError> {
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(TokenError::InvalidFormat);
    };
    let header_bytes = URL_SAFE_NO_PAD
        .decode(header)
        .map_err(|_| TokenError::InvalidFormat)?;
    let header_value: serde_json::Value =
        serde_json::from_slice(&header_bytes).map_err(|_| TokenError::InvalidFormat)?;
    if header_value.get("alg").and_then(serde_json::Value::as_str) != Some("HS256")
        || header_value.get("typ").and_then(serde_json::Value::as_str) != Some("JWT")
    {
        return Err(TokenError::InvalidFormat);
    }
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| TokenError::InvalidFormat)?;
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| TokenError::InvalidFormat)?;
    mac.update(format!("{header}.{payload}").as_bytes());
    mac.verify_slice(&signature)
        .map_err(|_| TokenError::InvalidSignature)?;
    let payload = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| TokenError::InvalidFormat)?;
    let claims: SessionClaims =
        serde_json::from_slice(&payload).map_err(|_| TokenError::InvalidFormat)?;
    if claims.iss.is_empty()
        || claims.sub.is_empty()
        || claims.jti.is_empty()
        || claims.session_id.is_empty()
        || claims.aud != expected_audience
        || claims.scope != expected_scope
        || claims.exp <= now
        || claims.iat > now.saturating_add(60)
        || claims.exp <= claims.iat
    {
        return Err(TokenError::InvalidClaims);
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::{SessionClaims, TokenError, issue_session_token, verify_session_token};

    fn claims() -> SessionClaims {
        SessionClaims {
            iss: "did:web:api.baudeberries.com:users:account-1".to_owned(),
            aud: "did:web:api.baudeberries.com".to_owned(),
            sub: "did:web:api.baudeberries.com:users:account-1".to_owned(),
            iat: 100,
            exp: 200,
            jti: "session-1".to_owned(),
            session_id: "session-1".to_owned(),
            scope: "com.atproto.access".to_owned(),
            app_password_id: Some("password-1".to_owned()),
            privileged: false,
        }
    }

    #[test]
    fn signed_access_and_refresh_tokens_round_trip_only_for_expected_audience_and_scope() {
        let token = issue_session_token(&[7; 32], &claims()).unwrap();
        assert_eq!(
            verify_session_token(
                &token,
                &[7; 32],
                150,
                "did:web:api.baudeberries.com",
                "com.atproto.access",
            ),
            Ok(claims())
        );
        assert_eq!(
            verify_session_token(
                &token,
                &[7; 32],
                150,
                "did:web:api.baudeberries.com",
                "com.atproto.refresh",
            ),
            Err(TokenError::InvalidClaims)
        );
    }

    #[test]
    fn token_verification_rejects_tampering_wrong_keys_expiration_and_future_issue_time() {
        let original = issue_session_token(&[7; 32], &claims()).unwrap();
        let mut segments = original.split('.').map(str::to_owned).collect::<Vec<_>>();
        segments[1].push('x');
        assert_eq!(
            verify_session_token(
                &segments.join("."),
                &[7; 32],
                150,
                "did:web:api.baudeberries.com",
                "com.atproto.access",
            ),
            Err(TokenError::InvalidSignature)
        );
        assert_eq!(
            verify_session_token(
                &original,
                &[8; 32],
                150,
                "did:web:api.baudeberries.com",
                "com.atproto.access",
            ),
            Err(TokenError::InvalidSignature)
        );
        assert_eq!(
            verify_session_token(
                &original,
                &[7; 32],
                200,
                "did:web:api.baudeberries.com",
                "com.atproto.access",
            ),
            Err(TokenError::InvalidClaims)
        );
        let future = SessionClaims {
            iat: 300,
            exp: 400,
            ..claims()
        };
        let token = issue_session_token(&[7; 32], &future).unwrap();
        assert_eq!(
            verify_session_token(
                &token,
                &[7; 32],
                100,
                "did:web:api.baudeberries.com",
                "com.atproto.access",
            ),
            Err(TokenError::InvalidClaims)
        );
    }

    #[test]
    fn token_issuer_rejects_short_secrets_and_empty_or_invalid_claims() {
        assert!(issue_session_token(&[7; 31], &claims()).is_none());
        assert!(
            issue_session_token(
                &[7; 32],
                &SessionClaims {
                    exp: 100,
                    ..claims()
                }
            )
            .is_none()
        );
        assert!(
            issue_session_token(
                &[7; 32],
                &SessionClaims {
                    iss: String::new(),
                    ..claims()
                }
            )
            .is_none()
        );
    }
}

#[cfg(test)]
mod malformed_token_tests {
    use super::*;
    fn signed(header: &str, payload: &str) -> String {
        let input = format!("{header}.{payload}");
        let mut mac = HmacSha256::new_from_slice(&[7; 32]).unwrap();
        mac.update(input.as_bytes());
        format!(
            "{input}.{}",
            URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
        )
    }

    #[test]
    fn rejects_invalid_jwt_encoding_headers_and_signed_payloads() {
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
        let wrong_header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
        for token in [
            "a.b".into(),
            "!.e30.AA".into(),
            "eA.e30.AA".into(),
            format!("{wrong_header}.e30.AA"),
            format!("{header}.e30.!"),
            signed(&header, "!"),
            signed(&header, &URL_SAFE_NO_PAD.encode(b"{}")),
        ] {
            assert_eq!(
                verify_session_token(&token, &[7; 32], 150, "aud", "scope"),
                Err(TokenError::InvalidFormat),
                "{token}"
            );
        }
    }
}
