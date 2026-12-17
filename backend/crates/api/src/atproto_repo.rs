//! Deterministic AT Protocol v3 repository structures and CAR v1 archives.

use crate::atproto_crypto::{sign_commit, verify_commit_signature};
use cid::{Cid, multihash::Multihash};
use ipld_core::ipld::Ipld;
use k256::ecdsa::SigningKey;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
};
use thiserror::Error;

const MAX_RECORDS: usize = 100_000;
const MAX_NODE_ENTRIES: usize = 4_096;
const MAX_CAR_BYTES: usize = 64 * 1024 * 1024;
const MAX_CAR_BLOCKS: usize = 200_000;
const DAG_CBOR: u64 = 0x71;
const SHA256: u64 = 0x12;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum RepoError {
    #[error("invalid repository path or CID")]
    InvalidEntry,
    #[error("repository or archive exceeds limits")]
    Limit,
    #[error("invalid revision or DID")]
    InvalidCommit,
    #[error("invalid or noncanonical DAG-CBOR")]
    Encoding,
    #[error("invalid CAR archive")]
    InvalidCar,
    #[error("commit signature is invalid")]
    Signature,
}

pub type Blocks = BTreeMap<Cid, Vec<u8>>;

/// Encodes an XRPC binary firehose message using the AT Protocol framing format.
pub fn encode_stream_message(kind: &str, body: &Ipld) -> Result<Vec<u8>, RepoError> {
    let header = Ipld::Map(BTreeMap::from([
        ("op".into(), Ipld::Integer(1)),
        ("t".into(), Ipld::String(format!("#{kind}"))),
    ]));
    let mut bytes = encode(&header)?;
    bytes.extend(encode(body)?);
    Ok(bytes)
}

pub struct CommitEvent<'a> {
    pub seq: i64,
    pub did: &'a str,
    pub commit: Cid,
    pub rev: &'a str,
    pub previous_rev: Option<&'a str>,
    pub previous_root: Option<Cid>,
    pub blocks: &'a [u8],
    pub operations: &'a serde_json::Value,
    pub time: &'a str,
}

/// Encodes a signed repository commit event with CID links and a CAR byte string.
pub fn encode_commit_event(event: CommitEvent<'_>) -> Result<Vec<u8>, RepoError> {
    let ops = event.operations.as_array().ok_or(RepoError::InvalidEntry)?;
    if ops.len() > 200
        || event.blocks.len() > 2_000_000
        || !valid_tid(event.rev)
        || event.previous_rev.is_some_and(|rev| !valid_tid(rev))
    {
        return Err(RepoError::InvalidEntry);
    }
    let mut encoded_ops = Vec::new();
    for op in ops {
        let action = op["action"].as_str().ok_or(RepoError::InvalidEntry)?;
        let path = op["path"].as_str().ok_or(RepoError::InvalidEntry)?;
        if !matches!(action, "create" | "update" | "delete") {
            return Err(RepoError::InvalidEntry);
        }
        let link = |value: &serde_json::Value| -> Result<Ipld, RepoError> {
            if value.is_null() {
                return Ok(Ipld::Null);
            }
            let cid: Cid = value
                .as_str()
                .ok_or(RepoError::InvalidEntry)?
                .parse()
                .map_err(|_| RepoError::InvalidEntry)?;
            if !blessed_cid(&cid) {
                return Err(RepoError::InvalidEntry);
            }
            Ok(Ipld::Link(cid))
        };
        let mut fields = BTreeMap::from([
            ("action".into(), Ipld::String(action.into())),
            ("path".into(), Ipld::String(path.into())),
            ("cid".into(), link(&op["cid"])?),
        ]);
        if let Some(prev) = op.get("prev").filter(|v| !v.is_null()) {
            fields.insert("prev".into(), link(prev)?);
        }
        encoded_ops.push(Ipld::Map(fields));
    }
    let mut body = BTreeMap::from([
        ("seq".into(), Ipld::Integer(i128::from(event.seq))),
        ("rebase".into(), Ipld::Bool(false)),
        ("tooBig".into(), Ipld::Bool(false)),
        ("repo".into(), Ipld::String(event.did.into())),
        ("commit".into(), Ipld::Link(event.commit)),
        ("rev".into(), Ipld::String(event.rev.into())),
        (
            "since".into(),
            event
                .previous_rev
                .map_or(Ipld::Null, |rev| Ipld::String(rev.into())),
        ),
        ("blocks".into(), Ipld::Bytes(event.blocks.to_vec())),
        ("ops".into(), Ipld::List(encoded_ops)),
        ("blobs".into(), Ipld::List(Vec::new())),
        ("time".into(), Ipld::String(event.time.into())),
    ]);
    if let Some(root) = event.previous_root {
        body.insert("prevData".into(), Ipld::Link(root));
    }
    encode_stream_message("commit", &Ipld::Map(body))
}

#[derive(Debug)]
pub struct Mst {
    pub root: Cid,
    pub blocks: Blocks,
}

#[derive(Debug)]
pub struct SignedCommit {
    pub cid: Cid,
    pub bytes: Vec<u8>,
}

fn encode(value: &Ipld) -> Result<Vec<u8>, RepoError> {
    serde_ipld_dagcbor::to_vec(value).map_err(|_| RepoError::Encoding)
}

