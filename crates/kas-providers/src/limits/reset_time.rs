//! Parse human reset phrases from provider limit messages.

use time::{Duration, OffsetDateTime, Time, Weekday};

/// Extracts an optional IANA-looking zone suffix like `(Europe/Paris)` and returns
/// `(message_without_zone, had_zone)`.
///
/// A trailing `.` after the closing parenthesis is stripped. We do not ship a tz
/// database; unknown zones keep [`OffsetDateTime`]'s offset from `now`.
pub(super) fn strip_zone_suffix(message: &str) -> (&str, bool) {
    let trimmed = message.trim_end().trim_end_matches('.');
    let Some(open) = trimmed.rfind(" (") else {
        return (message, false);
    };
    if !trimmed.ends_with(')') {
        return (message, false);
    }
    let inner = &trimmed[open + 2..trimmed.len() - 1];
    if !inner.contains('/') {
        return (message, false);
    }
    (&trimmed[..open], true)
}

/// Parses Claude's `…|<unix seconds>` reset marker.
pub(super) fn parse_unix_pipe_reset(message: &str) -> Option<OffsetDateTime> {
    let (_prefix, seconds) = message.rsplit_once('|')?;
    let seconds = seconds.trim().parse::<i64>().ok()?;
    OffsetDateTime::from_unix_timestamp(seconds).ok()
}

/// Finds a reset clause (`will reset at` / `resets at` / `reset at` / `resets`) and
/// parses the time; unparseable → `None` (no guess).
pub(super) fn parse_resets_clause(message: &str, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let (without_zone, _had_zone) = strip_zone_suffix(message);
    let lower = without_zone.to_ascii_lowercase();
    let after = reset_clause_after(&lower, without_zone)?;
    if after.is_empty() || after.eq_ignore_ascii_case("soon") {
        return None;
    }
    parse_reset_when(after, now)
}

fn reset_clause_after<'a>(lower: &str, original: &'a str) -> Option<&'a str> {
    // Longer phrases first so "resets" does not win inside "resets at".
    for prefix in ["will reset at", "resets at", "reset at", "resets"] {
        if let Some(idx) = lower.find(prefix) {
            return Some(original[idx + prefix.len()..].trim_start());
        }
    }
    None
}

fn parse_reset_when(text: &str, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let token = first_reset_token(text)?;
    if let Some(weekday) = parse_weekday_prefix(&token) {
        let rest = text[token.len()..].trim_start();
        let clock = parse_clock_token(first_word(rest)?)?;
        return next_weekday_time(now, weekday, clock);
    }
    let clock = parse_clock_token(&token)?;
    next_clock_today_or_tomorrow(now, clock)
}

fn first_reset_token(text: &str) -> Option<String> {
    let mut parts = text.split_whitespace();
    let first = parts.next()?;
    let second = parts.next();
    if parse_weekday_prefix(first).is_some() {
        return Some(first.to_owned());
    }
    if second.is_some_and(|s| s.eq_ignore_ascii_case("am") || s.eq_ignore_ascii_case("pm")) {
        return Some(format!("{first} {}", second?));
    }
    Some(
        first
            .trim_matches(|c: char| matches!(c, ',' | '.' | ';'))
            .to_owned(),
    )
}

fn first_word(text: &str) -> Option<&str> {
    text.split_whitespace().next()
}

fn parse_weekday_prefix(token: &str) -> Option<Weekday> {
    match token.to_ascii_lowercase().as_str() {
        "mon" | "monday" => Some(Weekday::Monday),
        "tue" | "tues" | "tuesday" => Some(Weekday::Tuesday),
        "wed" | "wednesday" => Some(Weekday::Wednesday),
        "thu" | "thur" | "thurs" | "thursday" => Some(Weekday::Thursday),
        "fri" | "friday" => Some(Weekday::Friday),
        "sat" | "saturday" => Some(Weekday::Saturday),
        "sun" | "sunday" => Some(Weekday::Sunday),
        _ => None,
    }
}

