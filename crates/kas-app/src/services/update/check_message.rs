//! User-visible text for update-check failures.

use crate::AppError;

const BANNER_PREFIX: &str = "Could not check for updates: ";

/// Short banner line for a failed feed check, when one should be shown.
#[must_use]
pub(crate) fn check_banner_message(err: &AppError) -> String {
    format!("{BANNER_PREFIX}{}", short_check_reason(err))
}

fn short_check_reason(err: &AppError) -> String {
    let AppError::Runtime(raw) = err else {
        return err.to_string();
    };
    if let Some(code) = http_status_code(raw) {
        return format!("the server answered {code}");
    }
    if raw.contains("no internet connection") {
        return "no internet connection".to_owned();
    }
    raw.strip_prefix("fetch the release files: ")
        .or(raw.strip_prefix("read the release files: "))
        .or(raw.strip_prefix("download the release files: "))
        .unwrap_or(raw)
        .to_owned()
}

/// Parses a status the feed encodes as `HTTP <code>` (for example `HTTP 503`).
fn http_status_code(message: &str) -> Option<u16> {
    let marker = "HTTP ";
    let pos = message.rfind(marker)?;
    let digits: String = message[pos + marker.len()..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppError;

    #[test]
    fn maps_http_status_to_a_short_line() {
        let err = AppError::Runtime("fetch the release files: HTTP 503".into());
        assert_eq!(
            check_banner_message(&err),
            "Could not check for updates: the server answered 503"
        );
    }

    #[test]
    fn maps_network_errors_to_a_short_line() {
        let err = AppError::Runtime("fetch the release files: no internet connection".into());
        assert_eq!(
            check_banner_message(&err),
            "Could not check for updates: no internet connection"
        );
    }

    #[test]
    fn does_not_guess_status_from_unrelated_text() {
        let err = AppError::Runtime("release 503 lines in the log".into());
        assert_eq!(
            check_banner_message(&err),
            "Could not check for updates: release 503 lines in the log"
        );
    }
}
