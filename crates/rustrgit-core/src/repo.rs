use crate::diff;
use crate::history;
use crate::model::{RepoOperation, Snapshot};
use crate::refs;
use crate::status;
use crate::{Error, FileList, Result, TextDiff, WorktreeDiff};
use std::path::Path;

/// An open Git repository.
///
/// The value keeps the libgit2 repository alive so later calls, such as
/// [`Repo::commit_files`], do not have to discover the work tree again.
pub struct Repo {
    inner: git2::Repository,
}

impl Repo {
    /// Open the repository that contains `path`.
    ///
    /// `path` may be the work tree, the `.git` directory, or any directory
    /// inside the work tree. Discovery walks parent directories the way
    /// `git` does.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Open`] when `path` is not inside a repository.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let inner = git2::Repository::discover(path).map_err(|source| Error::Open {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(Self { inner })
    }

    /// `.git` directory, or the repository itself when it is bare.
    #[must_use]
    pub fn git_dir(&self) -> &Path {
        self.inner.path()
    }

    /// Work tree root. `None` for a bare repository.
    #[must_use]
    pub fn workdir(&self) -> Option<&Path> {
        self.inner.workdir()
    }

    /// Whether this repository has no work tree.
    #[must_use]
    pub fn is_bare(&self) -> bool {
        self.inner.is_bare()
    }

    /// Load history, refs, and status for the window.
    ///
    /// `history_limit` is the maximum number of commits returned. Pass a large
    /// number to walk further. `0` yields an empty history and reports the
    /// history as truncated when the repository has commits.
    ///
    /// # Errors
    ///
    /// Returns a libgit2 error when the repository cannot be read.
    pub fn snapshot(&self, history_limit: usize) -> Result<Snapshot> {
        let mut refs = refs::load(&self.inner)?;
        let head = refs::load_head(&self.inner)?;
        refs::decorate_detached_head(&head, &mut refs.decorations);
        let history = history::load(&self.inner, &refs.decorations, history_limit)?;
        let status = status::load(&self.inner)?;
        Ok(Snapshot {
            git_dir: self.git_dir().to_path_buf(),
            workdir: self.workdir().map(Path::to_path_buf),
            bare: self.is_bare(),
            operation: map_state(self.inner.state()),
            head,
            branches: refs.branches,
            tags: refs.tags,
            history,
            status,
        })
    }

    /// Paths changed by the commit `id` (a full or abbreviated hex id libgit2 accepts).
    ///
    /// The diff is against the first parent, which is the change `git show`
    /// reports for a merge. A root commit is diffed against an empty tree.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadCommitId`] when `id` is not an object id, and a
    /// libgit2 error when the commit cannot be loaded.
    pub fn commit_files(&self, id: &str) -> Result<FileList> {
        status::commit_files(&self.inner, id)
    }

    /// Unified diff of `path` in commit `id`, against its first parent.
    ///
    /// A root commit is diffed against an empty tree. The result is text only;
    /// a binary file is reported with [`TextDiff::binary`] set and no lines.
    ///
    /// # Errors
    ///
    /// Returns [`Error::BadCommitId`] when `id` is not an object id, and a
    /// libgit2 error when the commit or the diff cannot be read.
    pub fn file_diff(&self, id: &str, path: &str) -> Result<TextDiff> {
        diff::commit_diff(&self.inner, id, path)
    }

    /// Unified diff of `path` in the working tree.
    ///
    /// Staged compares the index with `HEAD`, unstaged compares the work tree
    /// with the index, and untracked reads the file as a set of additions.
    ///
    /// # Errors
    ///
    /// Returns a libgit2 error when the diff cannot be read.
    pub fn worktree_file_diff(&self, path: &str, side: WorktreeDiff) -> Result<TextDiff> {
        diff::worktree_diff(&self.inner, path, side)
    }
}

fn map_state(state: git2::RepositoryState) -> RepoOperation {
    match state {
        git2::RepositoryState::Clean => RepoOperation::Clean,
        git2::RepositoryState::Merge => RepoOperation::Merge,
        git2::RepositoryState::Revert => RepoOperation::Revert,
        git2::RepositoryState::RevertSequence => RepoOperation::RevertSequence,
        git2::RepositoryState::CherryPick => RepoOperation::CherryPick,
        git2::RepositoryState::CherryPickSequence => RepoOperation::CherryPickSequence,
        git2::RepositoryState::Bisect => RepoOperation::Bisect,
        git2::RepositoryState::Rebase => RepoOperation::Rebase,
        git2::RepositoryState::RebaseInteractive => RepoOperation::RebaseInteractive,
        git2::RepositoryState::RebaseMerge => RepoOperation::RebaseMerge,
        git2::RepositoryState::ApplyMailbox => RepoOperation::ApplyMailbox,
        git2::RepositoryState::ApplyMailboxOrRebase => RepoOperation::ApplyMailboxOrRebase,
    }
}