fn cid_for(bytes: &[u8]) -> Result<Cid, RepoError> {
    let hash =
        Multihash::<64>::wrap(SHA256, &Sha256::digest(bytes)).map_err(|_| RepoError::Encoding)?;
    Ok(Cid::new_v1(DAG_CBOR, hash))
}

fn blessed_cid(cid: &Cid) -> bool {
    cid.version() == cid::Version::V1
        && cid.codec() == DAG_CBOR
        && cid.hash().code() == SHA256
        && cid.hash().size() == 32
}

/// The number of leading zero pairs in SHA-256(key), as defined by the MST spec.
pub fn key_depth(key: &[u8]) -> usize {
    let hash = Sha256::digest(key);
    let zero_bits = hash
        .iter()
        .map(|byte| byte.leading_zeros() as usize)
        .take_while(|bits| *bits == 8)
        .count()
        * 8;
    let remaining = hash
        .get(zero_bits / 8)
        .map_or(0, |byte| byte.leading_zeros() as usize);
    (zero_bits + remaining) / 2
}

fn common_prefix(left: &[u8], right: &[u8]) -> usize {
    left.iter().zip(right).take_while(|(a, b)| a == b).count()
}

/// Builds the unique MST for a sorted mapping of repo paths to record CIDs.
pub fn build_mst(records: &BTreeMap<String, Cid>) -> Result<Mst, RepoError> {
    if records.len() > MAX_RECORDS {
        return Err(RepoError::Limit);
    }
    let mut entries = Vec::with_capacity(records.len());
    for (path, cid) in records {
        let uri = format!("at://did:web:example.com/{path}");
        if crate::atproto_data::parse_at_uri(&uri).is_err() || !blessed_cid(cid) {
            return Err(RepoError::InvalidEntry);
        }
        entries.push((path.as_bytes(), *cid, key_depth(path.as_bytes())));
    }
    let mut blocks = Blocks::new();
    let root = if entries.is_empty() {
        store_node(None, Vec::new(), &mut blocks)?
    } else {
        let level = entries.iter().map(|entry| entry.2).max().unwrap_or(0);
        build_level(&entries, level, &mut blocks)?
    };
    Ok(Mst { root, blocks })
}

fn build_level(
    entries: &[(&[u8], Cid, usize)],
    level: usize,
    blocks: &mut Blocks,
) -> Result<Cid, RepoError> {
    let positions: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| (entry.2 == level).then_some(index))
        .collect();
    if positions.len() > MAX_NODE_ENTRIES {
        return Err(RepoError::Limit);
    }
    let first = positions.first().copied().unwrap_or(entries.len());
    let left = if first > 0 {
        Some(build_level(
            &entries[..first],
            level.checked_sub(1).ok_or(RepoError::InvalidEntry)?,
            blocks,
        )?)
    } else {
        None
    };
    let mut encoded_entries = Vec::with_capacity(positions.len());
    let mut previous: &[u8] = &[];
    for (offset, index) in positions.iter().copied().enumerate() {
        let (key, value, _) = entries[index];
        let next = positions.get(offset + 1).copied().unwrap_or(entries.len());
        let tree = if index + 1 < next {
            Some(build_level(
                &entries[index + 1..next],
                level.checked_sub(1).ok_or(RepoError::InvalidEntry)?,
                blocks,
            )?)
        } else {
            None
        };
        let prefix = common_prefix(previous, key);
        encoded_entries.push(Ipld::Map(BTreeMap::from([
            ("p".into(), Ipld::Integer(prefix as i128)),
            ("k".into(), Ipld::Bytes(key[prefix..].to_vec())),
            ("v".into(), Ipld::Link(value)),
            ("t".into(), tree.map_or(Ipld::Null, Ipld::Link)),
        ])));
        previous = key;
    }
    store_node(left, encoded_entries, blocks)
}

fn store_node(
    left: Option<Cid>,
    entries: Vec<Ipld>,
    blocks: &mut Blocks,
) -> Result<Cid, RepoError> {
    let node = Ipld::Map(BTreeMap::from([
        ("l".into(), left.map_or(Ipld::Null, Ipld::Link)),
        ("e".into(), Ipld::List(entries)),
    ]));
    let bytes = encode(&node)?;
    let cid = cid_for(&bytes)?;
    blocks.insert(cid, bytes);
    Ok(cid)
}

pub(crate) fn valid_tid(rev: &str) -> bool {
    const ALPHABET: &[u8] = b"234567abcdefghijklmnopqrstuvwxyz";
    rev.len() == 13
        && rev.as_bytes()[0].is_ascii()
        && ALPHABET[..16].contains(&rev.as_bytes()[0])
        && rev.bytes().all(|b| ALPHABET.contains(&b))
}

fn commit_fields(did: &str, rev: &str, root: Cid) -> Result<BTreeMap<String, Ipld>, RepoError> {
    if !did.starts_with("did:")
        || did.len() > 2048
        || did.chars().any(char::is_control)
        || !valid_tid(rev)
        || !blessed_cid(&root)
    {
        return Err(RepoError::InvalidCommit);
    }
    Ok(BTreeMap::from([
        ("did".into(), Ipld::String(did.into())),
        ("version".into(), Ipld::Integer(3)),
        ("data".into(), Ipld::Link(root)),
        ("rev".into(), Ipld::String(rev.into())),
        ("prev".into(), Ipld::Null),
    ]))
}

