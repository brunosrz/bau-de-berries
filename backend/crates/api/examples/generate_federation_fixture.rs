// Generate a deterministic, test-only signed repository for Worker integration tests.
use api::atproto_repo::{build_mst, export_car, sign_repository_commit};
use base64::{Engine, engine::general_purpose::STANDARD};
use cid::{Cid, multihash::Multihash};
use ipld_core::ipld::Ipld;
use k256::ecdsa::SigningKey;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn main() {
    let did = "did:plc:abcdefghijklmnopqrstuvwx";
    let key = SigningKey::from_slice(&[7; 32]).unwrap();
    let mut blocks = BTreeMap::new();
    let mut records = BTreeMap::new();
    for (path, value) in [
        (
            "app.bsky.actor.profile/self",
            serde_json::json!({"$type":"app.bsky.actor.profile","displayName":"Alice","description":"Perfil de teste"}),
        ),
        (
            "app.bsky.feed.post/3jzfcijpj2z2a",
            serde_json::json!({"$type":"app.bsky.feed.post","text":"Olá","createdAt":"2026-01-01T00:00:00.000Z"}),
        ),
    ] {
        let value: Ipld = serde_json::from_value(value).unwrap();
        let bytes = serde_ipld_dagcbor::to_vec(&value).unwrap();
        let hash = Multihash::<64>::wrap(0x12, &Sha256::digest(&bytes)).unwrap();
        let cid = Cid::new_v1(0x71, hash);
        records.insert(path.to_owned(), cid);
        blocks.insert(cid, bytes);
    }
    let mst = build_mst(&records).unwrap();
    blocks.extend(mst.blocks);
    let commit = sign_repository_commit(&key, did, "3jzfcijpj2z2a", mst.root).unwrap();
    blocks.insert(commit.cid, commit.bytes);
    let car = export_car(commit.cid, &blocks).unwrap();
    let mut public = vec![0xe7, 0x01];
    public.extend_from_slice(key.verifying_key().to_encoded_point(true).as_bytes());
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "did": did,
            "publicKeyMultibase": multibase::encode(multibase::Base::Base58Btc, public),
            "carBase64": STANDARD.encode(car),
        }))
        .unwrap()
    );
}
