//! Canonical AT Protocol record encoding and URI validation.
//!
//! This module is the shared encoding boundary for repository records, CAR
//! blocks, and XRPC record responses. JSON links are represented at the wire
//! boundary as `{ "$link": "<cid>" }` and encoded as DAG-CBOR links here.

use cid::{Cid, multihash::Multihash};
use ipld_core::ipld::Ipld;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use thiserror::Error;

const DAG_CBOR_CODEC: u64 = 0x71;
const SHA2_256_CODE: u64 = 0x12;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum AtprotoDataError {
    #[error("record must be a JSON object")]
    RecordMustBeObject,
    #[error("record has no valid $type for the requested collection")]
    RecordTypeMismatch,
    #[error("record does not satisfy its known Lexicon schema")]
    InvalidRecord,
    #[error("invalid DAG-CBOR link")]
    InvalidLink,
    #[error("DAG-CBOR encoding failed")]
    Encoding,
    #[error("invalid AT URI")]
    InvalidAtUri,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AtUri {
    pub authority: String,
    pub collection: String,
    pub rkey: String,
}

/// Encodes a Lexicon record using deterministic DAG-CBOR.
pub fn encode_record(record: &Value, collection: &str) -> Result<Vec<u8>, AtprotoDataError> {
    let object = record
        .as_object()
        .ok_or(AtprotoDataError::RecordMustBeObject)?;
    if object.get("$type").and_then(Value::as_str) != Some(collection) {
        return Err(AtprotoDataError::RecordTypeMismatch);
    }
    validate_known_record(record, collection)?;
    let ipld = json_to_ipld(record)?;
    serde_ipld_dagcbor::to_vec(&ipld).map_err(|_| AtprotoDataError::Encoding)
}

/// Validates collection records for which Atrium ships a generated Lexicon type.
/// Unknown/custom collections remain available for validation against the
/// account's Lexicon registry when that repository capability is added.
pub fn validate_known_record(record: &Value, collection: &str) -> Result<(), AtprotoDataError> {
    const KNOWN_RECORDS: &[&str] = &[
        "app.bsky.actor.contentVisibilityDeclaration",
        "app.bsky.actor.profile",
        "app.bsky.actor.status",
        "app.bsky.feed.generator",
        "app.bsky.feed.like",
        "app.bsky.feed.post",
        "app.bsky.feed.postgate",
        "app.bsky.feed.repost",
        "app.bsky.feed.threadgate",
        "app.bsky.graph.block",
        "app.bsky.graph.follow",
        "app.bsky.graph.list",
        "app.bsky.graph.listblock",
        "app.bsky.graph.listitem",
        "app.bsky.graph.starterpack",
        "app.bsky.graph.verification",
        "app.bsky.labeler.service",
        "app.bsky.notification.declaration",
        "chat.bsky.actor.declaration",
        "com.atproto.lexicon.schema",
    ];
    if KNOWN_RECORDS.contains(&collection) {
        serde_json::from_value::<atrium_api::record::KnownRecord>(record.clone())
            .map_err(|_| AtprotoDataError::InvalidRecord)?;
    }
    Ok(())
}

/// Computes the CIDv1 DAG-CBOR/SHA-256 identifier for an encoded record.
pub fn record_cid(record: &Value, collection: &str) -> Result<Cid, AtprotoDataError> {
    let encoded = encode_record(record, collection)?;
    let digest = Sha256::digest(encoded);
    let multihash =
        Multihash::<64>::wrap(SHA2_256_CODE, &digest).map_err(|_| AtprotoDataError::Encoding)?;
    Ok(Cid::new_v1(DAG_CBOR_CODEC, multihash))
}

/// Parses an AT URI of the form `at://authority/collection/rkey`.
pub fn parse_at_uri(value: &str) -> Result<AtUri, AtprotoDataError> {
    let path = value
        .strip_prefix("at://")
        .ok_or(AtprotoDataError::InvalidAtUri)?;
    let mut parts = path.split('/');
    let (Some(authority), Some(collection), Some(rkey), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(AtprotoDataError::InvalidAtUri);
    };
    if !valid_authority(authority) || !valid_nsid(collection) || !valid_rkey(rkey) {
        return Err(AtprotoDataError::InvalidAtUri);
    }
    Ok(AtUri {
        authority: authority.to_owned(),
        collection: collection.to_owned(),
        rkey: rkey.to_owned(),
    })
}

fn valid_authority(authority: &str) -> bool {
    if authority.starts_with("did:") {
        return authority
            .split(':')
            .all(|segment| !segment.is_empty() && segment.bytes().all(is_authority_byte));
    }
    authority.len() <= 253
        && authority.split('.').count() >= 2
        && authority
            .split('.')
            .all(|label| !label.is_empty() && label.bytes().all(is_authority_byte))
}

fn is_authority_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
}

