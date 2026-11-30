use chrono::TimeZone;

/// Format a Git author or committer timestamp in that signature's timezone.
pub fn format_git_time(seconds: i64, offset_minutes: i32) -> String {
    let Some(offset) = chrono::FixedOffset::east_opt(offset_minutes.saturating_mul(60)) else {
        return format!("@{seconds}");
    };
    offset
        .timestamp_opt(seconds, 0)
        .single()
        .map(|date| date.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| format!("@{seconds}"))
}

#[cfg(test)]
mod tests {
    use super::format_git_time;

    #[test]
    fn epoch_utc() {
        assert_eq!(format_git_time(0, 0), "1970-01-01 00:00");
    }

    #[test]
    fn applies_positive_offset() {
        assert_eq!(format_git_time(0, 60), "1970-01-01 01:00");
    }
}
