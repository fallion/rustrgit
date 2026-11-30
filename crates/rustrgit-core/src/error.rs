use std::path::PathBuf;

/// Failure returned by [`crate::Repo`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// `path` is not inside a Git repository libgit2 can open.
    #[error("could not open a repository at {}: {source}", path.display())]
    Open {
        /// Path that was passed to [`crate::Repo::open`].
        path: PathBuf,
        /// Underlying libgit2 error.
        #[source]
        source: git2::Error,
    },

    /// A commit id string was not a valid Git object id.
    #[error("invalid commit id '{id}': {source}")]
    BadCommitId {
        /// The string that failed to parse.
        id: String,
        /// Underlying libgit2 error.
        #[source]
        source: git2::Error,
    },

    /// Any other libgit2 error.
    #[error(transparent)]
    Git(#[from] git2::Error),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Sentence for the window. A missing path and a normal folder get
    /// different wording so the folder picker can say what went wrong.
    #[must_use]
    pub fn explain(&self) -> String {
        match self {
            Self::Open { path, source } => {
                if !path.exists() {
                    format!("{} does not exist.", path.display())
                } else if source.code() == git2::ErrorCode::NotFound {
                    format!("{} is not a Git repository.", path.display())
                } else {
                    self.to_string()
                }
            }
            _ => self.to_string(),
        }
    }
}
