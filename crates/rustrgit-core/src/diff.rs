//! Unified diffs for one path. Read-only.

use crate::model::{DiffLine, DiffLineKind, TextDiff, WorktreeDiff};
use crate::Result;

const MAX_LINES: usize = 4_000;

pub(crate) fn commit_diff(repo: &git2::Repository, id: &str, path: &str) -> Result<TextDiff> {
    let commit = find_commit(repo, id)?;
    let new_tree = commit.tree()?;
    let old_tree = match commit.parent(0) {
        Ok(parent) => Some(parent.tree()?),
        Err(_) => None,
    };
    let mut options = path_options(path);
    let mut diff =
        repo.diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(&mut options))?;
    collect(path, &mut diff)
}

pub(crate) fn worktree_diff(
    repo: &git2::Repository,
    path: &str,
    side: WorktreeDiff,
) -> Result<TextDiff> {
    if repo.is_bare() {
        return Ok(empty(path));
    }
    match side {
        WorktreeDiff::Staged => {
            let head = head_tree(repo)?;
            let mut options = path_options(path);
            let mut diff = repo.diff_tree_to_index(head.as_ref(), None, Some(&mut options))?;
            collect(path, &mut diff)
        }
        WorktreeDiff::Unstaged => {
            let mut options = path_options(path);
            let mut diff = repo.diff_index_to_workdir(None, Some(&mut options))?;
            collect(path, &mut diff)
        }
        WorktreeDiff::Untracked => untracked_diff(repo, path),
    }
}

fn find_commit<'a>(repo: &'a git2::Repository, id: &str) -> Result<git2::Commit<'a>> {
    let oid = git2::Oid::from_str(id).map_err(|source| crate::Error::BadCommitId {
        id: id.to_owned(),
        source,
    })?;
    Ok(repo.find_commit(oid)?)
}

fn head_tree(repo: &git2::Repository) -> Result<Option<git2::Tree<'_>>> {
    match repo.head() {
        Ok(head) => Ok(Some(head.peel_to_tree()?)),
        Err(_) => Ok(None),
    }
}

fn path_options(path: &str) -> git2::DiffOptions {
    let mut options = git2::DiffOptions::new();
    options.pathspec(path);
    options.context_lines(3);
    options
}

fn empty(path: &str) -> TextDiff {
    TextDiff {
        path: path.to_owned(),
        binary: false,
        truncated: false,
        lines: Vec::new(),
    }
}

fn collect(path: &str, diff: &mut git2::Diff<'_>) -> Result<TextDiff> {
    let mut lines = Vec::new();
    let mut binary = false;
    let mut truncated = false;
    diff.print(git2::DiffFormat::Patch, |_delta, _hunk, line| {
        if lines.len() >= MAX_LINES {
            truncated = true;
            return false;
        }
        let origin = line.origin();
        if origin == 'B' {
            binary = true;
            return false;
        }
        let text = String::from_utf8_lossy(line.content())
            .trim_end_matches(['\n', '\r'])
            .to_owned();
        lines.push(DiffLine {
            kind: kind_of(origin),
            old_lineno: line.old_lineno(),
            new_lineno: line.new_lineno(),
            text,
        });
        true
    })?;
    if binary {
        lines.clear();
    }
    Ok(TextDiff {
        path: path.to_owned(),
        binary,
        truncated,
        lines,
    })
}

fn kind_of(origin: char) -> DiffLineKind {
    match origin {
        '+' | '>' => DiffLineKind::Added,
        '-' | '<' => DiffLineKind::Removed,
        ' ' | '=' => DiffLineKind::Context,
        'H' => DiffLineKind::Hunk,
        'F' => DiffLineKind::Header,
        _ => DiffLineKind::Meta,
    }
}

fn untracked_diff(repo: &git2::Repository, path: &str) -> Result<TextDiff> {
    let Some(root) = repo.workdir() else {
        return Ok(empty(path));
    };
    let full = root.join(path);
    let bytes = match std::fs::read(&full) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(empty(path)),
    };
    if bytes.contains(&0) {
        return Ok(TextDiff {
            path: path.to_owned(),
            binary: true,
            truncated: false,
            lines: Vec::new(),
        });
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = Vec::new();
    let mut truncated = false;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        if lines.len() >= MAX_LINES {
            truncated = true;
            break;
        }
        lines.push(DiffLine {
            kind: DiffLineKind::Added,
            old_lineno: None,
            new_lineno: Some((index as u32) + 1),
            text: line.trim_end_matches(['\n', '\r']).to_owned(),
        });
    }
    Ok(TextDiff {
        path: path.to_owned(),
        binary: false,
        truncated,
        lines,
    })
}
