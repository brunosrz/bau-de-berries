//! Construction and verification of signed did:plc operations.
//! Directory publication and rotation key custody are separate responsibilities.

use crate::atproto_crypto::{
    repository_public_key_multibase, sign_commit, verify_commit_signature,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cid::{Cid, multihash::Multihash};
use k256::ecdsa::SigningKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum PlcError {
    #[error("invalid PLC operation")]
    Invalid,
    #[error("invalid PLC signature")]
    Signature,
    #[error("PLC encoding failed")]
    Encoding,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    #[serde(rename = "type")]
    pub kind: String,
    pub endpoint: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Operation {
    #[serde(rename = "type")]
    pub kind: String,
    pub rotation_keys: Vec<String>,
    pub verification_methods: std::collections::BTreeMap<String, String>,
    pub also_known_as: Vec<String>,
    pub services: std::collections::BTreeMap<String, Service>,
    pub prev: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sig: Option<String>,
}

fn encode(op: &Operation) -> Result<Vec<u8>, PlcError> {
    let json = serde_json::to_value(op).map_err(|_| PlcError::Encoding)?;
    let ipld = crate::atproto_data::json_to_ipld(&json).map_err(|_| PlcError::Encoding)?;
    serde_ipld_dagcbor::to_vec(&ipld).map_err(|_| PlcError::Encoding)
}

fn valid_key(key: &str) -> bool {
    key.strip_prefix("did:key:").is_some_and(|k| {
        multibase::decode(k).is_ok_and(|(base, bytes)| {
            if base != multibase::Base::Base58Btc || bytes.len() != 35 {
                return false;
            }
            match &bytes[..2] {
                [0xe7, 0x01] => k256::ecdsa::VerifyingKey::from_sec1_bytes(&bytes[2..]).is_ok(),
                [0x80, 0x24] => p256::ecdsa::VerifyingKey::from_sec1_bytes(&bytes[2..]).is_ok(),
                _ => false,
            }
        })
    })
}

fn valid_operation(op: &Operation) -> bool {
    let unique: std::collections::BTreeSet<_> = op.rotation_keys.iter().collect();
    op.kind == "plc_operation"
        && (1..=5).contains(&op.rotation_keys.len())
        && unique.len() == op.rotation_keys.len()
        && op.rotation_keys.iter().all(|key| valid_key(key))
        && op.verification_methods.values().all(|key| valid_key(key))
        && op.verification_methods.contains_key("atproto")
        && op.services.get("atproto_pds").is_some_and(|s| {
            s.kind == "AtprotoPersonalDataServer" && s.endpoint.starts_with("https://")
        })
        && op.prev.as_ref().is_none_or(|p| {
            p.parse::<Cid>().is_ok_and(|cid| {
                cid.version() == cid::Version::V1
                    && cid.codec() == 0x71
                    && cid.hash().code() == 0x12
                    && cid.hash().size() == 32
            })
        })
}

/// Signs an operation with an authorized rotation key. The caller must validate
/// authorization against the previous operation before submitting an update.
pub fn sign_operation(mut op: Operation, rotation_key: &SigningKey) -> Result<Operation, PlcError> {
    let signer = format!("did:key:{}", repository_public_key_multibase(rotation_key));
    if !valid_operation(&op)
        || (op.prev.is_none() && !op.rotation_keys.contains(&signer))
        || op.sig.is_some()
    {
        return Err(PlcError::Invalid);
    }
    let bytes = encode(&op)?;
    if bytes.len() > 7500 {
        return Err(PlcError::Invalid);
    }
    op.sig = Some(URL_SAFE_NO_PAD.encode(sign_commit(rotation_key, &bytes)));
    if encode(&op)?.len() > 7500 {
        return Err(PlcError::Invalid);
    }
    Ok(op)
}

/// Verifies the compact, unpadded low-S signature against a trusted rotation key.
pub fn verify_operation(op: &Operation, trusted_key: &str) -> Result<(), PlcError> {
    if !valid_operation(op) || !valid_key(trusted_key) {
        return Err(PlcError::Invalid);
    }
    let mut unsigned = op.clone();
    unsigned.sig = None;
    verify_encoded(&encode(&unsigned)?, op.sig.as_deref(), trusted_key)
}

fn verify_encoded(bytes: &[u8], sig: Option<&str>, trusted_key: &str) -> Result<(), PlcError> {
    if !valid_key(trusted_key) {
        return Err(PlcError::Invalid);
    }
    let sig = sig.ok_or(PlcError::Signature)?;
    let raw = URL_SAFE_NO_PAD
        .decode(sig)
        .map_err(|_| PlcError::Signature)?;
    if URL_SAFE_NO_PAD.encode(&raw) != sig {
        return Err(PlcError::Signature);
    }
    let (_, key) = multibase::decode(trusted_key.trim_start_matches("did:key:"))
        .map_err(|_| PlcError::Invalid)?;
    match &key[..2] {
        [0xe7, 0x01] => {
            let signature =
                k256::ecdsa::Signature::from_slice(&raw).map_err(|_| PlcError::Signature)?;
            if signature.normalize_s().is_some() {
                return Err(PlcError::Signature);
            }
            verify_commit_signature(&key[2..], bytes, &raw).map_err(|_| PlcError::Signature)
        }
        [0x80, 0x24] => {
            use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
            let signature = Signature::from_slice(&raw).map_err(|_| PlcError::Signature)?;
            if signature.normalize_s().is_some() {
                return Err(PlcError::Signature);
            }
            let key = VerifyingKey::from_sec1_bytes(&key[2..]).map_err(|_| PlcError::Invalid)?;
            key.verify(bytes, &signature)
                .map_err(|_| PlcError::Signature)
        }
        _ => Err(PlcError::Invalid),
    }
}

/// Returns the DID of a signed genesis operation.
pub fn genesis_did(op: &Operation) -> Result<String, PlcError> {
    if op.prev.is_some() || op.sig.is_none() || !valid_operation(op) {
        return Err(PlcError::Invalid);
    }
    let bytes = encode(op)?;
    if bytes.len() > 7500 {
        return Err(PlcError::Invalid);
    }
    let hash = Sha256::digest(bytes);
    let encoded = multibase::encode(multibase::Base::Base32Lower, hash);
    Ok(format!("did:plc:{}", &encoded[1..25]))
}

/// CID string used as the prev pointer of the next operation.
pub fn operation_cid(op: &Operation) -> Result<String, PlcError> {
    if op.sig.is_none() {
        return Err(PlcError::Invalid);
    }
    let hash = Multihash::<64>::wrap(0x12, &Sha256::digest(encode(op)?))
        .map_err(|_| PlcError::Encoding)?;
    Ok(Cid::new_v1(0x71, hash).to_string())
}

/// Validates a linear PLC operation chain against its expected DID and the
/// rotation keys authorized by each previous operation.
pub fn verify_chain(did: &str, operations: &[Operation]) -> Result<(), PlcError> {
    let Some(first) = operations.first() else {
        return Err(PlcError::Invalid);
    };
    if genesis_did(first)? != did || first.prev.is_some() {
        return Err(PlcError::Invalid);
    }
    if !first
        .rotation_keys
        .iter()
        .any(|key| verify_operation(first, key).is_ok())
    {
        return Err(PlcError::Signature);
    }
    for pair in operations.windows(2) {
        let previous = &pair[0];
        let current = &pair[1];
        if current.prev.as_deref() != Some(operation_cid(previous)?.as_str()) {
            return Err(PlcError::Invalid);
        }
        if !previous
            .rotation_keys
            .iter()
            .any(|key| verify_operation(current, key).is_ok())
        {
            return Err(PlcError::Signature);
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub did: String,
    pub cid: String,
    pub operation: serde_json::Value,
    pub created_at: String,
    pub nullified: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyCreate {
    #[serde(rename = "type")]
    kind: String,
    signing_key: String,
    recovery_key: String,
    handle: String,
    service: String,
    prev: Option<String>,
    sig: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tombstone {
    #[serde(rename = "type")]
    kind: String,
    prev: String,
    sig: String,
}

fn encode_json(value: &serde_json::Value) -> Result<Vec<u8>, PlcError> {
    let ipld = crate::atproto_data::json_to_ipld(value).map_err(|_| PlcError::Encoding)?;
    serde_ipld_dagcbor::to_vec(&ipld).map_err(|_| PlcError::Encoding)
}

fn record_cid(value: &serde_json::Value) -> Result<String, PlcError> {
    let bytes = encode_json(value)?;
    if bytes.len() > 7500 || value["sig"].as_str().is_none() {
        return Err(PlcError::Invalid);
    }
    let hash =
        Multihash::<64>::wrap(0x12, &Sha256::digest(bytes)).map_err(|_| PlcError::Encoding)?;
    Ok(Cid::new_v1(0x71, hash).to_string())
}

fn record_signer_index(op: &serde_json::Value, keys: &[String]) -> Result<usize, PlcError> {
    let mut unsigned = op.clone();
    let sig = unsigned
        .as_object_mut()
        .ok_or(PlcError::Invalid)?
        .remove("sig")
        .and_then(|v| v.as_str().map(str::to_owned));
    let bytes = encode_json(&unsigned)?;
    keys.iter()
        .position(|key| verify_encoded(&bytes, sig.as_deref(), key).is_ok())
        .ok_or(PlcError::Signature)
}

fn record_state(value: &serde_json::Value) -> Result<Operation, PlcError> {
    match value["type"].as_str() {
        Some("plc_operation") => {
            let op: Operation =
                serde_json::from_value(value.clone()).map_err(|_| PlcError::Invalid)?;
            if !valid_operation(&op) {
                return Err(PlcError::Invalid);
            }
            Ok(op)
        }
        Some("create") => {
            let legacy: LegacyCreate =
                serde_json::from_value(value.clone()).map_err(|_| PlcError::Invalid)?;
            if legacy.kind != "create"
                || legacy.prev.is_some()
                || !valid_key(&legacy.signing_key)
                || !valid_key(&legacy.recovery_key)
                || legacy.handle.is_empty()
                || !legacy.service.starts_with("https://") && !legacy.service.starts_with("http://")
            {
                return Err(PlcError::Invalid);
            }
            let mut keys = vec![legacy.recovery_key];
            if keys[0] != legacy.signing_key {
                keys.push(legacy.signing_key.clone());
            }
            Ok(Operation {
                kind: "plc_operation".into(),
                rotation_keys: keys,
                verification_methods: [("atproto".into(), legacy.signing_key)].into(),
                also_known_as: vec![format!("at://{}", legacy.handle)],
                services: [(
                    "atproto_pds".into(),
                    Service {
                        kind: "AtprotoPersonalDataServer".into(),
                        endpoint: legacy.service,
                    },
                )]
                .into(),
                prev: None,
                sig: Some(legacy.sig),
            })
        }
        Some("plc_tombstone") => {
            let tomb: Tombstone =
                serde_json::from_value(value.clone()).map_err(|_| PlcError::Invalid)?;
            if tomb.kind != "plc_tombstone" || tomb.prev.is_empty() {
                return Err(PlcError::Invalid);
            }
            Ok(Operation {
                kind: tomb.kind,
                rotation_keys: vec![],
                verification_methods: Default::default(),
                also_known_as: vec![],
                services: Default::default(),
                prev: Some(tomb.prev),
                sig: Some(tomb.sig),
            })
        }
        _ => Err(PlcError::Invalid),
    }
}

/// Reconstructs the active history from the directory's chronological audit log.
/// A fork may only replace a lower-authority operation within the recovery window.
pub fn verify_audit(did: &str, entries: &[AuditEntry]) -> Result<Vec<Operation>, PlcError> {
    use chrono::{DateTime, Utc};
    let mut active: Vec<usize> = Vec::new();
    let mut states: Vec<Operation> = Vec::new();
    let mut previous_time: Option<DateTime<Utc>> = None;
    for (index, entry) in entries.iter().enumerate() {
        let time = DateTime::parse_from_rfc3339(&entry.created_at)
            .map_err(|_| PlcError::Invalid)?
            .with_timezone(&Utc);
        let state = record_state(&entry.operation)?;
        if entry.did != did
            || record_cid(&entry.operation)? != entry.cid
            || previous_time.is_some_and(|previous| time < previous)
        {
            return Err(PlcError::Invalid);
        }
        previous_time = Some(time);
        if index == 0 {
            if state.prev.is_some() || state.kind == "plc_tombstone" {
                return Err(PlcError::Invalid);
            }
            let hash = Sha256::digest(encode_json(&entry.operation)?);
            let encoded = multibase::encode(multibase::Base::Base32Lower, hash);
            if did != format!("did:plc:{}", &encoded[1..25]) {
                return Err(PlcError::Invalid);
            }
            record_signer_index(&entry.operation, &state.rotation_keys)?;
        } else {
            if entry.operation["type"] == "create" {
                return Err(PlcError::Invalid);
            }
            let parent = state.prev.as_ref().ok_or(PlcError::Invalid)?;
            let position = active
                .iter()
                .position(|i| entries[*i].cid == *parent)
                .ok_or(PlcError::Invalid)?;
            let keys = &states[active[position]].rotation_keys;
            let signer = record_signer_index(&entry.operation, keys)?;
            if position + 1 < active.len() {
                let displaced = &entries[active[position + 1]];
                let displaced_time = DateTime::parse_from_rfc3339(&displaced.created_at)
                    .map_err(|_| PlcError::Invalid)?
                    .with_timezone(&Utc);
                if signer >= record_signer_index(&displaced.operation, keys)?
                    || time - displaced_time > chrono::Duration::hours(72)
                {
                    return Err(PlcError::Invalid);
                }
                active.truncate(position + 1);
            }
        }
        active.push(index);
        states.push(state);
    }
    if active.is_empty()
        || entries
            .iter()
            .enumerate()
            .any(|(index, entry)| entry.nullified == active.contains(&index))
    {
        return Err(PlcError::Invalid);
    }
    let chain: Vec<_> = active.iter().map(|i| states[*i].clone()).collect();
    Ok(chain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn verifies_p256_rotation_signatures_and_rejects_malleability() {
        use p256::ecdsa::{Signature, SigningKey, signature::Signer};
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let point = key.verifying_key().to_encoded_point(true);
        let encoded = [vec![0x80, 0x24], point.as_bytes().to_vec()].concat();
        let did = format!(
            "did:key:{}",
            multibase::encode(multibase::Base::Base58Btc, encoded)
        );
        assert!(valid_key(&did));
        let mut high = None;
        for i in 0u32..100 {
            let message = i.to_be_bytes();
            let signature: Signature = key.sign(&message);
            if let Some(low) = signature.normalize_s() {
                assert_eq!(
                    verify_encoded(
                        &message,
                        Some(&URL_SAFE_NO_PAD.encode(signature.to_bytes())),
                        &did
                    ),
                    Err(PlcError::Signature)
                );
                assert_eq!(
                    verify_encoded(
                        &message,
                        Some(&URL_SAFE_NO_PAD.encode(low.to_bytes())),
                        &did
                    ),
                    Ok(())
                );
                high = Some(message);
                break;
            }
        }
        let message = high.expect("a high-S signature in the deterministic sample");
        assert_eq!(
            verify_encoded(&message, Some("AA"), &did),
            Err(PlcError::Signature)
        );
        assert_eq!(
            verify_encoded(&message, None, &did),
            Err(PlcError::Signature)
        );
        let invalid = format!(
            "did:key:{}",
            multibase::encode(multibase::Base::Base58Btc, [0u8; 35])
        );
        assert!(!valid_key(&invalid));
        assert_eq!(
            verify_encoded(&message, Some("AA"), &invalid),
            Err(PlcError::Invalid)
        );
    }

    #[test]
    fn rejects_invalid_rotation_documents_and_signatures() {
        let key = SigningKey::from_slice(&[4; 32]).unwrap();
        let other = SigningKey::from_slice(&[5; 32]).unwrap();
        let did_key = format!("did:key:{}", repository_public_key_multibase(&key));
        let op = Operation {
            kind: "plc_operation".into(),
            rotation_keys: vec![did_key.clone()],
            verification_methods: BTreeMap::from([("atproto".into(), did_key.clone())]),
            also_known_as: vec![],
            services: BTreeMap::from([(
                "atproto_pds".into(),
                Service {
                    kind: "AtprotoPersonalDataServer".into(),
                    endpoint: "https://pds.example.com".into(),
                },
            )]),
            prev: None,
            sig: None,
        };
        let mut invalid = Vec::new();
        let mut v = op.clone();
        v.kind = "other".into();
        invalid.push(v);
        let mut v = op.clone();
        v.rotation_keys.clear();
        invalid.push(v);
        let mut v = op.clone();
        v.rotation_keys.push(did_key.clone());
        invalid.push(v);
        let mut v = op.clone();
        v.rotation_keys = vec!["did:key:zbad".into()];
        invalid.push(v);
        let mut v = op.clone();
        v.verification_methods.clear();
        invalid.push(v);
        let mut v = op.clone();
        v.services.get_mut("atproto_pds").unwrap().endpoint = "http://pds.example.com".into();
        invalid.push(v);
        let mut v = op.clone();
        v.prev = Some("bad-cid".into());
        invalid.push(v);
        for v in invalid {
            assert!(!valid_operation(&v));
            assert!(matches!(sign_operation(v, &key), Err(PlcError::Invalid)));
        }
        assert!(matches!(
            sign_operation(op.clone(), &other),
            Err(PlcError::Invalid)
        ));
        let signed = sign_operation(op.clone(), &key).unwrap();
        assert!(matches!(
            sign_operation(signed.clone(), &key),
            Err(PlcError::Invalid)
        ));
        assert_eq!(
            verify_operation(&signed, "did:key:bad"),
            Err(PlcError::Invalid)
        );
        let mut bad = signed.clone();
        bad.sig = None;
        assert_eq!(verify_operation(&bad, &did_key), Err(PlcError::Signature));
        bad.sig = Some("!".into());
        assert_eq!(verify_operation(&bad, &did_key), Err(PlcError::Signature));
        bad.sig = Some(URL_SAFE_NO_PAD.encode([0; 64]));
        assert_eq!(verify_operation(&bad, &did_key), Err(PlcError::Signature));
        let mut oversized = op;
        oversized.also_known_as = vec!["x".repeat(8000)];
        assert!(matches!(
            sign_operation(oversized, &key),
            Err(PlcError::Invalid)
        ));
    }

    #[test]
    fn public_audit_fixture() {
        let bytes = include_bytes!("../tests/fixtures/atproto-public-plc-audit.json");
        let audit: Vec<AuditEntry> = serde_json::from_slice(bytes).unwrap();
        assert!(!verify_audit(&audit[0].did, &audit).unwrap().is_empty());
    }

    #[test]
    fn audit_verifies_original_legacy_bytes_and_tombstone_recovery() {
        use serde_json::json;
        let high = SigningKey::from_slice(&[3; 32]).unwrap();
        let low = SigningKey::from_slice(&[4; 32]).unwrap();
        let key = |k: &SigningKey| format!("did:key:{}", repository_public_key_multibase(k));
        let sign = |mut value: serde_json::Value, k: &SigningKey| {
            let sig = URL_SAFE_NO_PAD.encode(sign_commit(k, &encode_json(&value).unwrap()));
            value["sig"] = json!(sig);
            value
        };
        let genesis = sign(
            json!({
                "type":"create", "signingKey":key(&low), "recoveryKey":key(&high),
                "handle":"alice.example.com", "service":"https://pds.example.com", "prev":null
            }),
            &high,
        );
        let encoded = multibase::encode(
            multibase::Base::Base32Lower,
            Sha256::digest(encode_json(&genesis).unwrap()),
        );
        let did = format!("did:plc:{}", &encoded[1..25]);
        let parent = record_cid(&genesis).unwrap();
        let tomb = sign(json!({"type":"plc_tombstone", "prev":parent}), &low);
        let recovery = sign(
            json!({
                "type":"plc_tombstone", "prev":parent
            }),
            &high,
        );
        let entry = |operation: serde_json::Value, date: &str, nullified| AuditEntry {
            did: did.clone(),
            cid: record_cid(&operation).unwrap(),
            operation,
            created_at: date.into(),
            nullified,
        };
        let audit = vec![
            entry(genesis, "2026-01-01T00:00:00Z", false),
            entry(tomb, "2026-01-02T00:00:00Z", true),
            entry(recovery, "2026-01-03T00:00:00Z", false),
        ];
        let chain = verify_audit(&did, &audit).unwrap();
        assert_eq!(chain[0].rotation_keys, vec![key(&high), key(&low)]);
        assert_eq!(chain[1].kind, "plc_tombstone");
    }

    #[test]
    fn audit_accepts_authorized_recovery_and_rejects_invalid_history() {
        let high = SigningKey::from_slice(&[1; 32]).unwrap();
        let low = SigningKey::from_slice(&[2; 32]).unwrap();
        let key = |k: &SigningKey| format!("did:key:{}", repository_public_key_multibase(k));
        let genesis = sign_operation(
            Operation {
                kind: "plc_operation".into(),
                rotation_keys: vec![key(&high), key(&low)],
                verification_methods: BTreeMap::from([("atproto".into(), key(&low))]),
                also_known_as: vec![],
                services: BTreeMap::from([(
                    "atproto_pds".into(),
                    Service {
                        kind: "AtprotoPersonalDataServer".into(),
                        endpoint: "https://api.example.com".into(),
                    },
                )]),
                prev: None,
                sig: None,
            },
            &high,
        )
        .unwrap();
        let did = genesis_did(&genesis).unwrap();
        let mut next = genesis.clone();
        next.prev = Some(operation_cid(&genesis).unwrap());
        next.sig = None;
        let displaced = sign_operation(next.clone(), &low).unwrap();
        next.also_known_as.push("at://recovered.example.com".into());
        let recovery = sign_operation(next, &high).unwrap();
        let entry = |operation: Operation, created_at: &str, nullified| AuditEntry {
            did: did.clone(),
            cid: operation_cid(&operation).unwrap(),
            operation: serde_json::to_value(operation).unwrap(),
            created_at: created_at.into(),
            nullified,
        };
        let mut audit = vec![
            entry(genesis, "2026-01-01T00:00:00Z", false),
            entry(displaced, "2026-01-02T00:00:00Z", true),
            entry(recovery, "2026-01-03T00:00:00Z", false),
        ];
        assert_eq!(verify_audit(&did, &audit).unwrap().len(), 2);
        audit[2].created_at = "2026-01-06T00:00:00Z".into();
        assert!(verify_audit(&did, &audit).is_err());
        audit[2].created_at = "2026-01-03T00:00:00Z".into();
        audit[1].nullified = false;
        assert!(verify_audit(&did, &audit).is_err());
        audit[1].nullified = true;
        audit[2].cid = audit[1].cid.clone();
        assert!(verify_audit(&did, &audit).is_err());
    }

    #[test]
    fn genesis_is_signed_and_bound_to_its_content() {
        let rotation = SigningKey::from_slice(&[1; 32]).unwrap();
        let signing = SigningKey::from_slice(&[2; 32]).unwrap();
        let rotation_did = format!("did:key:{}", repository_public_key_multibase(&rotation));
        let op = Operation {
            kind: "plc_operation".into(),
            rotation_keys: vec![rotation_did.clone()],
            verification_methods: BTreeMap::from([(
                "atproto".into(),
                format!("did:key:{}", repository_public_key_multibase(&signing)),
            )]),
            also_known_as: vec!["at://alice.example.com".into()],
            services: BTreeMap::from([(
                "atproto_pds".into(),
                Service {
                    kind: "AtprotoPersonalDataServer".into(),
                    endpoint: "https://api.example.com".into(),
                },
            )]),
            prev: None,
            sig: None,
        };
        let signed = sign_operation(op, &rotation).unwrap();
        verify_operation(&signed, &rotation_did).unwrap();
        let did = genesis_did(&signed).unwrap();
        assert_eq!(did.len(), 32);
        assert!(did.starts_with("did:plc:"));
        assert!(operation_cid(&signed).unwrap().starts_with("bafy"));
        let mut tampered = signed.clone();
        tampered.also_known_as[0] = "at://mallory.example.com".into();
        assert!(verify_operation(&tampered, &rotation_did).is_err());
        assert_ne!(genesis_did(&tampered).unwrap(), did);
        tampered.prev = Some(operation_cid(&signed).unwrap());
        assert!(genesis_did(&tampered).is_err());
    }
    #[test]
    fn chain_requires_previous_rotation_authority_and_exact_cid() {
        let first_key = SigningKey::from_slice(&[1; 32]).unwrap();
        let next_key = SigningKey::from_slice(&[2; 32]).unwrap();
        let first_did = format!("did:key:{}", repository_public_key_multibase(&first_key));
        let next_did = format!("did:key:{}", repository_public_key_multibase(&next_key));
        let genesis = sign_operation(
            Operation {
                kind: "plc_operation".into(),
                rotation_keys: vec![first_did.clone()],
                verification_methods: BTreeMap::from([("atproto".into(), next_did.clone())]),
                also_known_as: vec!["at://alice.example.com".into()],
                services: BTreeMap::from([(
                    "atproto_pds".into(),
                    Service {
                        kind: "AtprotoPersonalDataServer".into(),
                        endpoint: "https://api.example.com".into(),
                    },
                )]),
                prev: None,
                sig: None,
            },
            &first_key,
        )
        .unwrap();
        let did = genesis_did(&genesis).unwrap();
        let mut update = genesis.clone();
        update.prev = Some(operation_cid(&genesis).unwrap());
        update.rotation_keys = vec![next_did];
        update.sig = None;
        let forged = sign_operation(update.clone(), &next_key).unwrap();
        assert_eq!(
            verify_chain(&did, &[genesis.clone(), forged]),
            Err(PlcError::Signature)
        );
        let signed = sign_operation(update, &first_key).unwrap();
        assert!(verify_chain(&did, &[genesis.clone(), signed.clone()]).is_ok());
        let mut wrong_prev = signed;
        wrong_prev.prev = None;
        assert!(verify_chain(&did, &[genesis, wrong_prev]).is_err());
    }

    #[test]
    fn verifies_p256_rotation_keys() {
        use p256::ecdsa::{Signature, SigningKey as P256Key, signature::Signer};
        let key = P256Key::from_slice(&[3; 32]).unwrap();
        let mut encoded = vec![0x80, 0x24];
        encoded.extend_from_slice(key.verifying_key().to_encoded_point(true).as_bytes());
        let did_key = format!(
            "did:key:{}",
            multibase::encode(multibase::Base::Base58Btc, encoded)
        );
        let mut op = Operation {
            kind: "plc_operation".into(),
            rotation_keys: vec![did_key.clone()],
            verification_methods: BTreeMap::from([("atproto".into(), did_key.clone())]),
            also_known_as: vec!["at://alice.example.com".into()],
            services: BTreeMap::from([(
                "atproto_pds".into(),
                Service {
                    kind: "AtprotoPersonalDataServer".into(),
                    endpoint: "https://api.example.com".into(),
                },
            )]),
            prev: None,
            sig: None,
        };
        let signature: Signature = key.sign(&encode(&op).unwrap());
        let signature = signature.normalize_s().unwrap_or(signature);
        op.sig = Some(URL_SAFE_NO_PAD.encode(signature.to_bytes()));
        assert!(verify_operation(&op, &did_key).is_ok());
        assert!(verify_chain(&genesis_did(&op).unwrap(), &[op]).is_ok());
    }
}
