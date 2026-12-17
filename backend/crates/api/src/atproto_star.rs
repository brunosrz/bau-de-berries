//! Canonical STAR framing for AT Protocol archives.
use serde_json::Value;
const MAGIC: &[u8] = &[0x2a, 0x6c, 0x01, 0x00];
fn encode(value: &Value) -> Option<Vec<u8>> {
    serde_ipld_dagcbor::to_vec(&crate::atproto_data::json_to_ipld(value).ok()?).ok()
}
fn decode(bytes: &[u8]) -> Option<Value> {
    let ipld: ipld_core::ipld::Ipld = serde_ipld_dagcbor::from_slice(bytes).ok()?;
    let value = crate::atproto_data::ipld_to_json(ipld).ok()?;
    (encode(&value)?.as_slice() == bytes).then_some(value)
}
fn frame(out: &mut Vec<u8>, bytes: &[u8]) {
    let mut n = bytes.len();
    while n >= 128 {
        out.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend_from_slice(bytes);
}
fn take<'a>(input: &mut &'a [u8], max: usize) -> Option<&'a [u8]> {
    let mut size = 0usize;
    for i in 0..9 {
        let (&b, rest) = input.split_first()?;
        *input = rest;
        size = size.checked_add(usize::from(b & 127).checked_shl(7 * i)?)?;
        if b < 128 {
            if (i > 0 && b == 0) || size > max || size > input.len() {
                return None;
            }
            let (frame, rest) = input.split_at(size);
            *input = rest;
            return Some(frame);
        }
    }
    None
}
pub(crate) fn write(meta: &Value, pairs: &[(String, Value)]) -> Option<Vec<u8>> {
    let mut out = MAGIC.to_vec();
    frame(&mut out, &encode(meta)?);
    for (key, value) in pairs {
        out.push(1);
        frame(&mut out, key.as_bytes());
        frame(&mut out, &encode(value)?);
    }
    out.push(0);
    Some(out)
}
pub(crate) fn read(bytes: &[u8]) -> Option<(Value, Vec<(String, Value)>)> {
    let mut input = bytes.strip_prefix(MAGIC)?;
    let meta = decode(take(&mut input, 65536)?)?;
    let mut pairs = Vec::new();
    loop {
        let (&control, rest) = input.split_first()?;
        input = rest;
        if control == 0 {
            return input.is_empty().then_some((meta, pairs));
        }
        if control != 1 || pairs.len() >= 100000 {
            return None;
        }
        let key = std::str::from_utf8(take(&mut input, 4096)?)
            .ok()?
            .to_owned();
        let value = decode(take(&mut input, 1048576)?)?;
        pairs.push((key, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn rejects_overlong_lengths_invalid_controls_and_non_utf8_keys() {
        let mut overlong = &[0x80; 9][..];
        assert!(take(&mut overlong, 100).is_none());
        let valid = write(&json!({}), &[]).unwrap();
        let mut bad_control = valid.clone();
        *bad_control.last_mut().unwrap() = 2;
        assert!(read(&bad_control).is_none());
        let mut invalid_key = valid[..valid.len() - 1].to_vec();
        invalid_key.extend([1, 1, 0xff, 0]);
        assert!(read(&invalid_key).is_none());
        let long = "a".repeat(300);
        let encoded = write(&json!({"key":long}), &[("x".repeat(200), json!({"a":1}))]).unwrap();
        assert!(read(&encoded).is_some());
    }
    #[test]
    fn star_roundtrip_and_reject_malformed_frames() {
        let meta = json!({"$type":"atproto-space-meta","ver":1,"space":"at:space/did:web:example.com/com.example.test/a"});
        let pairs = vec![(
            "policy".into(),
            json!({"$type":"com.atproto.personalspace.policy"}),
        )];
        let bytes = write(&meta, &pairs).unwrap();
        assert_eq!(read(&bytes).unwrap(), (meta, pairs));
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(read(&trailing).is_none());
        assert!(read(&bytes[..bytes.len() - 1]).is_none());
        assert!(read(&[0x2a, 0x6c, 1, 0, 0x80, 0]).is_none());
    }
}
