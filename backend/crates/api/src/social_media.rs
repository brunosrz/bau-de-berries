use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImageFormat {
    pub content_type: &'static str,
    pub extension: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaMarkdownError {
    InvalidMediaId,
}

pub fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(ImageFormat {
            content_type: "image/png",
            extension: "png",
        });
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some(ImageFormat {
            content_type: "image/jpeg",
            extension: "jpg",
        });
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ImageFormat {
            content_type: "image/webp",
            extension: "webp",
        });
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && matches!(&bytes[8..12], b"avif" | b"avis") {
        return Some(ImageFormat {
            content_type: "image/avif",
            extension: "avif",
        });
    }
    None
}

/// Aceita legendas WebVTT UTF-8 com tamanho limitado.
pub fn detect_caption_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() > 256 * 1024 {
        return None;
    }
    let text = std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}');
    let header = text.lines().next()?;
    if header != "WEBVTT" && !header.starts_with("WEBVTT ") {
        return None;
    }
    Some(ImageFormat {
        content_type: "text/vtt",
        extension: "vtt",
    })
}

pub fn detect_video_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"isom" | b"iso2" | b"mp41" | b"mp42" | b"avc1" | b"M4V "
        )
    {
        return Some(ImageFormat {
            content_type: "video/mp4",
            extension: "mp4",
        });
    }
    if bytes.starts_with(b"\x1a\x45\xdf\xa3") && bytes.windows(4).take(4096).any(|w| w == b"webm") {
        return Some(ImageFormat {
            content_type: "video/webm",
            extension: "webm",
        });
    }
    None
}

/// Interpreta um único intervalo HTTP de bytes, inclusive intervalos de sufixo.
pub fn byte_range(value: &str, size: u64) -> Option<(u64, u64)> {
    if size == 0 {
        return None;
    }
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix = end.parse::<u64>().ok()?.min(size);
        return (suffix > 0).then_some((size - suffix, size - 1));
    }
    let start = start.parse::<u64>().ok()?;
    let end = if end.is_empty() {
        size - 1
    } else {
        end.parse::<u64>().ok()?.min(size - 1)
    };
    (start <= end && start < size).then_some((start, end))
}

pub fn safe_original_name(value: &str) -> String {
    let leaf = value.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = leaf
        .chars()
        .filter(|character| !character.is_control())
        .take(120)
        .collect();
    if name.trim().is_empty() {
        "imagem".to_owned()
    } else {
        name
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn media_ids_in_markdown(value: &str) -> Result<Vec<String>, MediaMarkdownError> {
    let mut remainder = value;
    let mut ids = Vec::new();
    while let Some(marker_index) = remainder.find("/social/media/") {
        let marker = "/social/media/";
        let after_marker = &remainder[marker_index + marker.len()..];
        if after_marker.len() < 36 {
            return Err(MediaMarkdownError::InvalidMediaId);
        }
        let Some(id) = after_marker.get(..36) else {
            return Err(MediaMarkdownError::InvalidMediaId);
        };
        if uuid::Uuid::parse_str(id).is_err() {
            return Err(MediaMarkdownError::InvalidMediaId);
        }
        if !ids.iter().any(|existing| existing == id) {
            ids.push(id.to_owned());
        }
        remainder = &after_marker[36..];
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::{detect_image_format, media_ids_in_markdown, safe_original_name, sha256_hex};

    #[test]
    fn validates_webvtt_captions() {
        assert!(
            super::detect_caption_format(b"WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nOla").is_some()
        );
        assert!(super::detect_caption_format(b"not a caption").is_none());
        assert!(super::detect_caption_format(b"WEBVTT\n\xff").is_none());
        assert!(super::detect_caption_format(&vec![b'x'; 262145]).is_none());
    }

    #[test]
    fn video_signatures_and_ranges() {
        assert!(super::detect_video_format(b"\0\0\0\x18ftypmp42video").is_some());
        assert!(super::detect_video_format(b"\x1a\x45\xdf\xa3webm").is_some());
        assert!(super::detect_video_format(b"\0\0\0\x18ftypavif").is_none());
        assert_eq!(super::byte_range("bytes=2-5", 10), Some((2, 5)));
        assert_eq!(super::byte_range("bytes=7-", 10), Some((7, 9)));
        assert_eq!(super::byte_range("bytes=-3", 10), Some((7, 9)));
        assert_eq!(super::byte_range("bytes=10-20", 10), None);
        assert_eq!(super::byte_range("bytes=5-2", 10), None);
        assert_eq!(super::byte_range("bytes=0-1,3-4", 10), None);
    }

    #[test]
    fn detects_supported_image_signatures() {
        assert_eq!(
            detect_image_format(b"\x89PNG\r\n\x1a\nimage"),
            Some(super::ImageFormat {
                content_type: "image/png",
                extension: "png"
            })
        );
        assert_eq!(
            detect_image_format(b"\xff\xd8\xffimage"),
            Some(super::ImageFormat {
                content_type: "image/jpeg",
                extension: "jpg"
            })
        );
        assert_eq!(
            detect_image_format(b"RIFF\0\0\0\0WEBP"),
            Some(super::ImageFormat {
                content_type: "image/webp",
                extension: "webp"
            })
        );
        assert_eq!(
            detect_image_format(b"\0\0\0\0ftypavif"),
            Some(super::ImageFormat {
                content_type: "image/avif",
                extension: "avif"
            })
        );
    }

    #[test]
    fn rejects_non_image_and_unsupported_signatures() {
        assert_eq!(detect_image_format(b"<svg onload=alert(1) />"), None);
        assert_eq!(detect_image_format(b"GIF89a"), None);
        assert_eq!(detect_image_format(b""), None);
    }

    #[test]
    fn strips_client_paths_and_controls_from_names() {
        assert_eq!(safe_original_name("../../capture\n.png"), "capture.png");
        assert_eq!(safe_original_name("/"), "imagem");
    }

    #[test]
    fn computes_sha256_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn extracts_deduplicated_media_ids_and_rejects_malformed_ids() {
        let id = "00000000-0000-4000-8000-000000000001";
        assert_eq!(
            media_ids_in_markdown(&format!(
                "![a](/social/media/{id})\n[again](/social/media/{id})"
            )),
            Ok(vec![id.to_owned()])
        );
        assert!(media_ids_in_markdown("![invalid](/social/media/not-a-uuid)").is_err());
    }

    #[test]
    fn ignores_legacy_forum_media_urls() {
        let id = "00000000-0000-4000-8000-000000000001";
        assert_eq!(
            media_ids_in_markdown(&format!("![old](/forum/media/{id})")),
            Ok(vec![])
        );
    }
}

#[cfg(test)]
mod malformed_media_tests {
    use super::{MediaMarkdownError, media_ids_in_markdown};

    #[test]
    fn invalid_or_multibyte_media_ids_return_errors_without_panicking() {
        for value in [
            "![x](/social/media/short)".to_owned(),
            format!("/social/media/{}", "x".repeat(36)),
            format!("/social/media/{}é", "a".repeat(35)),
        ] {
            assert_eq!(
                media_ids_in_markdown(&value),
                Err(MediaMarkdownError::InvalidMediaId)
            );
        }
    }
}
