use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

const PASSWORD_HASH_ITERATIONS: u32 = 210_000;

pub fn normalize_email(value: &str) -> Option<String> {
    let email = value.trim().to_ascii_lowercase();
    if email.len() > 254 || email.chars().any(char::is_control) || email.matches('@').count() != 1 {
        return None;
    }
    let (local, domain) = email.split_once('@')?;
    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || local.chars().any(|c| {
            !(c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    '.' | '!'
                        | '#'
                        | '$'
                        | '%'
                        | '&'
                        | '\''
                        | '*'
                        | '+'
                        | '/'
                        | '='
                        | '?'
                        | '^'
                        | '_'
                        | '`'
                        | '{'
                        | '|'
                        | '}'
                        | '~'
                        | '-'
                ))
        })
        || domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        || domain.split('.').any(|label| {
            label.is_empty() || label.starts_with('-') || label.ends_with('-') || label.len() > 63
        })
    {
        return None;
    }
    Some(email)
}

pub fn hash_password(password: &str, salt: &str) -> String {
    let mut derived = [0_u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(
        password.as_bytes(),
        salt.as_bytes(),
        PASSWORD_HASH_ITERATIONS,
        &mut derived,
    );
    format!(
        "pbkdf2-sha256${}${}${}",
        PASSWORD_HASH_ITERATIONS,
        URL_SAFE_NO_PAD.encode(salt),
        URL_SAFE_NO_PAD.encode(derived)
    )
}

pub fn verify_password(password: &str, encoded: &str) -> bool {
    let Some((algorithm, rest)) = encoded.split_once('$') else {
        return false;
    };
    let Some((encoded_iterations, rest)) = rest.split_once('$') else {
        return false;
    };
    let Some((encoded_salt, encoded_hash)) = rest.split_once('$') else {
        return false;
    };
    if algorithm != "pbkdf2-sha256" {
        return false;
    }
    let Ok(iterations) = encoded_iterations.parse::<u32>() else {
        return false;
    };
    if !(100_000..=500_000).contains(&iterations) {
        return false;
    }
    let Ok(salt) = URL_SAFE_NO_PAD.decode(encoded_salt) else {
        return false;
    };
    let Ok(expected) = URL_SAFE_NO_PAD.decode(encoded_hash) else {
        return false;
    };
    if expected.len() != 32 || salt.len() < 32 {
        return false;
    }
    let mut actual = [0_u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), &salt, iterations, &mut actual);
    constant_time_eq(&actual, &expected)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0_u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    use super::{hash_password, normalize_email, verify_password};

    #[test]
    fn account_login_normalizes_valid_addresses_and_rejects_malformed_input() {
        assert_eq!(
            normalize_email(" Alice+social@Example.com ").as_deref(),
            Some("alice+social@example.com")
        );
        assert!(normalize_email("no-at-symbol").is_none());
        assert!(normalize_email("alice@example").is_none());
        assert!(normalize_email("alice@@example.com").is_none());
        assert!(normalize_email("<script>@example.com").is_none());
        assert!(normalize_email(&format!("{}@example.com", "a".repeat(250))).is_none());
    }

    #[test]
    fn password_hashes_are_salted_and_wrong_or_malformed_passwords_fail() {
        let password = "Correct Horse Battery Staple!";
        let first = hash_password(
            password,
            "a-cryptographically-random-salt-of-at-least-32-chars",
        );
        let second = hash_password(
            password,
            "another-cryptographically-random-salt-of-at-least-32",
        );
        assert_ne!(first, second);
        assert!(verify_password(password, &first));
        assert!(!verify_password("different password", &first));
        assert!(!verify_password(password, "plain-text-password"));
        assert!(!verify_password(
            password,
            "pbkdf2-sha256$99999999$c2FsdA$aGFzaA"
        ));
    }
}

#[cfg(test)]
mod malformed_hash_tests {
    use super::{constant_time_eq, verify_password};
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    #[test]
    fn malformed_hash_components_are_rejected_before_derivation() {
        let salt = URL_SAFE_NO_PAD.encode([1; 32]);
        let hash = URL_SAFE_NO_PAD.encode([2; 32]);
        for encoded in [
            "pbkdf2-sha256".to_owned(),
            "pbkdf2-sha256$210000".to_owned(),
            "pbkdf2-sha256$210000$salt".to_owned(),
            "other$210000$c2FsdA$aGFzaA".to_owned(),
            "pbkdf2-sha256$not-a-number$c2FsdA$aGFzaA".to_owned(),
            format!("pbkdf2-sha256$99999${salt}${hash}"),
            format!("pbkdf2-sha256$500001${salt}${hash}"),
            format!("pbkdf2-sha256$210000$!!!${hash}"),
            format!("pbkdf2-sha256$210000${salt}$!!!"),
            format!("pbkdf2-sha256$210000${salt}$YQ"),
            format!("pbkdf2-sha256$210000$YQ${hash}"),
        ] {
            assert!(!verify_password("password", &encoded), "{encoded}");
        }
        assert!(!constant_time_eq(b"a", b"aa"));
        assert!(!constant_time_eq(b"ab", b"ac"));
        assert!(constant_time_eq(b"ab", b"ab"));
    }
}
