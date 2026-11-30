//! Read-only view of a Git repository.
//!
//! [`Repo`] opens a local work tree (or a bare repository) and loads the data
//! the desktop client draws: a lane-assigned commit history, branches, tags,
//! and working-tree status. Nothing here writes to the repository.

#![forbid(unsafe_code)]

mod error;
mod graph;
mod history;
mod model;
mod refs;
mod repo;
mod status;
mod text;

pub use error::{Error, Result};
pub use graph::{layout, CommitSpec, GraphRow, LaneSegment};
pub use model::{
    BranchInfo, BranchKind, ChangeKind, CommitSummary, Decoration, DecorationKind, FileList,
    HeadInfo, HeadKind, History, PathChange, RepoOperation, Snapshot, TagInfo, WorktreeStatus,
};
pub use repo::Repo;
