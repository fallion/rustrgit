//! Public-API tests against real repositories created with libgit2.

use git2::RepositoryInitOptions;
use rustrgit_core::{
    matching_commits, BranchKind, ChangeKind, DiffLineKind, HeadKind, Repo, RepoOperation,
    WorktreeDiff,
};
use std::fs;
use std::path::{Path, PathBuf};

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut options = RepositoryInitOptions::new();
        options.initial_head("main");
        let repo = git2::Repository::init_opts(dir.path(), &options).expect("init");
        repo.config()
            .expect("config")
            .set_bool("core.autocrlf", false)
            .expect("autocrlf");
        drop(repo);
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn git(&self) -> git2::Repository {
        git2::Repository::open(self.path()).expect("reopen")
    }

    fn open(&self) -> Repo {
        Repo::open(self.path()).expect("open")
    }
}

struct Builder<'a> {
    repo: &'a git2::Repository,
    tick: i64,
}

impl<'a> Builder<'a> {
    fn new(repo: &'a git2::Repository) -> Self {
        Self { repo, tick: 0 }
    }

    fn commit(
        &mut self,
        parents: &[git2::Oid],
        message: &str,
        files: &[(&str, &[u8])],
        remove: &[&str],
    ) -> git2::Oid {
        self.commit_ref("HEAD", parents, message, files, remove)
    }

    fn commit_ref(
        &mut self,
        update_ref: &str,
        parents: &[git2::Oid],
        message: &str,
        files: &[(&str, &[u8])],
        remove: &[&str],
    ) -> git2::Oid {
        self.tick += 60;
        let signature = git2::Signature::new(
            "Ada Lovelace",
            "ada@example.com",
            &git2::Time::new(1_700_000_000 + self.tick, 0),
        )
        .expect("signature");
        let parent_commits: Vec<git2::Commit<'_>> = parents
            .iter()
            .map(|oid| self.repo.find_commit(*oid).expect("parent"))
            .collect();
        let parent_tree = parent_commits
            .first()
            .map(|commit| commit.tree().expect("tree"));
        let mut builder = self
            .repo
            .treebuilder(parent_tree.as_ref())
            .expect("treebuilder");
        for path in remove {
            builder.remove(*path).expect("remove");
        }
        for (path, bytes) in files {
            let blob = self.repo.blob(bytes).expect("blob");
            builder.insert(*path, blob, 0o100644).expect("insert");
        }
        let tree_id = builder.write().expect("write tree");
        let tree = self.repo.find_tree(tree_id).expect("tree");
        let parent_refs: Vec<&git2::Commit<'_>> = parent_commits.iter().collect();
        self.repo
            .commit(
                Some(update_ref),
                &signature,
                &signature,
                message,
                &tree,
                &parent_refs,
            )
            .expect("commit")
    }
}

fn checkout(repo: &git2::Repository) {
    let mut options = git2::build::CheckoutBuilder::new();
    options.force();
    repo.checkout_head(Some(&mut options)).expect("checkout");
}

#[test]
fn missing_path_is_an_open_error() {
    let opened = Repo::open(PathBuf::from("/this/path/does/not/exist-rustrgit"));
    let Err(err) = opened else {
        panic!("opening a missing path should fail");
    };
    let message = err.explain();
    assert!(message.contains("does not exist"), "{message}");
}

#[test]
fn plain_folder_is_not_a_repository() {
    let dir = tempfile::tempdir().expect("temp dir");
    let opened = Repo::open(dir.path());
    let Err(err) = opened else {
        panic!("a folder with no .git should fail");
    };
    let message = err.explain();
    assert!(message.contains("is not a Git repository"), "{message}");
}

