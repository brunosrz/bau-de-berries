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
            base == multibase::Base::Base58Btc
                && bytes.len() == 35
                && bytes[..2] == [0xe7, 0x01]
                && k256::ecdsa::VerifyingKey::from_sec1_bytes(&bytes[2..]).is_ok()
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
    let sig = op.sig.as_ref().ok_or(PlcError::Signature)?;
    let raw = URL_SAFE_NO_PAD
        .decode(sig)
        .map_err(|_| PlcError::Signature)?;
    if URL_SAFE_NO_PAD.encode(&raw) != *sig {
        return Err(PlcError::Signature);
    }
    let signature = k256::ecdsa::Signature::from_slice(&raw).map_err(|_| PlcError::Signature)?;
    if signature.normalize_s().is_some() {
        return Err(PlcError::Signature);
    }
    let (_, key) = multibase::decode(trusted_key.trim_start_matches("did:key:"))
        .map_err(|_| PlcError::Invalid)?;
    let mut unsigned = op.clone();
    unsigned.sig = None;
    verify_commit_signature(&key[2..], &encode(&unsigned)?, &raw).map_err(|_| PlcError::Signature)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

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
}