pub(crate) fn valid_nsid(value: &str) -> bool {
    let segments = value.split('.').collect::<Vec<_>>();
    segments.len() >= 3
        && segments.iter().all(|segment| {
            !segment.is_empty()
                && segment.as_bytes()[0].is_ascii_alphabetic()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

pub(crate) fn valid_rkey(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'~' | b':')
        })
}

pub(crate) fn json_to_ipld(value: &Value) -> Result<Ipld, AtprotoDataError> {
    match value {
        Value::Null => Ok(Ipld::Null),
        Value::Bool(value) => Ok(Ipld::Bool(*value)),
        Value::Number(value) => {
            if let Some(integer) = value.as_i64() {
                Ok(Ipld::Integer(i128::from(integer)))
            } else if let Some(integer) = value.as_u64() {
                Ok(Ipld::Integer(i128::from(integer)))
            } else {
                value
                    .as_f64()
                    .filter(|number| number.is_finite())
                    .map(Ipld::Float)
                    .ok_or(AtprotoDataError::Encoding)
            }
        }
        Value::String(value) => Ok(Ipld::String(value.clone())),
        Value::Array(values) => values
            .iter()
            .map(json_to_ipld)
            .collect::<Result<Vec<_>, _>>()
            .map(Ipld::List),
        Value::Object(values) => {
            if let Some(bytes) = values.get("$bytes") {
                use base64::{Engine, engine::general_purpose::STANDARD};
                if values.len() != 1 {
                    return Err(AtprotoDataError::Encoding);
                }
                let encoded = bytes.as_str().ok_or(AtprotoDataError::Encoding)?;
                return STANDARD
                    .decode(encoded)
                    .map(Ipld::Bytes)
                    .map_err(|_| AtprotoDataError::Encoding);
            }
            if let Some(link) = values.get("$link") {
                if values.len() != 1 {
                    return Err(AtprotoDataError::InvalidLink);
                }
                let cid = link
                    .as_str()
                    .ok_or(AtprotoDataError::InvalidLink)?
                    .parse::<Cid>()
                    .map_err(|_| AtprotoDataError::InvalidLink)?;
                return Ok(Ipld::Link(cid));
            }
            values
                .iter()
                .map(|(key, value)| Ok((key.clone(), json_to_ipld(value)?)))
                .collect::<Result<BTreeMap<_, _>, AtprotoDataError>>()
                .map(Ipld::Map)
        }
    }
}

/// Convert a decoded DAG-CBOR value back to the AT Protocol JSON wire format.
#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn ipld_to_json(value: Ipld) -> Result<Value, AtprotoDataError> {
    use serde_json::json;
    Ok(match value {
        Ipld::Null => Value::Null,
        Ipld::Bool(v) => json!(v),
        Ipld::Integer(v) => {
            if let Ok(n) = i64::try_from(v) {
                json!(n)
            } else {
                json!(u64::try_from(v).map_err(|_| AtprotoDataError::Encoding)?)
            }
        }
        Ipld::Float(v) => serde_json::Number::from_f64(v)
            .map(Value::Number)
            .ok_or(AtprotoDataError::Encoding)?,
        Ipld::String(v) => json!(v),
        Ipld::Bytes(v) => {
            use base64::{Engine, engine::general_purpose::STANDARD};
            json!({"$bytes": STANDARD.encode(v)})
        }
        Ipld::Link(cid) => json!({"$link": cid.to_string()}),
        Ipld::List(v) => Value::Array(v.into_iter().map(ipld_to_json).collect::<Result<_, _>>()?),
        Ipld::Map(v) => Value::Object(
            v.into_iter()
                .map(|(k, v)| Ok((k, ipld_to_json(v)?)))
                .collect::<Result<_, AtprotoDataError>>()?,
        ),
    })
}