fn parse_clock_token(token: &str) -> Option<(u8, u8)> {
    let lower = token.to_ascii_lowercase();
    let trimmed = lower.trim_matches(|c: char| matches!(c, ',' | '.' | ';'));
    if let Some((time_part, meridiem)) = split_ampm(trimmed) {
        if time_part.contains(':') {
            let (hour, minute) = parse_hh_mm(time_part)?;
            let hour = apply_meridiem(hour, meridiem)?;
            return Some((hour, minute));
        }
        let hour: u8 = time_part.parse().ok()?;
        let hour = apply_meridiem(hour, meridiem)?;
        return Some((hour, 0));
    }
    parse_hh_mm(trimmed)
}

fn split_ampm(token: &str) -> Option<(&str, &str)> {
    if let Some(rest) = token.strip_suffix("am") {
        return Some((rest, "am"));
    }
    if let Some(rest) = token.strip_suffix("pm") {
        return Some((rest, "pm"));
    }
    None
}

fn apply_meridiem(hour: u8, meridiem: &str) -> Option<u8> {
    match (hour, meridiem) {
        (12, "am") => Some(0),
        (1..=11, "am") => Some(hour),
        (12, "pm") => Some(12),
        (1..=11, "pm") => Some(hour + 12),
        _ => None,
    }
}

fn parse_hh_mm(token: &str) -> Option<(u8, u8)> {
    if let Some((h, m)) = token.split_once(':') {
        let hour: u8 = h.parse().ok()?;
        let minute: u8 = m.parse().ok()?;
        if hour > 23 || minute > 59 {
            return None;
        }
        return Some((hour, minute));
    }
    let hour: u8 = token.parse().ok()?;
    if hour > 23 {
        return None;
    }
    Some((hour, 0))
}

fn next_clock_today_or_tomorrow(
    now: OffsetDateTime,
    (hour, minute): (u8, u8),
) -> Option<OffsetDateTime> {
    let clock = Time::from_hms(hour, minute, 0).ok()?;
    let today = now.replace_time(clock);
    if today > now {
        Some(today)
    } else {
        Some(today + Duration::days(1))
    }
}

fn next_weekday_time(
    now: OffsetDateTime,
    weekday: Weekday,
    (hour, minute): (u8, u8),
) -> Option<OffsetDateTime> {
    let clock = Time::from_hms(hour, minute, 0).ok()?;
    for day_offset in 0_i64..8 {
        let candidate = now.replace_time(clock) + Duration::days(day_offset);
        if candidate.weekday() == weekday && candidate > now {
            return Some(candidate);
        }
    }
    None
}

/// Parses `Retry-After` as delta-seconds or an HTTP-date (RFC 2822).
pub(super) fn parse_retry_after(raw: &str, now: OffsetDateTime) -> Option<OffsetDateTime> {
    let trimmed = raw.trim();
    if let Ok(seconds) = trimmed.parse::<i64>() {
        if seconds < 0 {
            return None;
        }
        return Some(now + Duration::seconds(seconds));
    }
    OffsetDateTime::parse(trimmed, &time::format_description::well_known::Rfc2822).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn three_pm_rolls_to_tomorrow_when_past() {
        let now = datetime!(2026-03-18 16:00:00 +00:00);
        let got = parse_resets_clause("5-hour limit reached · resets 3pm", now).unwrap();
        assert_eq!(got, datetime!(2026-03-19 15:00:00 +00:00));
    }

    #[test]
    fn strips_zone_but_keeps_now_offset() {
        let now = datetime!(2026-03-18 10:00:00 +01:00);
        let got = parse_resets_clause("weekly limit reached · resets Mon 9am (Europe/Paris)", now)
            .unwrap();
        assert_eq!(got.offset(), now.offset());
        assert_eq!(got.time(), Time::from_hms(9, 0, 0).unwrap());
        assert_eq!(got.weekday(), Weekday::Monday);
        assert!(got > now);
    }
}
