#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ContentValidationError {
    Empty,
    TooLong,
    InvalidProjectUrl,
    InvalidReportReason,
}

pub fn validate_title(value: &str) -> Result<(), ContentValidationError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ContentValidationError::Empty);
    }
    if trimmed.chars().count() > 120 {
        return Err(ContentValidationError::TooLong);
    }
    Ok(())
}

pub fn validate_markdown(value: &str, max_chars: usize) -> Result<(), ContentValidationError> {
    if value.trim().is_empty() {
        return Err(ContentValidationError::Empty);
    }
    if value.chars().count() > max_chars {
        return Err(ContentValidationError::TooLong);
    }
    Ok(())
}

pub fn validate_project_url(value: &str) -> Result<(), ContentValidationError> {
    let candidate = value.trim();
    let is_valid = candidate.len() <= 2048
        && candidate.starts_with("https://")
        && !candidate.chars().any(char::is_whitespace)
        && !candidate.chars().any(char::is_control)
        && candidate[8..].split('/').next().is_some_and(|host| {
            !host.is_empty()
                && !host.starts_with('.')
                && !host.ends_with('.')
                && host.contains('.')
                && !host.contains('@')
        });
    if is_valid {
        Ok(())
    } else {
        Err(ContentValidationError::InvalidProjectUrl)
    }
}

pub fn validate_report_reason(value: &str) -> Result<(), ContentValidationError> {
    let length = value.trim().chars().count();
    if !(5..=1000).contains(&length) {
        return Err(ContentValidationError::InvalidReportReason);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        ContentValidationError, validate_markdown, validate_project_url, validate_report_reason,
        validate_title,
    };

    #[test]
    fn title_and_markdown_accept_normal_utf8_content() {
        assert_eq!(validate_title("  Meu jogo  "), Ok(()));
        assert_eq!(validate_markdown("## Olá\n\nDescrição", 5000), Ok(()));
    }

    #[test]
    fn title_and_markdown_reject_blank_and_overlong_content() {
        assert_eq!(validate_title(" \n "), Err(ContentValidationError::Empty));
        assert_eq!(
            validate_title(&"a".repeat(121)),
            Err(ContentValidationError::TooLong)
        );
        assert_eq!(
            validate_markdown("\t", 5000),
            Err(ContentValidationError::Empty)
        );
        assert_eq!(
            validate_markdown(&"é".repeat(5001), 5000),
            Err(ContentValidationError::TooLong)
        );
    }

    #[test]
    fn project_urls_require_https_and_a_host() {
        assert_eq!(validate_project_url("https://example.com/game"), Ok(()));
        assert_eq!(
            validate_project_url("javascript:alert(1)"),
            Err(ContentValidationError::InvalidProjectUrl)
        );
        assert_eq!(
            validate_project_url("https:///path"),
            Err(ContentValidationError::InvalidProjectUrl)
        );
        assert_eq!(
            validate_project_url("https://user@example.com"),
            Err(ContentValidationError::InvalidProjectUrl)
        );
        assert_eq!(
            validate_project_url("https://example.com/a b"),
            Err(ContentValidationError::InvalidProjectUrl)
        );
    }

    #[test]
    fn report_reason_is_bounded_and_nonempty() {
        assert_eq!(validate_report_reason("spam repetido"), Ok(()));
        assert_eq!(
            validate_report_reason("ab"),
            Err(ContentValidationError::InvalidReportReason)
        );
        assert_eq!(
            validate_report_reason(&"x".repeat(1001)),
            Err(ContentValidationError::InvalidReportReason)
        );
    }
}