#[test]
fn unborn_repository_has_no_history() {
    let fixture = Fixture::new();
    let repo = fixture.open();
    let snapshot = repo.snapshot(100).expect("snapshot");
    assert!(snapshot.history.commits.is_empty());
    assert!(!snapshot.history.truncated);
    assert!(matches!(snapshot.head.kind, HeadKind::Unborn { ref name } if name == "main"));
    assert_eq!(snapshot.operation, RepoOperation::Clean);
    assert!(snapshot.status.is_clean());
    assert!(!snapshot.bare);
}

#[test]
fn discover_walks_up_from_a_subdirectory() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    builder.commit(&[], "init\n", &[("README", b"hello\n")], &[]);
    checkout(&git);
    let _ = builder;
    drop(git);

    let nested = fixture.path().join("src/nested");
    fs::create_dir_all(&nested).expect("mkdir");
    let opened = Repo::open(&nested).expect("discover");
    assert_eq!(
        opened.git_dir().canonicalize().expect("canon"),
        fixture.path().join(".git").canonicalize().expect("canon")
    );
}

#[test]
fn history_is_newest_first_and_decorated() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let root = builder.commit(&[], "init\n", &[("README", b"hello\n")], &[]);
    let main = builder.commit(&[root], "main work\n", &[("README", b"hello world\n")], &[]);
    git.branch("feature", &git.find_commit(root).expect("root"), false)
        .expect("branch");
    let feature_commit = builder.commit_ref(
        "refs/heads/feature",
        &[root],
        "feature work\n",
        &[("FEATURE", b"lane\n")],
        &[],
    );
    let merge = builder.commit(
        &[main, feature_commit],
        "merge feature\n\nBring the lane in.\n",
        &[("FEATURE", b"lane\n")],
        &[],
    );
    let object = git.find_object(root, None).expect("object");
    git.tag_lightweight("v0.1.0", &object, false).expect("tag");
    drop(object);
    let signature = git2::Signature::now("Ada Lovelace", "ada@example.com").expect("sig");
    let merge_object = git.find_object(merge, None).expect("object");
    git.tag(
        "v0.2.0",
        &merge_object,
        &signature,
        "second release\n",
        false,
    )
    .expect("annotated tag");
    drop(merge_object);
    drop(signature);
    let _ = builder;
    drop(git);

    let snapshot = fixture.open().snapshot(100).expect("snapshot");
    assert!(matches!(
        snapshot.head.kind,
        HeadKind::Branch { ref name, .. } if name == "main"
    ));
    assert_eq!(snapshot.history.commits[0].summary, "merge feature");
    assert_eq!(snapshot.history.commits[0].body, "Bring the lane in.");
    assert_eq!(
        snapshot
            .history
            .commits
            .last()
            .map(|commit| commit.summary.as_str()),
        Some("init")
    );
    assert!(!snapshot.history.truncated);
    assert!(snapshot.history.max_columns >= 2);

    let position: std::collections::HashMap<&str, usize> = snapshot
        .history
        .commits
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.id.as_str(), index))
        .collect();
    for (index, commit) in snapshot.history.commits.iter().enumerate() {
        for parent in &commit.parent_ids {
            assert!(
                index
                    < position
                        .get(parent.as_str())
                        .copied()
                        .expect("parent in list"),
                "parent of {} should be drawn below it",
                commit.summary
            );
        }
    }

    let tip = &snapshot.history.commits[0];
    assert_eq!(tip.parent_ids.len(), 2);
    assert_eq!(tip.graph.column, 0);
    assert_eq!(tip.graph.parents.len(), 2);
    assert!(tip
        .decorations
        .iter()
        .any(|decoration| decoration.name == "main" && decoration.is_head));
    assert!(tip
        .decorations
        .iter()
        .any(|decoration| decoration.name == "v0.2.0"));

    let feature = snapshot
        .history
        .commits
        .iter()
        .find(|commit| commit.summary == "feature work")
        .expect("feature commit");
    assert!(feature
        .decorations
        .iter()
        .any(|decoration| decoration.name == "feature"));
    assert_ne!(feature.graph.column, 0);

    let root_commit = snapshot
        .history
        .commits
        .iter()
        .find(|commit| commit.summary == "init")
        .expect("root");
    assert!(root_commit
        .decorations
        .iter()
        .any(|decoration| decoration.name == "v0.1.0"));

    let locals: Vec<_> = snapshot
        .branches
        .iter()
        .filter(|branch| branch.kind == BranchKind::Local)
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(locals, vec!["main", "feature"]);
    assert!(snapshot.branches[0].is_head);

    let tag_names: Vec<_> = snapshot.tags.iter().map(|tag| tag.name.as_str()).collect();
    assert_eq!(tag_names, vec!["v0.1.0", "v0.2.0"]);
    assert_eq!(
        snapshot
            .tags
            .iter()
            .find(|tag| tag.name == "v0.2.0")
            .and_then(|tag| tag.message.as_deref()),
        Some("second release")
    );
}

