use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SocialCursor {
    pub published_at: String,
    pub post_id: String,
    pub score: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaginationError {
    InvalidPageSize,
}

pub fn validate_page_size(first: Option<i32>) -> Result<usize, PaginationError> {
    let size = first.unwrap_or(5);
    if !(1..=10).contains(&size) {
        return Err(PaginationError::InvalidPageSize);
    }
    Ok(size as usize)
}

pub fn encode_cursor(cursor: &SocialCursor) -> String {
    let payload = match cursor.score {
        Some(score) => format!("v2|{score}|{}|{}", cursor.published_at, cursor.post_id),
        None => format!("v1|{}|{}", cursor.published_at, cursor.post_id),
    };
    URL_SAFE_NO_PAD.encode(payload)
}

pub fn decode_cursor(value: &str) -> Option<SocialCursor> {
    let decoded = URL_SAFE_NO_PAD.decode(value).ok()?;
    let decoded = std::str::from_utf8(&decoded).ok()?;
    let (score, payload) = if let Some(payload) = decoded.strip_prefix("v2|") {
        let (score, payload) = payload.split_once('|')?;
        let score = score.parse::<i64>().ok().filter(|score| *score >= 0)?;
        (Some(score), payload)
    } else {
        (None, decoded.strip_prefix("v1|")?)
    };
    let (published_at, post_id) = payload.split_once('|')?;
    if !valid_timestamp(published_at) {
        return None;
    }
    Some(SocialCursor {
        published_at: published_at.to_owned(),
        post_id: post_id.to_owned(),
        score,
    })
}

fn valid_timestamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 19
        && bytes.iter().enumerate().all(|(index, byte)| {
            matches!(index, 4 | 7) && *byte == b'-'
                || matches!(index, 10) && *byte == b' '
                || matches!(index, 13 | 16) && *byte == b':'
                || !matches!(index, 4 | 7 | 10 | 13 | 16) && byte.is_ascii_digit()
        })
}

#[cfg(test)]
mod tests {
    use super::{SocialCursor, decode_cursor, encode_cursor, validate_page_size};

    #[test]
    fn cursor_round_trip_keeps_timestamp_and_post_id() {
        let cursor = SocialCursor {
            score: None,
            published_at: "2026-12-08 11:30:00".to_owned(),
            post_id: "5e8c6a51-0cb9-4f1f-8d66-4fba79398a76".to_owned(),
        };
        assert_eq!(decode_cursor(&encode_cursor(&cursor)), Some(cursor));
    }

    #[test]
    fn cursor_rejects_malformed_or_unknown_versions() {
        assert_eq!(decode_cursor("not-a-cursor"), None);
        assert_eq!(decode_cursor("djI6YmFk"), None);
        assert_eq!(
            decode_cursor("djF8MjAyNi0xMi0wOCAxMTozMDowMHxub3QtYS11dWlk"),
            Some(SocialCursor {
                score: None,
                published_at: "2026-12-08 11:30:00".to_owned(),
                post_id: "not-a-uuid".to_owned()
            })
        );
        let cursor = SocialCursor {
            score: None,
            published_at: "2026-12-08 11:30:00".to_owned(),
            post_id: "legacy|id".to_owned(),
        };
        assert_eq!(decode_cursor(&encode_cursor(&cursor)), Some(cursor));
    }

    #[test]
    fn page_size_has_default_and_rejects_out_of_bounds() {
        assert_eq!(validate_page_size(None), Ok(5));
        assert_eq!(validate_page_size(Some(1)), Ok(1));
        assert_eq!(validate_page_size(Some(10)), Ok(10));
        assert!(validate_page_size(Some(0)).is_err());
        assert!(validate_page_size(Some(11)).is_err());
    }
}

#[cfg(test)]
mod invalid_timestamp_tests {
    use super::{SocialCursor, decode_cursor, encode_cursor};

    #[test]
    fn cursor_rejects_invalid_timestamp_formats() {
        for timestamp in [
            "",
            "2026-12-08T11:30:00",
            "2026-12-08 11:30:0x",
            "2026-12-08",
        ] {
            let cursor = SocialCursor {
                score: None,
                published_at: timestamp.into(),
                post_id: "id".into(),
            };
            assert!(decode_cursor(&encode_cursor(&cursor)).is_none());
        }
    }
}

#[cfg(test)]
mod score_tests {
    use super::{SocialCursor, decode_cursor, encode_cursor};

    #[test]
    fn hot_cursor_preserves_score_and_rejects_invalid_scores() {
        let cursor = SocialCursor {
            published_at: "2026-12-08 11:30:00".into(),
            post_id: "post".into(),
            score: Some(12),
        };
        assert_eq!(decode_cursor(&encode_cursor(&cursor)), Some(cursor.clone()));
        assert!(
            decode_cursor(&encode_cursor(&SocialCursor {
                score: Some(-1),
                ..cursor
            }))
            .is_none()
        );
    }
}