/// Signs a v3 commit over its canonical unsigned DAG-CBOR representation.
pub fn sign_repository_commit(
    key: &SigningKey,
    did: &str,
    rev: &str,
    root: Cid,
) -> Result<SignedCommit, RepoError> {
    let mut fields = commit_fields(did, rev, root)?;
    let unsigned = encode(&Ipld::Map(fields.clone()))?;
    fields.insert("sig".into(), Ipld::Bytes(sign_commit(key, &unsigned)));
    let bytes = encode(&Ipld::Map(fields))?;
    Ok(SignedCommit {
        cid: cid_for(&bytes)?,
        bytes,
    })
}

/// Verifies the signature and canonical encoding of a v3 commit block.
pub fn verify_repository_commit(bytes: &[u8], public_key: &[u8]) -> Result<(), RepoError> {
    verify_repository_commit_curve(bytes, public_key, false)
}

fn verify_repository_commit_curve(
    bytes: &[u8],
    public_key: &[u8],
    p256: bool,
) -> Result<(), RepoError> {
    let value: Ipld = serde_ipld_dagcbor::from_slice(bytes).map_err(|_| RepoError::Encoding)?;
    if encode(&value)? != bytes {
        return Err(RepoError::Encoding);
    }
    let Ipld::Map(mut fields) = value else {
        return Err(RepoError::InvalidCommit);
    };
    let Some(Ipld::Bytes(signature)) = fields.remove("sig") else {
        return Err(RepoError::InvalidCommit);
    };
    let (Some(Ipld::String(did)), Some(Ipld::String(rev)), Some(Ipld::Link(root))) =
        (fields.get("did"), fields.get("rev"), fields.get("data"))
    else {
        return Err(RepoError::InvalidCommit);
    };
    if fields != commit_fields(did, rev, *root)? {
        return Err(RepoError::InvalidCommit);
    }
    let unsigned = encode(&Ipld::Map(fields))?;
    if p256 {
        crate::atproto_crypto::verify_p256_signature(public_key, &unsigned, &signature)
            .map_err(|_| RepoError::Signature)
    } else {
        let sig =
            k256::ecdsa::Signature::from_slice(&signature).map_err(|_| RepoError::Signature)?;
        if sig.normalize_s().is_some() {
            return Err(RepoError::Signature);
        }
        verify_commit_signature(public_key, &unsigned, &signature).map_err(|_| RepoError::Signature)
    }
}

/// Extracts the tree root from a stored canonical commit.
pub fn commit_data_root(bytes: &[u8]) -> Result<Cid, RepoError> {
    let value: Ipld = serde_ipld_dagcbor::from_slice(bytes).map_err(|_| RepoError::Encoding)?;
    if encode(&value)? != bytes {
        return Err(RepoError::Encoding);
    }
    let Ipld::Map(fields) = value else {
        return Err(RepoError::InvalidCommit);
    };
    match fields.get("data") {
        Some(Ipld::Link(root)) if blessed_cid(root) => Ok(*root),
        _ => Err(RepoError::InvalidCommit),
    }
}