#[test]
fn history_limit_reports_truncation() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let mut parent = None;
    for number in 1..=5 {
        let parents: Vec<git2::Oid> = parent.into_iter().collect();
        parent = Some(builder.commit(
            &parents,
            &format!("commit {number}\n"),
            &[("README", format!("v{number}\n").as_bytes())],
            &[],
        ));
    }
    let _ = builder;
    drop(git);

    let repo = fixture.open();
    let limited = repo.snapshot(2).expect("limited");
    assert_eq!(limited.history.commits.len(), 2);
    assert!(limited.history.truncated);
    assert_eq!(limited.history.commits[0].summary, "commit 5");

    let full = repo.snapshot(10).expect("full");
    assert_eq!(full.history.commits.len(), 5);
    assert!(!full.history.truncated);
    assert!(full
        .history
        .commits
        .iter()
        .all(|commit| commit.graph.column == 0));
}

#[test]
fn detached_head_is_labeled() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let root = builder.commit(&[], "init\n", &[("README", b"hello\n")], &[]);
    builder.commit(&[root], "second\n", &[("README", b"more\n")], &[]);
    git.set_head_detached(root).expect("detach");
    let _ = builder;
    drop(git);

    let snapshot = fixture.open().snapshot(10).expect("snapshot");
    assert!(matches!(snapshot.head.kind, HeadKind::Detached { .. }));
    assert!(snapshot.head.label().starts_with("detached @"));
    let root_commit = snapshot
        .history
        .commits
        .iter()
        .find(|commit| commit.summary == "init")
        .expect("root");
    assert!(root_commit
        .decorations
        .iter()
        .any(|decoration| decoration.name == "HEAD" && decoration.is_head));
}

#[test]
fn commit_files_cover_add_modify_and_delete() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let first = builder.commit(&[], "init\n", &[("a.txt", b"a\n"), ("b.txt", b"b\n")], &[]);
    let second = builder.commit(
        &[first],
        "edit\n",
        &[("a.txt", b"a2\n"), ("c.txt", b"c\n")],
        &["b.txt"],
    );
    let _ = builder;
    drop(git);

    let repo = fixture.open();
    let files = repo.commit_files(&second.to_string()).expect("files");
    let mut described: Vec<_> = files
        .files
        .iter()
        .map(|change| (change.path.as_str(), change.kind))
        .collect();
    described.sort_by_key(|(path, _)| *path);
    assert_eq!(
        described,
        vec![
            ("a.txt", ChangeKind::Modified),
            ("b.txt", ChangeKind::Deleted),
            ("c.txt", ChangeKind::Added),
        ]
    );
    assert!(repo.commit_files("not-an-oid").is_err());
}

