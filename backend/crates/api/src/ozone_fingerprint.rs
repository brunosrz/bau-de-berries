//! Keyed, canonicalized login risk fingerprints.
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::net::IpAddr;

pub(crate) fn fingerprint(secret: &str, ip: &str) -> Option<String> {
    if secret.len() < 32 {
        return None;
    }
    let address: IpAddr = ip.parse().ok()?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(b"baudeberries:ozone:login-ip:v1:");
    mac.update(address.to_string().as_bytes());
    Some(
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::fingerprint;
    #[test]
    fn keyed_canonical_ip_signals() {
        let key = "a".repeat(32);
        assert!(fingerprint("short", "127.0.0.1").is_none());
        assert!(fingerprint(&key, "not an address").is_none());
        assert_eq!(
            fingerprint(&key, "2001:db8::1"),
            fingerprint(&key, "2001:0db8:0:0:0:0:0:1")
        );
        assert_ne!(
            fingerprint(&key, "127.0.0.1"),
            fingerprint(&"b".repeat(32), "127.0.0.1")
        );
    }
}
