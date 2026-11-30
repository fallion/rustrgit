use crate::model::{ChangeKind, FileList, PathChange, WorktreeStatus};
use crate::Result;

const MAX_ENTRIES: usize = 500;

pub(crate) fn load(repo: &git2::Repository) -> Result<WorktreeStatus> {
    if repo.is_bare() {
        return Ok(WorktreeStatus::default());
    }

    let mut options = git2::StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .renames_head_to_index(true)
        .renames_index_to_workdir(true)
        .include_ignored(false);

    let statuses = repo.statuses(Some(&mut options))?;
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();
    let mut conflicted = Vec::new();
    let mut truncated = false;

    for entry in statuses.iter() {
        if staged.len() + unstaged.len() + untracked.len() + conflicted.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        let path = match entry.path() {
            Ok(path) => path.to_owned(),
            Err(_) => String::from_utf8_lossy(entry.path_bytes()).into_owned(),
        };
        let flags = entry.status();
        if flags.is_conflicted() {
            conflicted.push(PathChange {
                path,
                old_path: None,
                kind: ChangeKind::Conflicted,
            });
            continue;
        }
        if let Some(kind) = index_kind(flags) {
            staged.push(PathChange {
                path: path.clone(),
                old_path: previous_path(entry.head_to_index()),
                kind,
            });
        }
        if flags.is_wt_new() {
            untracked.push(PathChange {
                path,
                old_path: None,
                kind: ChangeKind::Untracked,
            });
            continue;
        }
        if let Some(kind) = worktree_kind(flags) {
            unstaged.push(PathChange {
                path,
                old_path: previous_path(entry.index_to_workdir()),
                kind,
            });
        }
    }

    Ok(WorktreeStatus {
        staged,
        unstaged,
        untracked,
        conflicted,
        truncated,
    })
}

pub(crate) fn commit_files(repo: &git2::Repository, id: &str) -> Result<FileList> {
    let oid = git2::Oid::from_str(id).map_err(|source| crate::Error::BadCommitId {
        id: id.to_owned(),
        source,
    })?;
    let commit = repo.find_commit(oid)?;
    let new_tree = commit.tree()?;
    let parent_tree = match commit.parent(0) {
        Ok(parent) => Some(parent.tree()?),
        Err(_) => None,
    };
    let mut diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&new_tree), None)?;
    diff.find_similar(None)?;

    let mut files = Vec::new();
    let mut truncated = false;
    for delta in diff.deltas() {
        if files.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        let Some(change) = path_change_from_delta(&delta) else {
            continue;
        };
        files.push(change);
    }
    Ok(FileList { files, truncated })
}

fn index_kind(status: git2::Status) -> Option<ChangeKind> {
    if status.is_index_renamed() {
        Some(ChangeKind::Renamed)
    } else if status.is_index_typechange() {
        Some(ChangeKind::Typechange)
    } else if status.is_index_deleted() {
        Some(ChangeKind::Deleted)
    } else if status.is_index_new() {
        Some(ChangeKind::Added)
    } else if status.is_index_modified() {
        Some(ChangeKind::Modified)
    } else {
        None
    }
}

fn worktree_kind(status: git2::Status) -> Option<ChangeKind> {
    if status.is_wt_renamed() {
        Some(ChangeKind::Renamed)
    } else if status.is_wt_typechange() {
        Some(ChangeKind::Typechange)
    } else if status.is_wt_deleted() {
        Some(ChangeKind::Deleted)
    } else if status.is_wt_modified() {
        Some(ChangeKind::Modified)
    } else {
        None
    }
}

fn previous_path(delta: Option<git2::DiffDelta<'_>>) -> Option<String> {
    let delta = delta?;
    if !matches!(delta.status(), git2::Delta::Renamed | git2::Delta::Copied) {
        return None;
    }
    let old = delta.old_file().path()?;
    let new = delta.new_file().path();
    if new == Some(old) {
        return None;
    }
    Some(old.to_string_lossy().into_owned())
}

fn path_change_from_delta(delta: &git2::DiffDelta<'_>) -> Option<PathChange> {
    let kind = match delta.status() {
        git2::Delta::Added => ChangeKind::Added,
        git2::Delta::Modified => ChangeKind::Modified,
        git2::Delta::Deleted => ChangeKind::Deleted,
        git2::Delta::Renamed => ChangeKind::Renamed,
        git2::Delta::Copied => ChangeKind::Copied,
        git2::Delta::Typechange => ChangeKind::Typechange,
        git2::Delta::Conflicted => ChangeKind::Conflicted,
        _ => return None,
    };
    let path = delta
        .new_file()
        .path()
        .or_else(|| delta.old_file().path())?;
    let old_path = match kind {
        ChangeKind::Renamed | ChangeKind::Copied => delta
            .old_file()
            .path()
            .map(|old| old.to_string_lossy().into_owned()),
        _ => None,
    };
    Some(PathChange {
        path: path.to_string_lossy().into_owned(),
        old_path,
        kind,
    })
}