#[test]
fn status_splits_staged_unstaged_and_untracked() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    builder.commit(
        &[],
        "init\n",
        &[("README", b"hello\n"), ("keep.txt", b"keep\n")],
        &[],
    );
    checkout(&git);

    let readme = fixture.path().join("README");
    fs::write(&readme, "staged\n").expect("write");
    let mut index = git.index().expect("index");
    index.add_path(Path::new("README")).expect("add");
    index.write().expect("write index");
    fs::write(&readme, "staged\nand unstaged\n").expect("write");
    fs::write(fixture.path().join("notes.txt"), "new\n").expect("untracked");
    fs::remove_file(fixture.path().join("keep.txt")).expect("delete");
    drop(index);
    let _ = builder;
    drop(git);

    let status = fixture.open().snapshot(10).expect("snapshot").status;
    assert!(status
        .staged
        .iter()
        .any(|change| change.path == "README" && change.kind == ChangeKind::Modified));
    assert!(status
        .unstaged
        .iter()
        .any(|change| change.path == "README" && change.kind == ChangeKind::Modified));
    assert!(status
        .unstaged
        .iter()
        .any(|change| change.path == "keep.txt" && change.kind == ChangeKind::Deleted));
    assert!(status
        .untracked
        .iter()
        .any(|change| change.path == "notes.txt" && change.kind == ChangeKind::Untracked));
    assert!(!status.is_clean());
}

#[test]
fn bare_repository_has_no_worktree() {
    let dir = tempfile::tempdir().expect("temp");
    git2::Repository::init_bare(dir.path()).expect("bare");
    let opened = Repo::open(dir.path()).expect("open bare");
    assert!(opened.is_bare());
    assert!(opened.workdir().is_none());
    let snapshot = opened.snapshot(10).expect("snapshot");
    assert!(snapshot.bare);
    assert!(snapshot.workdir.is_none());
    assert!(snapshot.history.commits.is_empty());
    assert!(snapshot.status.is_clean());
}

#[test]
fn commit_diff_marks_added_and_removed_lines() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let root = builder.commit(&[], "init\n", &[("a.txt", b"alpha\nbeta\n")], &[]);
    let child = builder.commit(&[root], "edit a\n", &[("a.txt", b"alpha\ngamma\n")], &[]);
    let _ = builder;
    drop(git);

    let diff = fixture
        .open()
        .file_diff(&child.to_string(), "a.txt")
        .expect("diff");
    assert!(!diff.binary);
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Removed && line.text == "beta"));
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Added && line.text == "gamma"));
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Hunk));
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Context && line.text == "alpha"));
}

#[test]
fn worktree_diff_covers_staged_unstaged_and_untracked() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    builder.commit(&[], "init\n", &[("README", b"hello\n")], &[]);
    checkout(&git);
    fs::write(fixture.path().join("README"), "hello\nstaged\n").expect("write");
    let mut index = git.index().expect("index");
    index.add_path(Path::new("README")).expect("add");
    index.write().expect("write index");
    fs::write(fixture.path().join("README"), "hello\nstaged\nwork\n").expect("write");
    fs::write(fixture.path().join("notes.txt"), "brand new\n").expect("untracked");
    drop(index);
    let _ = builder;
    drop(git);

    let repo = fixture.open();
    let staged = repo
        .worktree_file_diff("README", WorktreeDiff::Staged)
        .expect("staged");
    assert!(staged
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Added && line.text == "staged"));
    let unstaged = repo
        .worktree_file_diff("README", WorktreeDiff::Unstaged)
        .expect("unstaged");
    assert!(unstaged
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Added && line.text == "work"));
    let untracked = repo
        .worktree_file_diff("notes.txt", WorktreeDiff::Untracked)
        .expect("untracked");
    assert!(untracked
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Added && line.text == "brand new"));
}

#[test]
fn literal_pathspec_does_not_treat_the_name_as_a_pattern() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let id = builder.commit(
        &[],
        "names\n",
        &[("star*.txt", b"literal\n"), ("starX.txt", b"other\n")],
        &[],
    );
    let _ = builder;
    drop(git);

    let diff = fixture
        .open()
        .file_diff(&id.to_string(), "star*.txt")
        .expect("diff");
    assert!(diff.lines.iter().any(|line| line.text == "literal"));
    assert!(diff.lines.iter().all(|line| line.text != "other"));
}

