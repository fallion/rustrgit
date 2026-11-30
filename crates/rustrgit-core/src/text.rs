pub(crate) fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub(crate) fn short_id(id: &str) -> String {
    id.chars().take(7).collect()
}

/// Split a commit message into the subject line and the remaining body.
pub(crate) fn split_message(message: &str) -> (String, String) {
    let normalized = message.trim_end_matches(['\n', '\r']);
    match normalized.split_once('\n') {
        Some((summary, body)) => (summary.trim().to_owned(), body.trim().to_owned()),
        None => (normalized.trim().to_owned(), String::new()),
    }
}

pub(crate) fn nonempty_summary(summary: String) -> String {
    if summary.is_empty() {
        "(no message)".to_owned()
    } else {
        summary
    }
}
