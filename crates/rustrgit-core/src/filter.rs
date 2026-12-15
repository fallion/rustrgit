//! Case-insensitive commit search.

use crate::model::History;

/// Indexes of commits whose message, author, or id contains `query`.
///
/// An empty or whitespace query matches every commit. Matching is
/// case-insensitive. The id matches on the full hash and on the short prefix
/// a person would paste from a log.
#[must_use]
pub fn matching_commits(history: &History, query: &str) -> Vec<usize> {
    let query = query.trim();
    if query.is_empty() {
        return (0..history.commits.len()).collect();
    }
    let needle = query.to_lowercase();
    history
        .commits
        .iter()
        .enumerate()
        .filter(|(_, commit)| commit_matches(commit, &needle))
        .map(|(index, _)| index)
        .collect()
}

fn commit_matches(commit: &crate::model::CommitSummary, needle: &str) -> bool {
    let short: String = commit.id.chars().take(7).collect();
    field_has(&commit.summary, needle)
        || field_has(&commit.body, needle)
        || field_has(&commit.author_name, needle)
        || field_has(&commit.author_email, needle)
        || field_has(&commit.committer_name, needle)
        || field_has(&commit.committer_email, needle)
        || field_has(&commit.id, needle)
        || field_has(&short, needle)
}

fn field_has(field: &str, needle: &str) -> bool {
    field.to_lowercase().contains(needle)
}

#[cfg(test)]
mod tests {
    use super::matching_commits;
    use crate::graph::GraphRow;
    use crate::model::{CommitSummary, History};

    fn commit(id: &str, summary: &str, author: &str, email: &str) -> CommitSummary {
        CommitSummary {
            id: id.to_owned(),
            short_id: id.chars().take(7).collect(),
            summary: summary.to_owned(),
            body: String::new(),
            author_name: author.to_owned(),
            author_email: email.to_owned(),
            author_time: 0,
            author_offset_minutes: 0,
            committer_name: author.to_owned(),
            committer_email: email.to_owned(),
            committer_time: 0,
            committer_offset_minutes: 0,
            parent_ids: vec![],
            decorations: vec![],
            graph: GraphRow {
                column: 0,
                color: 0,
                incoming: false,
                through: vec![],
                parents: vec![],
            },
        }
    }

    fn history(commits: Vec<CommitSummary>) -> History {
        History {
            commits,
            max_columns: 1,
            truncated: false,
        }
    }

    #[test]
    fn empty_query_keeps_every_commit() {
        let history = history(vec![
            commit("aaa1111", "First", "Ada", "ada@example.com"),
            commit("bbb2222", "Second", "Bea", "bea@example.com"),
        ]);
        assert_eq!(matching_commits(&history, "  "), vec![0, 1]);
    }

    #[test]
    fn query_matches_message_author_and_hash() {
        let history = history(vec![
            commit(
                "abc1111def",
                "Fix graph lanes",
                "Ada Lovelace",
                "ada@example.com",
            ),
            commit("9992222fff", "Add sidebar", "Bea", "bea@example.com"),
        ]);
        assert_eq!(matching_commits(&history, "GRAPH"), vec![0]);
        assert_eq!(matching_commits(&history, "lovelace"), vec![0]);
        assert_eq!(matching_commits(&history, "ada@"), vec![0]);
        assert_eq!(matching_commits(&history, "999222"), vec![1]);
        assert_eq!(matching_commits(&history, "nope"), Vec::<usize>::new());
    }
}
