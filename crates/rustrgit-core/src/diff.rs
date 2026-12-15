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
    let old_path = rename_source(&crate::status::commit_files(repo, id)?.files, path);
    let mut options = path_options(&specs(path, old_path.as_deref()));
    let mut diff =
        repo.diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(&mut options))?;
    diff.find_similar(None)?;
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
            let old_path = rename_source(&crate::status::load(repo)?.staged, path);
            let mut options = path_options(&specs(path, old_path.as_deref()));
            let mut diff = repo.diff_tree_to_index(head.as_ref(), None, Some(&mut options))?;
            diff.find_similar(None)?;
            collect(path, &mut diff)
        }
        WorktreeDiff::Unstaged => {
            let old_path = rename_source(&crate::status::load(repo)?.unstaged, path);
            let mut options = path_options(&specs(path, old_path.as_deref()));
            let mut diff = repo.diff_index_to_workdir(None, Some(&mut options))?;
            diff.find_similar(None)?;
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

fn path_options(paths: &[&str]) -> git2::DiffOptions {
    let mut options = git2::DiffOptions::new();
    // A path from the file list is a literal name. `*` or `[` in that name
    // must not be read as an fnmatch pattern.
    options.disable_pathspec_match(true);
    options.context_lines(3);
    for path in paths {
        options.pathspec(*path);
    }
    options
}

fn specs<'a>(path: &'a str, old_path: Option<&'a str>) -> Vec<&'a str> {
    match old_path {
        Some(old) if old != path => vec![path, old],
        _ => vec![path],
    }
}

fn empty(path: &str) -> TextDiff {
    TextDiff {
        path: path.to_owned(),
        binary: false,
        truncated: false,
        lines: Vec::new(),
    }
}

fn rename_source(files: &[crate::model::PathChange], path: &str) -> Option<String> {
    files
        .iter()
        .find(|change| change.path == path)
        .and_then(|change| change.old_path.clone())
}

fn delta_matches(delta: &git2::DiffDelta<'_>, path: &str) -> bool {
    let wanted = std::path::Path::new(path);
    delta.new_file().path() == Some(wanted) || delta.old_file().path() == Some(wanted)
}

fn collect(path: &str, diff: &mut git2::Diff<'_>) -> Result<TextDiff> {
    let mut lines = Vec::new();
    let mut binary = false;
    let mut truncated = false;
    // Returning false from this callback makes git2 fail the print. Keep
    // returning true and ignore the rest once the cap or a binary marker hits.
    diff.print(git2::DiffFormat::Patch, |delta, _hunk, line| {
        if binary || truncated || !delta_matches(&delta, path) {
            return true;
        }
        if lines.len() >= MAX_LINES {
            truncated = true;
            return true;
        }
        let origin = line.origin();
        if origin == 'B' {
            binary = true;
            return true;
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
        '+' => DiffLineKind::Added,
        '-' => DiffLineKind::Removed,
        ' ' => DiffLineKind::Context,
        'H' => DiffLineKind::Hunk,
        'F' => DiffLineKind::Header,
        // `>`, `<`, and `=` are "\ No newline at end of file" notes.
        _ => DiffLineKind::Meta,
    }
}

const MAX_UNTRACKED_BYTES: u64 = 1_048_576;

fn untracked_diff(repo: &git2::Repository, path: &str) -> Result<TextDiff> {
    let Some(root) = repo.workdir() else {
        return Ok(empty(path));
    };
    let full = root.join(path);
    let meta = match std::fs::symlink_metadata(&full) {
        Ok(meta) => meta,
        Err(_) => return Ok(empty(path)),
    };
    if meta.file_type().is_symlink() {
        let Ok(target) = std::fs::read_link(&full) else {
            return Ok(empty(path));
        };
        return Ok(TextDiff {
            path: path.to_owned(),
            binary: false,
            truncated: false,
            lines: vec![DiffLine {
                kind: DiffLineKind::Added,
                old_lineno: None,
                new_lineno: Some(1),
                text: target.display().to_string(),
            }],
        });
    }
    let Ok(file) = std::fs::File::open(&full) else {
        return Ok(empty(path));
    };
    let mut reader = std::io::BufReader::new(file);
    let mut lines = Vec::new();
    let mut read_bytes = 0u64;
    let mut truncated = false;
    let mut lineno = 0u32;
    while let Some(chunk) = read_line_capped(&mut reader, 64 * 1024) {
        if lines.len() >= MAX_LINES || read_bytes >= MAX_UNTRACKED_BYTES {
            truncated = true;
            break;
        }
        read_bytes += chunk.len() as u64;
        if chunk.contains(&0) {
            return Ok(TextDiff {
                path: path.to_owned(),
                binary: true,
                truncated: false,
                lines: Vec::new(),
            });
        }
        lineno += 1;
        let text = String::from_utf8_lossy(&chunk)
            .trim_end_matches(['\n', '\r'])
            .to_owned();
        lines.push(DiffLine {
            kind: DiffLineKind::Added,
            old_lineno: None,
            new_lineno: Some(lineno),
            text,
        });
    }
    Ok(TextDiff {
        path: path.to_owned(),
        binary: false,
        truncated,
        lines,
    })
}

/// Read one line, including its newline, stopping after `cap` bytes.
fn read_line_capped(reader: &mut impl std::io::BufRead, cap: usize) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    loop {
        let (chunk, consume_n, done) = {
            let available = reader.fill_buf().ok()?;
            if available.is_empty() {
                break;
            }
            if let Some(pos) = available.iter().position(|byte| *byte == b'\n') {
                (available[..=pos].to_vec(), pos + 1, true)
            } else {
                let room = cap.saturating_sub(buf.len()).max(1);
                let take = available.len().min(room);
                (available[..take].to_vec(), take, false)
            }
        };
        reader.consume(consume_n);
        buf.extend_from_slice(&chunk);
        if done || buf.len() >= cap {
            break;
        }
    }
    if buf.is_empty() {
        None
    } else {
        Some(buf)
    }
}