fn write_varint(mut value: usize, output: &mut Vec<u8>) {
    while value >= 128 {
        output.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    output.push(value as u8);
}

fn read_varint(input: &[u8], offset: &mut usize) -> Result<usize, RepoError> {
    let start = *offset;
    let mut value = 0usize;
    for shift in (0..usize::BITS).step_by(7) {
        let byte = *input.get(*offset).ok_or(RepoError::InvalidCar)?;
        *offset += 1;
        let part = usize::from(byte & 0x7f);
        if part > (usize::MAX >> shift) {
            return Err(RepoError::InvalidCar);
        }
        value |= part << shift;
        if byte & 0x80 == 0 {
            if *offset - start > 1 && part == 0 {
                return Err(RepoError::InvalidCar);
            }
            return Ok(value);
        }
    }
    Err(RepoError::InvalidCar)
}

/// Exports blocks as a CAR v1 archive with the commit first.
pub fn export_car(root: Cid, blocks: &Blocks) -> Result<Vec<u8>, RepoError> {
    export_car_with_roots(&[root], blocks)
}

/// Exports a CAR with optional roots, as used by `com.atproto.sync.getBlocks`.
pub fn export_car_with_roots(roots: &[Cid], blocks: &Blocks) -> Result<Vec<u8>, RepoError> {
    if blocks.len() > MAX_CAR_BLOCKS
        || roots.len() > 16
        || roots.iter().any(|root| !blocks.contains_key(root))
    {
        return Err(RepoError::InvalidCar);
    }
    let header = encode(&Ipld::Map(BTreeMap::from([
        (
            "roots".into(),
            Ipld::List(roots.iter().copied().map(Ipld::Link).collect()),
        ),
        ("version".into(), Ipld::Integer(1)),
    ])))?;
    let mut output = Vec::new();
    write_varint(header.len(), &mut output);
    output.extend(header);
    for (cid, block) in roots
        .iter()
        .map(|root| (root, &blocks[root]))
        .chain(blocks.iter().filter(|(cid, _)| !roots.contains(cid)))
    {
        if !blessed_cid(cid) || cid_for(block)? != *cid {
            return Err(RepoError::InvalidCar);
        }
        let cid_bytes = cid.to_bytes();
        let size = cid_bytes
            .len()
            .checked_add(block.len())
            .ok_or(RepoError::Limit)?;
        if output.len().saturating_add(size).saturating_add(10) > MAX_CAR_BYTES {
            return Err(RepoError::Limit);
        }
        write_varint(size, &mut output);
        output.extend(cid_bytes);
        output.extend(block);
    }
    Ok(output)
}

/// Reads a bounded CAR v1 archive and verifies each block's CID before returning it.
/// Callers must additionally verify reachability and repository ownership before import.
pub fn read_car(bytes: &[u8]) -> Result<(Vec<Cid>, Blocks), RepoError> {
    if bytes.len() > MAX_CAR_BYTES {
        return Err(RepoError::Limit);
    }
    let mut offset = 0;
    let header_len = read_varint(bytes, &mut offset)?;
    let header_end = offset
        .checked_add(header_len)
        .filter(|end| *end <= bytes.len())
        .ok_or(RepoError::InvalidCar)?;
    let header: Ipld = serde_ipld_dagcbor::from_slice(&bytes[offset..header_end])
        .map_err(|_| RepoError::InvalidCar)?;
    offset = header_end;
    let Ipld::Map(header) = header else {
        return Err(RepoError::InvalidCar);
    };
    if header.get("version") != Some(&Ipld::Integer(1)) {
        return Err(RepoError::InvalidCar);
    }
    let Some(Ipld::List(root_values)) = header.get("roots") else {
        return Err(RepoError::InvalidCar);
    };
    if root_values.len() > 16 {
        return Err(RepoError::InvalidCar);
    }
    let roots = root_values
        .iter()
        .map(|value| match value {
            Ipld::Link(cid) if blessed_cid(cid) => Ok(*cid),
            _ => Err(RepoError::InvalidCar),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut blocks = Blocks::new();
    let mut count = 0;
    while offset < bytes.len() {
        count += 1;
        if count > MAX_CAR_BLOCKS {
            return Err(RepoError::Limit);
        }
        let size = read_varint(bytes, &mut offset)?;
        let end = offset
            .checked_add(size)
            .filter(|end| *end <= bytes.len())
            .ok_or(RepoError::InvalidCar)?;
        let mut cursor = Cursor::new(&bytes[offset..end]);
        let cid = Cid::read_bytes(&mut cursor).map_err(|_| RepoError::InvalidCar)?;
        let block = &bytes[offset + cursor.position() as usize..end];
        if !blessed_cid(&cid) || cid_for(block)? != cid {
            return Err(RepoError::InvalidCar);
        }
        blocks.insert(cid, block.to_vec());
        offset = end;
    }
    if roots.iter().any(|root| !blocks.contains_key(root)) {
        return Err(RepoError::InvalidCar);
    }
    Ok((roots, blocks))
}

/// A fully verified repository snapshot. Only reachable record blocks are returned.
#[derive(Debug)]
pub struct VerifiedRepository {
    pub did: String,
    pub rev: String,
    pub records: BTreeMap<String, Cid>,
}

/// Verifies a complete CAR against the expected identity and its resolved signing key.
/// This deliberately rejects partial CARs and noncanonical or shared MST nodes.
pub fn verify_repository_car(
    car: &[u8],
    expected_did: &str,
    public_key: &[u8],
) -> Result<VerifiedRepository, RepoError> {
    verify_repository_car_curve(car, expected_did, public_key, false)
}

/// Verify a repository using the curve explicitly identified by its DID Multikey.
pub fn verify_repository_car_curve(
    car: &[u8],
    expected_did: &str,
    public_key: &[u8],
    p256: bool,
) -> Result<VerifiedRepository, RepoError> {
    let (roots, blocks) = read_car(car)?;
    if roots.len() != 1 {
        return Err(RepoError::InvalidCar);
    }
    let commit = blocks.get(&roots[0]).ok_or(RepoError::InvalidCar)?;
    verify_repository_commit_curve(commit, public_key, p256)?;
    let Ipld::Map(fields) =
        serde_ipld_dagcbor::from_slice(commit).map_err(|_| RepoError::Encoding)?
    else {
        return Err(RepoError::InvalidCommit);
    };
    let (Some(Ipld::String(did)), Some(Ipld::String(rev)), Some(Ipld::Link(root))) =
        (fields.get("did"), fields.get("rev"), fields.get("data"))
    else {
        return Err(RepoError::InvalidCommit);
    };
    if did != expected_did {
        return Err(RepoError::InvalidCommit);
    }
    let mut records = BTreeMap::new();
    let mut visited = BTreeSet::new();
    read_mst(*root, &blocks, &mut visited, &mut records, 0)?;
    // Rebuilding also checks ordering, key heights, prefix compression and tree shape.
    if build_mst(&records)?.root != *root {
        return Err(RepoError::InvalidEntry);
    }
    for (path, cid) in &records {
        let bytes = blocks.get(cid).ok_or(RepoError::InvalidCar)?;
        let record: Ipld =
            serde_ipld_dagcbor::from_slice(bytes).map_err(|_| RepoError::Encoding)?;
        let Ipld::Map(record) = record else {
            return Err(RepoError::InvalidEntry);
        };
        let collection = path.split('/').next().ok_or(RepoError::InvalidEntry)?;
        if record.get("$type") != Some(&Ipld::String(collection.into())) {
            return Err(RepoError::InvalidEntry);
        }
    }
    Ok(VerifiedRepository {
        did: did.clone(),
        rev: rev.clone(),
        records,
    })
}

/// Select the nodes on the search path, including a proof of absence if the key is missing.
pub fn mst_proof(
    root: Cid,
    blocks: &Blocks,
    path: &str,
) -> Result<(Blocks, Option<Cid>), RepoError> {
    let mut proof = Blocks::new();
    let mut current = Some(root);
    let mut found = None;
    while let Some(cid) = current {
        if proof.len() > 128 || proof.contains_key(&cid) {
            return Err(RepoError::Limit);
        }
        let bytes = blocks.get(&cid).ok_or(RepoError::InvalidCar)?;
        proof.insert(cid, bytes.clone());
        let node: Ipld = serde_ipld_dagcbor::from_slice(bytes).map_err(|_| RepoError::Encoding)?;
        let Ipld::Map(node) = node else {
            return Err(RepoError::InvalidEntry);
        };
        let Some(Ipld::List(entries)) = node.get("e") else {
            return Err(RepoError::InvalidEntry);
        };
        let link = |v: &Ipld| match v {
            Ipld::Null => Ok(None),
            Ipld::Link(cid) => Ok(Some(*cid)),
            _ => Err(RepoError::InvalidEntry),
        };
        current = link(node.get("l").ok_or(RepoError::InvalidEntry)?)?;
        let mut previous = Vec::<u8>::new();
        for entry in entries {
            let Ipld::Map(entry) = entry else {
                return Err(RepoError::InvalidEntry);
            };
            let (
                Some(Ipld::Integer(prefix)),
                Some(Ipld::Bytes(suffix)),
                Some(Ipld::Link(value)),
                Some(tree),
            ) = (
                entry.get("p"),
                entry.get("k"),
                entry.get("v"),
                entry.get("t"),
            )
            else {
                return Err(RepoError::InvalidEntry);
            };
            let prefix = usize::try_from(*prefix).map_err(|_| RepoError::InvalidEntry)?;
            if prefix > previous.len() {
                return Err(RepoError::InvalidEntry);
            }
            let mut key = previous[..prefix].to_vec();
            key.extend(suffix);
            match key.as_slice().cmp(path.as_bytes()) {
                std::cmp::Ordering::Equal => {
                    found = Some(*value);
                    current = None;
                    break;
                }
                std::cmp::Ordering::Greater => break,
                std::cmp::Ordering::Less => current = link(tree)?,
            }
            previous = key;
        }
    }
    Ok((proof, found))
}

fn read_mst(
    cid: Cid,
    blocks: &Blocks,
    visited: &mut BTreeSet<Cid>,
    records: &mut BTreeMap<String, Cid>,
    depth: usize,
) -> Result<(), RepoError> {
    if depth > 128 || !visited.insert(cid) || visited.len() > MAX_CAR_BLOCKS {
        return Err(RepoError::Limit);
    }
    let bytes = blocks.get(&cid).ok_or(RepoError::InvalidCar)?;
    let node: Ipld = serde_ipld_dagcbor::from_slice(bytes).map_err(|_| RepoError::Encoding)?;
    let Ipld::Map(node) = node else {
        return Err(RepoError::InvalidEntry);
    };
    let (Some(left), Some(Ipld::List(entries))) = (node.get("l"), node.get("e")) else {
        return Err(RepoError::InvalidEntry);
    };
    if node.len() != 2 || entries.len() > MAX_NODE_ENTRIES {
        return Err(RepoError::InvalidEntry);
    }
    match left {
        Ipld::Link(link) => read_mst(*link, blocks, visited, records, depth + 1)?,
        Ipld::Null => (),
        _ => return Err(RepoError::InvalidEntry),
    }
    let mut previous = Vec::<u8>::new();
    for entry in entries {
        let Ipld::Map(entry) = entry else {
            return Err(RepoError::InvalidEntry);
        };
        let (
            Some(Ipld::Integer(prefix)),
            Some(Ipld::Bytes(suffix)),
            Some(Ipld::Link(value)),
            Some(tree),
        ) = (
            entry.get("p"),
            entry.get("k"),
            entry.get("v"),
            entry.get("t"),
        )
        else {
            return Err(RepoError::InvalidEntry);
        };
        let prefix = usize::try_from(*prefix).map_err(|_| RepoError::InvalidEntry)?;
        if entry.len() != 4
            || prefix > previous.len()
            || prefix + suffix.len() > 1024
            || !blessed_cid(value)
        {
            return Err(RepoError::InvalidEntry);
        }
        let mut key = previous[..prefix].to_vec();
        key.extend(suffix);
        let path = String::from_utf8(key.clone()).map_err(|_| RepoError::InvalidEntry)?;
        if records.len() >= MAX_RECORDS || records.insert(path, *value).is_some() {
            return Err(RepoError::InvalidEntry);
        }
        previous = key;
        match tree {
            Ipld::Link(link) => read_mst(*link, blocks, visited, records, depth + 1)?,
            Ipld::Null => (),
            _ => return Err(RepoError::InvalidEntry),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atproto_crypto::derive_repository_signing_key;

    #[test]
    fn car_varints_reject_truncation_overflow_and_noncanonical_encodings() {
        for value in [0, 1, 127, 128, 255, 16383, 16384, usize::MAX] {
            let mut encoded = Vec::new();
            write_varint(value, &mut encoded);
            let mut offset = 0;
            assert_eq!(read_varint(&encoded, &mut offset), Ok(value));
            assert_eq!(offset, encoded.len());
            if encoded.len() > 1 {
                assert_eq!(
                    read_varint(&encoded[..encoded.len() - 1], &mut 0),
                    Err(RepoError::InvalidCar)
                );
            }
        }
        for bytes in [vec![], vec![0x80, 0], vec![0xff; 11], vec![0x80, 0x80, 0]] {
            assert_eq!(read_varint(&bytes, &mut 0), Err(RepoError::InvalidCar));
        }
    }

    #[test]
    fn malformed_car_headers_and_tree_nodes_are_rejected() {
        let headers = [
            Ipld::Null,
            Ipld::Map(BTreeMap::from([("version".into(), Ipld::Integer(2))])),
            Ipld::Map(BTreeMap::from([("version".into(), Ipld::Integer(1))])),
            Ipld::Map(BTreeMap::from([
                ("version".into(), Ipld::Integer(1)),
                ("roots".into(), Ipld::List(vec![Ipld::Null])),
            ])),
        ];
        for header in headers {
            let bytes = encode(&header).unwrap();
            let mut car = Vec::new();
            write_varint(bytes.len(), &mut car);
            car.extend(bytes);
            assert_eq!(read_car(&car), Err(RepoError::InvalidCar));
        }
        let nodes = [
            Ipld::Null,
            Ipld::Map(BTreeMap::new()),
            Ipld::Map(BTreeMap::from([
                ("l".into(), Ipld::Null),
                ("e".into(), Ipld::List(vec![Ipld::Null])),
            ])),
            Ipld::Map(BTreeMap::from([
                ("l".into(), Ipld::Bool(true)),
                ("e".into(), Ipld::List(vec![])),
            ])),
        ];
        for node in nodes {
            let bytes = encode(&node).unwrap();
            let cid = cid_for(&bytes).unwrap();
            let blocks = Blocks::from([(cid, bytes)]);
            assert!(read_mst(cid, &blocks, &mut BTreeSet::new(), &mut BTreeMap::new(), 0).is_err());
            assert!(mst_proof(cid, &blocks, "app.example.post/key").is_err());
        }
    }

    #[test]
    fn mst_commit_roots_match_bluesky_multi_operation_fixtures() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Fixture {
            comment: String,
            leaf_value: String,
            keys: Vec<String>,
            adds: Vec<String>,
            dels: Vec<String>,
            root_before_commit: String,
            root_after_commit: String,
        }
        // The upstream vectors use arbitrary MST keys, so exercise the tree builder
        // below the repository-path validation boundary.
        fn raw_root(records: &BTreeMap<String, Cid>) -> Cid {
            let entries: Vec<_> = records
                .iter()
                .map(|(key, value)| (key.as_bytes(), *value, super::key_depth(key.as_bytes())))
                .collect();
            let mut blocks = Blocks::new();
            super::build_level(
                &entries,
                entries.iter().map(|e| e.2).max().unwrap(),
                &mut blocks,
            )
            .unwrap()
        }
        let fixtures: Vec<Fixture> = serde_json::from_str(include_str!(
            "../tests/fixtures/bluesky-commit-proof-fixtures.json"
        ))
        .unwrap();
        assert_eq!(fixtures.len(), 6);
        for fixture in fixtures {
            let leaf: Cid = fixture.leaf_value.parse().unwrap();
            let mut records: BTreeMap<_, _> =
                fixture.keys.into_iter().map(|key| (key, leaf)).collect();
            assert_eq!(
                raw_root(&records).to_string(),
                fixture.root_before_commit,
                "{}",
                fixture.comment
            );
            let original = records.clone();
            for key in &fixture.adds {
                assert!(records.insert(key.clone(), leaf).is_none());
            }
            for key in &fixture.dels {
                assert_eq!(records.remove(key), Some(leaf));
            }
            assert_eq!(
                raw_root(&records).to_string(),
                fixture.root_after_commit,
                "{}",
                fixture.comment
            );
            for key in &fixture.dels {
                records.insert(key.clone(), leaf);
            }
            for key in &fixture.adds {
                records.remove(key);
            }
            assert_eq!(records, original);
            assert_eq!(raw_root(&records).to_string(), fixture.root_before_commit);
        }
    }

    #[test]
    fn tid_syntax_matches_bluesky_interop_fixtures() {
        for (fixture, expected) in [
            (include_str!("../tests/fixtures/tid_syntax_valid.txt"), true),
            (
                include_str!("../tests/fixtures/tid_syntax_invalid.txt"),
                false,
            ),
        ] {
            let mut count = 0;
            for value in fixture
                .lines()
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
            {
                assert_eq!(super::valid_tid(value), expected, "TID {value:?}");
                count += 1;
            }
            assert!(count > 0);
        }
    }

    #[test]
    fn roots_match_bluesky_reference_implementation() {
        // Reference vectors from atproto/packages/repo/tests/mst.test.ts.
        let value: Cid = "bafyreie5cvv4h45feadgeuwhbcutmh6t2ceseocckahdoe6uat64zmz454"
            .parse()
            .unwrap();
        assert_eq!(
            build_mst(&BTreeMap::new()).unwrap().root.to_string(),
            "bafyreie5737gdxlw5i64vzichcalba3z2v5n6icifvx5xytvske7mr3hpm"
        );
        for (keys, expected) in [
            (
                vec!["3jqfcqzm3fo2j"],
                "bafyreibj4lsc3aqnrvphp5xmrnfoorvru4wynt6lwidqbm2623a6tatzdu",
            ),
            (
                vec!["3jqfcqzm3fx2j"],
                "bafyreih7wfei65pxzhauoibu3ls7jgmkju4bspy4t2ha2qdjnzqvoy33ai",
            ),
            (
                vec![
                    "3jqfcqzm3fp2j",
                    "3jqfcqzm3fr2j",
                    "3jqfcqzm3fs2j",
                    "3jqfcqzm3ft2j",
                    "3jqfcqzm4fc2j",
                ],
                "bafyreicmahysq4n6wfuxo522m6dpiy7z7qzym3dzs756t5n7nfdgccwq7m",
            ),
        ] {
            let records = keys
                .into_iter()
                .map(|key| (format!("com.example.record/{key}"), value))
                .collect();
            assert_eq!(build_mst(&records).unwrap().root.to_string(), expected);
        }
    }

    #[test]
    fn depth_matches_bluesky_interop_vectors() {
        // CC0: bluesky-social/atproto-interop-tests/mst/key_heights.json
        for (key, depth) in [
            ("", 0),
            ("asdf", 0),
            ("blue", 1),
            ("2653ae71", 0),
            ("88bfafc7", 2),
            ("2a92d355", 4),
            ("884976f5", 6),
            ("app.bsky.feed.post/454397e440ec", 4),
            ("app.bsky.feed.post/9adeb165882c", 8),
        ] {
            assert_eq!(key_depth(key.as_bytes()), depth, "{key}");
        }
    }

    fn walk(cid: Cid, blocks: &Blocks, records: &mut BTreeMap<String, Cid>) {
        let node: Ipld = serde_ipld_dagcbor::from_slice(&blocks[&cid]).unwrap();
        let Ipld::Map(node) = node else {
            panic!("not a node")
        };
        if let Ipld::Link(left) = node["l"] {
            walk(left, blocks, records);
        }
        let Ipld::List(entries) = &node["e"] else {
            panic!("not entries")
        };
        let mut previous = Vec::new();
        for entry in entries {
            let Ipld::Map(entry) = entry else {
                panic!("not entry")
            };
            let Ipld::Integer(prefix) = entry["p"] else {
                panic!("not prefix")
            };
            let Ipld::Bytes(suffix) = &entry["k"] else {
                panic!("not key")
            };
            let mut key = previous[..prefix as usize].to_vec();
            key.extend(suffix);
            let Ipld::Link(value) = entry["v"] else {
                panic!("not value")
            };
            assert!(
                records
                    .insert(String::from_utf8(key.clone()).unwrap(), value)
                    .is_none()
            );
            previous = key;
            if let Ipld::Link(right) = entry["t"] {
                walk(right, blocks, records);
            }
        }
    }

    #[test]
    fn mst_is_deterministic_and_round_trips_all_paths() {
        let value = cid_for(b"record").unwrap();
        let records: BTreeMap<_, _> = (0..500)
            .map(|i| (format!("app.bsky.feed.post/{i:013}"), value))
            .collect();
        let first = build_mst(&records).unwrap();
        let second = build_mst(&records).unwrap();
        assert_eq!(first.root, second.root);
        assert_eq!(first.blocks, second.blocks);
        assert!(first.blocks.len() > 1);
        let mut restored = BTreeMap::new();
        walk(first.root, &first.blocks, &mut restored);
        assert_eq!(restored, records);
        assert!(build_mst(&BTreeMap::from([("invalid".into(), value)])).is_err());
        let empty = build_mst(&BTreeMap::new()).unwrap();
        assert_eq!(empty.blocks.len(), 1);
        let mut restored = BTreeMap::new();
        walk(empty.root, &empty.blocks, &mut restored);
        assert!(restored.is_empty());
    }

    #[test]
    fn proofs_select_only_the_search_path_for_present_and_absent_records() {
        let value = cid_for(b"record").unwrap();
        let entries: BTreeMap<_, _> = (0..500)
            .map(|i| (format!("app.bsky.feed.post/{i:013}"), value))
            .collect();
        let mst = build_mst(&entries).unwrap();
        for path in entries.keys() {
            let (proof, found) = mst_proof(mst.root, &mst.blocks, path).unwrap();
            assert_eq!(found, Some(value));
            assert!(proof.contains_key(&mst.root));
            assert!(proof.len() < mst.blocks.len());
        }
        for path in [
            "app.bsky.feed.post/!",
            "app.bsky.feed.post/0000000000200a",
            "app.bsky.feed.post/zzzz",
        ] {
            assert_eq!(mst_proof(mst.root, &mst.blocks, path).unwrap().1, None);
        }
    }

    #[test]
    fn signed_commit_and_car_detect_tampering() {
        let did = "did:plc:abcdefghijklmnopqrstuvwx";
        let key = derive_repository_signing_key(&[7; 32], did).unwrap();
        let other = derive_repository_signing_key(&[8; 32], did).unwrap();
        let record = encode(&Ipld::Map(BTreeMap::from([(
            "text".into(),
            Ipld::String("hello".into()),
        )])))
        .unwrap();
        let record_cid = cid_for(&record).unwrap();
        let mst = build_mst(&BTreeMap::from([(
            "app.bsky.feed.post/3jzfcijpj2z2a".into(),
            record_cid,
        )]))
        .unwrap();
        let commit = sign_repository_commit(&key, did, "3jzfcijpj2z2a", mst.root).unwrap();
        let public_key = key.verifying_key().to_encoded_point(true);
        verify_repository_commit(&commit.bytes, public_key.as_bytes()).unwrap();
        assert_eq!(
            verify_repository_commit(
                &commit.bytes,
                other.verifying_key().to_encoded_point(true).as_bytes()
            ),
            Err(RepoError::Signature)
        );
        assert!(sign_repository_commit(&key, did, "invalid", mst.root).is_err());
        let mut blocks = mst.blocks;
        blocks.insert(record_cid, record);
        blocks.insert(commit.cid, commit.bytes);
        let mut car = export_car(commit.cid, &blocks).unwrap();
        let (roots, decoded) = read_car(&car).unwrap();
        assert_eq!(roots, vec![commit.cid]);
        assert_eq!(decoded, blocks);
        *car.last_mut().unwrap() ^= 1;
        assert_eq!(read_car(&car), Err(RepoError::InvalidCar));
        assert!(read_car(&[0x80, 0]).is_err());
    }

    #[test]
    fn verifies_p256_repository_and_rejects_wrong_curve_and_identity() {
        use p256::ecdsa::{Signature, SigningKey, signature::Signer};
        let did = "did:plc:abcdefghijklmnopqrstuvwx";
        let key = SigningKey::from_slice(&[3; 32]).unwrap();
        let record = encode(&Ipld::Map(BTreeMap::from([(
            "$type".into(),
            Ipld::String("app.bsky.feed.post".into()),
        )])))
        .unwrap();
        let cid = cid_for(&record).unwrap();
        let records = BTreeMap::from([("app.bsky.feed.post/abc".into(), cid)]);
        let mst = build_mst(&records).unwrap();
        let mut fields = commit_fields(did, "3jzfcijpj2z2a", mst.root).unwrap();
        let unsigned = encode(&Ipld::Map(fields.clone())).unwrap();
        let signature: Signature = key.sign(&unsigned);
        let signature = signature.normalize_s().unwrap_or(signature);
        fields.insert("sig".into(), Ipld::Bytes(signature.to_bytes().to_vec()));
        let commit = encode(&Ipld::Map(fields)).unwrap();
        let root = cid_for(&commit).unwrap();
        let mut blocks = mst.blocks;
        blocks.insert(cid, record);
        blocks.insert(root, commit);
        let car = export_car(root, &blocks).unwrap();
        let public = key.verifying_key().to_encoded_point(true);
        assert_eq!(
            verify_repository_car_curve(&car, did, public.as_bytes(), true)
                .unwrap()
                .records,
            records
        );
        assert!(verify_repository_car_curve(&car, did, public.as_bytes(), false).is_err());
        assert!(
            verify_repository_car_curve(&car, "did:plc:other", public.as_bytes(), true).is_err()
        );
    }

    #[test]
    fn complete_car_requires_correct_identity_key_and_all_record_blocks() {
        let did = "did:plc:abcdefghijklmnopqrstuvwx";
        let key = derive_repository_signing_key(&[7; 32], did).unwrap();
        let public = key.verifying_key().to_encoded_point(true);
        let record = encode(&Ipld::Map(BTreeMap::from([(
            "$type".into(),
            Ipld::String("com.example.record".into()),
        )])))
        .unwrap();
        let cid = cid_for(&record).unwrap();
        let records = BTreeMap::from([("com.example.record/abc".into(), cid)]);
        let mst = build_mst(&records).unwrap();
        let commit = sign_repository_commit(&key, did, "3jzfcijpj2z2a", mst.root).unwrap();
        let mut blocks = mst.blocks;
        blocks.insert(commit.cid, commit.bytes);
        let incomplete = export_car(commit.cid, &blocks).unwrap();
        assert!(verify_repository_car(&incomplete, did, public.as_bytes()).is_err());
        blocks.insert(cid, record);
        let car = export_car(commit.cid, &blocks).unwrap();
        assert_eq!(
            verify_repository_car(&car, did, public.as_bytes())
                .unwrap()
                .records,
            records
        );
        assert!(verify_repository_car(&car, "did:plc:other", public.as_bytes()).is_err());
        let other = derive_repository_signing_key(&[8; 32], did).unwrap();
        assert!(
            verify_repository_car(
                &car,
                did,
                other.verifying_key().to_encoded_point(true).as_bytes()
            )
            .is_err()
        );
    }
}
