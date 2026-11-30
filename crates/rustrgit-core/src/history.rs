use crate::graph::{layout, CommitSpec};
use crate::model::{CommitSummary, History};
use crate::refs::DecorationMap;
use crate::text::{lossy, nonempty_summary, short_id, split_message};
use crate::Result;
use std::collections::HashMap;

pub(crate) fn load(
    repo: &git2::Repository,
    decorations: &DecorationMap,
    limit: usize,
) -> Result<History> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
    if !push_tips(repo, &mut walk)? {
        return Ok(History {
            commits: Vec::new(),
            max_columns: 1,
            truncated: false,
        });
    }

    let mut commits = Vec::new();
    let mut truncated = false;
    for oid in walk {
        let oid = oid?;
        if commits.len() >= limit {
            truncated = true;
            break;
        }
        commits.push(repo.find_commit(oid)?);
    }

    let mut ids = IdMap::default();
    let specs: Vec<CommitSpec<u32>> = commits
        .iter()
        .map(|commit| CommitSpec {
            id: ids.intern(commit.id()),
            parents: commit
                .parent_ids()
                .map(|parent| ids.intern(parent))
                .collect(),
        })
        .collect();
    let rows = layout(&specs);

    let summaries = commits
        .iter()
        .zip(rows)
        .map(|(commit, graph)| summarize(commit, decorations, graph))
        .collect::<Vec<_>>();
    let max_columns = summaries
        .iter()
        .map(|commit| commit.graph.span())
        .max()
        .unwrap_or(1);

    Ok(History {
        commits: summaries,
        max_columns,
        truncated,
    })
}

fn push_tips(repo: &git2::Repository, walk: &mut git2::Revwalk<'_>) -> Result<bool> {
    let mut pushed = false;
    if let Ok(head) = repo.head() {
        if let Ok(commit) = head.peel_to_commit() {
            walk.push(commit.id())?;
            pushed = true;
        }
    }
    for item in repo.branches(None)? {
        let (branch, _) = item?;
        if let Ok(commit) = branch.get().peel_to_commit() {
            let _ = walk.push(commit.id());
            pushed = true;
        }
    }
    for name in repo.tag_names(None)?.iter() {
        let Some(name) = name? else {
            continue;
        };
        let Ok(reference) = repo.find_reference(&format!("refs/tags/{name}")) else {
            continue;
        };
        if let Ok(commit) = reference.peel_to_commit() {
            let _ = walk.push(commit.id());
            pushed = true;
        }
    }
    Ok(pushed)
}

fn summarize(
    commit: &git2::Commit<'_>,
    decorations: &DecorationMap,
    graph: crate::graph::GraphRow,
) -> CommitSummary {
    let id = commit.id().to_string();
    let (summary, body) = split_message(&commit_message(commit));
    let (author_name, author_email, author_time, author_offset_minutes) =
        signature_parts(&commit.author());
    let (committer_name, committer_email, committer_time, committer_offset_minutes) =
        signature_parts(&commit.committer());
    CommitSummary {
        short_id: short_id(&id),
        id,
        summary: nonempty_summary(summary),
        body,
        author_name,
        author_email,
        author_time,
        author_offset_minutes,
        committer_name,
        committer_email,
        committer_time,
        committer_offset_minutes,
        parent_ids: commit
            .parent_ids()
            .map(|parent| parent.to_string())
            .collect(),
        decorations: decorations.get(&commit.id()).cloned().unwrap_or_default(),
        graph,
    }
}

fn commit_message(commit: &git2::Commit<'_>) -> String {
    match commit.message() {
        Ok(message) => message.to_owned(),
        Err(_) => lossy(commit.message_bytes()),
    }
}

fn signature_parts(signature: &git2::Signature<'_>) -> (String, String, i64, i32) {
    let name = match signature.name() {
        Ok(name) => name.to_owned(),
        Err(_) => lossy(signature.name_bytes()),
    };
    let email = match signature.email() {
        Ok(email) => email.to_owned(),
        Err(_) => lossy(signature.email_bytes()),
    };
    let when = signature.when();
    (name, email, when.seconds(), when.offset_minutes())
}

#[derive(Default)]
struct IdMap {
    map: HashMap<git2::Oid, u32>,
    next: u32,
}

impl IdMap {
    fn intern(&mut self, oid: git2::Oid) -> u32 {
        if let Some(id) = self.map.get(&oid) {
            return *id;
        }
        let id = self.next;
        self.next = self.next.saturating_add(1);
        self.map.insert(oid, id);
        id
    }
}
