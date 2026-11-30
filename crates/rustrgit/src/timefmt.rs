use chrono::TimeZone;

/// Short relative label, falling back to a calendar date after a week.
pub fn format_relative(seconds: i64, offset_minutes: i32) -> String {
    format_relative_at(seconds, offset_minutes, chrono::Utc::now().timestamp())
}

pub fn format_relative_at(seconds: i64, offset_minutes: i32, now: i64) -> String {
    let delta = now.saturating_sub(seconds);
    if delta < 45 {
        "just now".to_owned()
    } else if delta < 60 * 60 {
        format!("{}m ago", (delta / 60).max(1))
    } else if delta < 24 * 60 * 60 {
        format!("{}h ago", delta / (60 * 60))
    } else if delta < 7 * 24 * 60 * 60 {
        format!("{}d ago", delta / (24 * 60 * 60))
    } else {
        format_day(seconds, offset_minutes)
    }
}

/// Calendar day in the signature's timezone, without the clock time.
pub fn format_day(seconds: i64, offset_minutes: i32) -> String {
    let Some(offset) = chrono::FixedOffset::east_opt(offset_minutes.saturating_mul(60)) else {
        return format!("@{seconds}");
    };
    offset
        .timestamp_opt(seconds, 0)
        .single()
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| format!("@{seconds}"))
}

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

    #[test]
    fn relative_buckets() {
        let now = 1_700_000_000;
        assert_eq!(super::format_relative_at(now - 10, 0, now), "just now");
        assert_eq!(super::format_relative_at(now - 120, 0, now), "2m ago");
        assert_eq!(super::format_relative_at(now - 3 * 3600, 0, now), "3h ago");
        assert_eq!(
            super::format_relative_at(now - 2 * 86_400, 0, now),
            "2d ago"
        );
        assert_eq!(
            super::format_relative_at(0, 0, now),
            super::format_day(0, 0)
        );
    }
}