#[test]
fn renamed_file_diff_shows_the_edit_not_a_full_add() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let root = builder.commit(&[], "base\n", &[("a.txt", b"hello\n")], &[]);
    let child = builder.commit(
        &[root],
        "rename\n",
        &[("b.txt", b"hello\nworld\n")],
        &["a.txt"],
    );
    let _ = builder;
    drop(git);

    let diff = fixture
        .open()
        .file_diff(&child.to_string(), "b.txt")
        .expect("diff");
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Context && line.text == "hello"));
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Added && line.text == "world"));
}

#[test]
fn binary_and_capped_diffs_are_not_errors() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let binary = builder.commit(&[], "bin\n", &[("bin.dat", b"a\0b")], &[]);
    let mut body = String::new();
    for _ in 0..4_050 {
        body.push_str("x\n");
    }
    let long = builder.commit(&[binary], "long\n", &[("long.txt", body.as_bytes())], &[]);
    let _ = builder;
    drop(git);

    let repo = fixture.open();
    let binary_diff = repo
        .file_diff(&binary.to_string(), "bin.dat")
        .expect("binary");
    assert!(binary_diff.binary);
    assert!(binary_diff.lines.is_empty());
    let long_diff = repo.file_diff(&long.to_string(), "long.txt").expect("long");
    assert!(long_diff.truncated);
    assert_eq!(long_diff.lines.len(), 4_000);
}

#[test]
fn missing_newline_note_is_metadata() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    let root = builder.commit(&[], "nl\n", &[("n.txt", b"hello\n")], &[]);
    let child = builder.commit(&[root], "drop nl\n", &[("n.txt", b"hello")], &[]);
    let _ = builder;
    drop(git);

    let diff = fixture
        .open()
        .file_diff(&child.to_string(), "n.txt")
        .expect("diff");
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == DiffLineKind::Meta && line.text.contains("No newline")));
}

#[cfg(unix)]
#[test]
fn untracked_symlink_shows_the_link_text() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    builder.commit(&[], "init\n", &[("README", b"hi\n")], &[]);
    checkout(&git);
    std::fs::write(fixture.path().join("elsewhere"), "secret contents\n").expect("target");
    std::os::unix::fs::symlink("elsewhere", fixture.path().join("link.txt")).expect("symlink");
    let _ = builder;
    drop(git);

    let diff = fixture
        .open()
        .worktree_file_diff("link.txt", WorktreeDiff::Untracked)
        .expect("diff");
    assert!(diff.lines.iter().any(|line| line.text == "elsewhere"));
    assert!(diff.lines.iter().all(|line| !line.text.contains("secret")));
}

#[test]
fn large_untracked_file_is_capped() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    builder.commit(&[], "init\n", &[("README", b"hi\n")], &[]);
    checkout(&git);
    std::fs::write(fixture.path().join("big.txt"), vec![b'a'; 1_048_576 + 64]).expect("big");
    let _ = builder;
    drop(git);

    let diff = fixture
        .open()
        .worktree_file_diff("big.txt", WorktreeDiff::Untracked)
        .expect("diff");
    assert!(diff.truncated);
    assert!(!diff.binary);
    assert!(diff.lines.len() < 100);
}

#[test]
fn history_filter_matches_message_author_and_hash() {
    let fixture = Fixture::new();
    let git = fixture.git();
    let mut builder = Builder::new(&git);
    builder.commit(&[], "Graph lanes\n", &[("a.txt", b"a\n")], &[]);
    let _ = builder;
    drop(git);

    let history = fixture.open().snapshot(10).expect("snapshot").history;
    assert_eq!(matching_commits(&history, "graph").len(), 1);
    let id = &history.commits[0].id;
    assert_eq!(matching_commits(&history, &id[..7]).len(), 1);
    assert!(matching_commits(&history, "no-such-commit").is_empty());
}