/// Restrict resolver requests to supported DID methods and public HTTPS hosts.
pub fn document_url(did: &str) -> Option<String> {
    if let Some(id) = did.strip_prefix("did:plc:") {
        return (id.len() == 24
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b)))
        .then(|| format!("https://plc.directory/{did}"));
    }
    let mut parts = did.strip_prefix("did:web:")?.split(':');
    let host = parts.next()?;
    let path: Vec<_> = parts.collect();
    if path.iter().any(|s| {
        s.is_empty()
            || *s == "."
            || *s == ".."
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }) {
        return None;
    }
    let url = if path.is_empty() {
        format!("https://{host}/.well-known/did.json")
    } else {
        format!("https://{host}/{}/did.json", path.join("/"))
    };
    crate::atproto_oauth::public_https_url(&url)?;
    Some(url)
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_ipld_preserves_unsigned_numbers_and_finite_floats() {
        let value = serde_json::json!({"large": u64::MAX, "float": 1.25, "negative": -42});
        let encoded = super::json_to_ipld(&value).unwrap();
        assert_eq!(super::ipld_to_json(encoded).unwrap(), value);
        assert!(super::valid_authority("alice.example.com"));
        for authority in ["single", "a..example", "a!.example", "did::invalid"] {
            assert!(!super::valid_authority(authority), "{authority}");
        }
    }
    use super::{AtprotoDataError, encode_record, parse_at_uri, record_cid};
    use ipld_core::ipld::Ipld;

    #[test]
    fn dag_cbor_json_round_trip_preserves_links_and_bytes() {
        let value = serde_json::json!({
            "link": {"$link": "bafkreigh2akiscaildc6j7hwbux4y5i5k4d5z5rxr6n5n7x7uh5f6g6x4e"},
            "bytes": {"$bytes": "AQID"},
            "nested": [true, 42, null]
        });
        let decoded = super::json_to_ipld(&value).unwrap();
        let result = super::ipld_to_json(decoded).unwrap();
        assert_eq!(
            super::json_to_ipld(&result).unwrap(),
            super::json_to_ipld(&value).unwrap()
        );
    }
    use serde_ipld_dagcbor::from_slice;

    #[test]
    fn rejects_malformed_wire_values_without_losing_nested_errors() {
        use serde_json::json;
        for value in [
            json!({"$bytes": 4}),
            json!({"$bytes": "!"}),
            json!({"$bytes": "AQ==", "extra": true}),
        ] {
            assert_eq!(super::json_to_ipld(&value), Err(AtprotoDataError::Encoding));
            assert_eq!(
                super::json_to_ipld(&json!({"nested":[value]})),
                Err(AtprotoDataError::Encoding)
            );
        }
        for value in [
            json!({"$link": 4}),
            json!({"$link": "not-a-cid"}),
            json!({"$link": "not-a-cid", "extra": true}),
        ] {
            assert_eq!(
                super::json_to_ipld(&value),
                Err(AtprotoDataError::InvalidLink)
            );
        }
        assert_eq!(
            super::ipld_to_json(Ipld::Integer(i128::MAX)),
            Err(AtprotoDataError::Encoding)
        );
        assert_eq!(
            super::ipld_to_json(Ipld::Float(f64::NAN)),
            Err(AtprotoDataError::Encoding)
        );
        assert_eq!(
            super::ipld_to_json(Ipld::Integer(u64::MAX as i128)).unwrap(),
            json!(u64::MAX)
        );
    }

    #[test]
    fn did_document_urls_reject_unsafe_paths_and_unsupported_methods() {
        assert_eq!(
            super::document_url("did:web:example.com").as_deref(),
            Some("https://example.com/.well-known/did.json")
        );
        assert_eq!(
            super::document_url("did:web:example.com:users:alice").as_deref(),
            Some("https://example.com/users/alice/did.json")
        );
        for did in [
            "did:web:example.com:",
            "did:web:example.com:..",
            "did:web:example.com:a/b",
            "did:web:127.0.0.1",
            "did:plc:short",
            "did:other:abc",
        ] {
            assert!(super::document_url(did).is_none(), "{did}");
        }
    }

    #[test]
    fn encodes_lexicon_records_as_canonical_dag_cbor() {
        let record = serde_json::json!({
            "createdAt": "2024-01-01T00:00:00.000Z",
            "text": "hello",
            "$type": "app.bsky.feed.post"
        });
        let first = encode_record(&record, "app.bsky.feed.post").unwrap();
        let second = encode_record(&record, "app.bsky.feed.post").unwrap();
        assert_eq!(first, second);
        let decoded: ipld_core::ipld::Ipld = from_slice(&first).unwrap();
        let ipld_core::ipld::Ipld::Map(fields) = decoded else {
            panic!("record did not encode as a map");
        };
        assert_eq!(fields.len(), 3);
    }

    #[test]
    fn record_cid_is_stable_and_uses_dag_cbor_sha256() {
        let record = serde_json::json!({
            "$type": "app.bsky.feed.post",
            "createdAt": "2024-01-01T00:00:00.000Z",
            "text": "hello"
        });
        let first = record_cid(&record, "app.bsky.feed.post").unwrap();
        let second = record_cid(&record, "app.bsky.feed.post").unwrap();
        assert_eq!(first, second);
        assert_eq!(first.version(), cid::Version::V1);
        assert_eq!(first.codec(), 0x71);
        assert_eq!(first.hash().code(), 0x12);
        assert_eq!(first.hash().digest().len(), 32);
    }

    #[test]
    fn encodes_json_link_markers_as_dag_cbor_links() {
        let linked_record = serde_json::json!({
            "$type": "app.bsky.feed.post",
            "createdAt": "2024-01-01T00:00:00.000Z",
            "text": "linked"
        });
        let cid = record_cid(&linked_record, "app.bsky.feed.post").unwrap();
        let record = serde_json::json!({
            "$type": "app.bsky.feed.post",
            "createdAt": "2024-01-01T00:00:00.000Z",
            "text": "contains a strong link",
            "link": { "$link": cid.to_string() }
        });
        let encoded = encode_record(&record, "app.bsky.feed.post").unwrap();
        let decoded: Ipld = from_slice(&encoded).unwrap();
        let Ipld::Map(fields) = decoded else {
            panic!("record did not encode as a map");
        };
        assert_eq!(fields.get("link"), Some(&Ipld::Link(cid)));
    }

    #[test]
    fn rejects_records_that_do_not_match_the_declared_collection() {
        let record = serde_json::json!({ "$type": "app.bsky.feed.like", "subject": {} });
        assert_eq!(
            encode_record(&record, "app.bsky.feed.post"),
            Err(AtprotoDataError::RecordTypeMismatch)
        );
        assert_eq!(
            encode_record(&serde_json::json!([1, 2]), "app.bsky.feed.post"),
            Err(AtprotoDataError::RecordMustBeObject)
        );
    }

    #[test]
    fn validates_generated_atrium_lexicon_records() {
        let valid = serde_json::json!({
            "$type": "app.bsky.graph.follow",
            "createdAt": "2024-01-01T00:00:00.000Z",
            "subject": "did:web:api.baudeberries.com:users:abc"
        });
        assert!(encode_record(&valid, "app.bsky.graph.follow").is_ok());

        let missing_required_field = serde_json::json!({
            "$type": "app.bsky.graph.follow",
            "createdAt": "2024-01-01T00:00:00.000Z"
        });
        assert_eq!(
            encode_record(&missing_required_field, "app.bsky.graph.follow"),
            Err(AtprotoDataError::InvalidRecord)
        );
    }

    #[test]
    fn parses_valid_at_uris_and_rejects_extra_or_invalid_segments() {
        let uri = parse_at_uri(
            "at://did:web:api.baudeberries.com:users:abc/app.bsky.feed.post/3jzfcijpj2z2a",
        )
        .unwrap();
        assert_eq!(uri.authority, "did:web:api.baudeberries.com:users:abc");
        assert_eq!(uri.collection, "app.bsky.feed.post");
        assert_eq!(uri.rkey, "3jzfcijpj2z2a");
        assert!(parse_at_uri("https://api.baudeberries.com/app.bsky.feed.post/x").is_err());
        assert!(parse_at_uri("at://did:web:example.com/app.bsky.feed.post/a/b").is_err());
        assert!(parse_at_uri("at://did:web:example.com/not-a-collection/a").is_err());
        assert!(parse_at_uri("at://did:web:example.com/app.bsky.feed.post/bad%20key").is_err());
    }
}
