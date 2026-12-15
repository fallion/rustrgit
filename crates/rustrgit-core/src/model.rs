use crate::graph::GraphRow;
use std::path::PathBuf;

/// In-progress repository operation reported by libgit2.
///
/// rustrgit does not continue these operations. The UI only names them so a
/// repository left mid-merge or mid-rebase is not presented as a normal view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoOperation {
    /// No operation is in progress.
    Clean,
    /// `git merge` has started.
    Merge,
    /// `git revert` of a single commit has started.
    Revert,
    /// A multi-commit revert has started.
    RevertSequence,
    /// `git cherry-pick` of a single commit has started.
    CherryPick,
    /// A multi-commit cherry-pick has started.
    CherryPickSequence,
    /// `git bisect` is in progress.
    Bisect,
    /// A rebase is in progress.
    Rebase,
    /// An interactive rebase is in progress.
    RebaseInteractive,
    /// A rebase stopped with conflicts to resolve.
    RebaseMerge,
    /// `git am` is in progress.
    ApplyMailbox,
    /// Either `git am` or a rebase is in progress and libgit2 cannot tell which.
    ApplyMailboxOrRebase,
}

impl RepoOperation {
    /// Short banner text, or `None` when the repository is idle.
    #[must_use]
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Clean => None,
            Self::Merge => Some("Merge in progress"),
            Self::Revert => Some("Revert in progress"),
            Self::RevertSequence => Some("Revert sequence in progress"),
            Self::CherryPick => Some("Cherry-pick in progress"),
            Self::CherryPickSequence => Some("Cherry-pick sequence in progress"),
            Self::Bisect => Some("Bisect in progress"),
            Self::Rebase => Some("Rebase in progress"),
            Self::RebaseInteractive => Some("Interactive rebase in progress"),
            Self::RebaseMerge => Some("Rebase stopped with conflicts"),
            Self::ApplyMailbox => Some("Mailbox apply in progress"),
            Self::ApplyMailboxOrRebase => Some("Apply or rebase in progress"),
        }
    }
}

/// Where `HEAD` points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeadKind {
    /// `HEAD` is a local branch.
    Branch {
        /// Branch name, without `refs/heads/`.
        name: String,
        /// Commit the branch points at, as a full hex object id.
        target: String,
    },
    /// `HEAD` is a commit that is not a branch tip.
    Detached {
        /// Commit id.
        target: String,
    },
    /// The branch `HEAD` names has no commits yet.
    Unborn {
        /// Branch name `HEAD` would create on the first commit.
        name: String,
    },
}

/// Resolved `HEAD`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadInfo {
    /// How `HEAD` is attached.
    pub kind: HeadKind,
}

impl HeadInfo {
    /// One-line description for a toolbar.
    #[must_use]
    pub fn label(&self) -> String {
        match &self.kind {
            HeadKind::Branch { name, .. } => name.clone(),
            HeadKind::Detached { target } => {
                let short: String = target.chars().take(7).collect();
                format!("detached @ {short}")
            }
            HeadKind::Unborn { name } => format!("{name} (no commits)"),
        }
    }
}

/// Local branch or remote-tracking branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchKind {
    /// `refs/heads/…`.
    Local,
    /// `refs/remotes/…`.
    Remote,
}

/// A branch tip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchInfo {
    /// `main`, or `origin/main` for a remote-tracking branch.
    pub name: String,
    /// Commit the branch points at.
    pub target: String,
    /// This branch is the current `HEAD`.
    pub is_head: bool,
    /// Upstream branch name, when one is configured.
    pub upstream: Option<String>,
    /// Local or remote-tracking.
    pub kind: BranchKind,
}

/// A tag, peeled to a commit when the target is a commit or an annotated tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagInfo {
    /// Tag name, without `refs/tags/`.
    pub name: String,
    /// Object the tag ref points at. For an annotated tag this is the tag object.
    pub target: String,
    /// Commit the tag peels to, when it peels to a commit.
    pub peeled_commit: Option<String>,
    /// First line of an annotated tag message.
    pub message: Option<String>,
}

/// Kind of ref drawn as a chip on a commit row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorationKind {
    /// Local branch.
    LocalBranch,
    /// Remote-tracking branch.
    RemoteBranch,
    /// Tag.
    Tag,
    /// Detached `HEAD`.
    Head,
}

/// A ref that points at a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoration {
    /// Display name (`main`, `origin/main`, `v0.1.0`, `HEAD`).
    pub name: String,
    /// Which kind of ref this is.
    pub kind: DecorationKind,
    /// The ref is the current `HEAD` (local branch or detached `HEAD`).
    pub is_head: bool,
}

/// One commit in the history list, plus the lane geometry for its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSummary {
    /// Full hex object id.
    pub id: String,
    /// First characters of [`Self::id`], for the history list.
    pub short_id: String,
    /// First line of the message.
    pub summary: String,
    /// Message after the subject line.
    pub body: String,
    /// Author name.
    pub author_name: String,
    /// Author email.
    pub author_email: String,
    /// Author time, seconds since the Unix epoch.
    pub author_time: i64,
    /// Author timezone offset, minutes east of UTC.
    pub author_offset_minutes: i32,
    /// Committer name.
    pub committer_name: String,
    /// Committer email.
    pub committer_email: String,
    /// Committer time, seconds since the Unix epoch.
    pub committer_time: i64,
    /// Committer timezone offset, minutes east of UTC.
    pub committer_offset_minutes: i32,
    /// Parent commit ids, first parent first.
    pub parent_ids: Vec<String>,
    /// Branches and tags that point at this commit.
    pub decorations: Vec<Decoration>,
    /// Column assignment for drawing this row of the graph.
    pub graph: GraphRow,
}

/// Commit list in the order it should be drawn, newest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    /// Commits, newest first.
    pub commits: Vec<CommitSummary>,
    /// Widest row, counting from column 0. At least 1.
    pub max_columns: usize,
    /// The walk stopped because it reached the requested limit.
    pub truncated: bool,
}

/// How a path differs between two trees, or between the index and the work tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// Path exists only on the new side.
    Added,
    /// Contents or mode changed.
    Modified,
    /// Path exists only on the old side.
    Deleted,
    /// Path was renamed. [`PathChange::old_path`] is the previous name.
    Renamed,
    /// Path was copied. [`PathChange::old_path`] is the source.
    Copied,
    /// File mode changed between file, symlink, and submodule.
    Typechange,
    /// Path is not in the index or `HEAD`.
    Untracked,
    /// Index entry is unmerged.
    Conflicted,
}

impl ChangeKind {
    /// Single-letter status, in the style of `git status --short`.
    #[must_use]
    pub fn letter(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Copied => "C",
            Self::Typechange => "T",
            Self::Untracked => "?",
            Self::Conflicted => "U",
        }
    }
}

/// One changed path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathChange {
    /// Path relative to the work tree, using the new name when the path moved.
    pub path: String,
    /// Previous path for a rename or copy.
    pub old_path: Option<String>,
    /// What changed.
    pub kind: ChangeKind,
}

impl PathChange {
    /// `old -> new` for renames and copies, otherwise the path.
    #[must_use]
    pub fn label(&self) -> String {
        match &self.old_path {
            Some(old) => format!("{old} -> {}", self.path),
            None => self.path.clone(),
        }
    }
}

/// Staged, unstaged, untracked, and conflicted paths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorktreeStatus {
    /// Changes in the index relative to `HEAD`.
    pub staged: Vec<PathChange>,
    /// Changes in the work tree relative to the index, excluding untracked files.
    pub unstaged: Vec<PathChange>,
    /// Files that are not in the index.
    pub untracked: Vec<PathChange>,
    /// Unmerged index entries.
    pub conflicted: Vec<PathChange>,
    /// At least one list was cut off at the reader's cap.
    pub truncated: bool,
}

impl WorktreeStatus {
    /// No staged, unstaged, untracked, or conflicted paths.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.staged.is_empty()
            && self.unstaged.is_empty()
            && self.untracked.is_empty()
            && self.conflicted.is_empty()
    }
}

/// Paths touched by one commit, compared with its first parent (or the empty tree).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileList {
    /// Changed paths.
    pub files: Vec<PathChange>,
    /// The list was cut off.
    pub truncated: bool,
}

/// Which side of a line a unified diff is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    /// `diff --git`, `index`, `---`, and `+++` lines.
    Header,
    /// An `@@` hunk header.
    Hunk,
    /// A line present on both sides.
    Context,
    /// A line added on the new side.
    Added,
    /// A line removed from the old side.
    Removed,
    /// Anything else libgit2 reports, such as a "\ No newline" note.
    Meta,
}

/// One line of a unified diff, without the leading `+`/`-`/` ` marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    /// How to color the line.
    pub kind: DiffLineKind,
    /// Line number on the old side. Absent for additions and some headers.
    pub old_lineno: Option<u32>,
    /// Line number on the new side. Absent for deletions and some headers.
    pub new_lineno: Option<u32>,
    /// Line text, without the trailing newline.
    pub text: String,
}

/// A unified diff for one path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextDiff {
    /// Path the diff was requested for.
    pub path: String,
    /// The file is binary, so no text lines are included.
    pub binary: bool,
    /// The line list was cut off.
    pub truncated: bool,
    /// Unified diff lines, in order.
    pub lines: Vec<DiffLine>,
}

/// Where a working-tree diff is taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorktreeDiff {
    /// Index compared with `HEAD`.
    Staged,
    /// Work tree compared with the index, for a tracked path.
    Unstaged,
    /// A path that is not in the index.
    Untracked,
}

/// Everything the window shows for one repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// `.git` directory.
    pub git_dir: PathBuf,
    /// Work tree, when the repository is not bare.
    pub workdir: Option<PathBuf>,
    /// The repository has no work tree.
    pub bare: bool,
    /// Merge, rebase, or other in-progress operation.
    pub operation: RepoOperation,
    /// Current `HEAD`.
    pub head: HeadInfo,
    /// Local branches first (current branch at the top), then remote-tracking branches.
    pub branches: Vec<BranchInfo>,
    /// Tags, sorted by name.
    pub tags: Vec<TagInfo>,
    /// Commit history.
    pub history: History,
    /// Working tree compared with the index and `HEAD`.
    pub status: WorktreeStatus,
}
