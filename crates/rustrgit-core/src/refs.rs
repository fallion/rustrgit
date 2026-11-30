use crate::model::{
    BranchInfo, BranchKind, Decoration, DecorationKind, HeadInfo, HeadKind, TagInfo,
};
use crate::Result;
use std::collections::HashMap;

pub(crate) type DecorationMap = HashMap<git2::Oid, Vec<Decoration>>;

pub(crate) struct RefSet {
    pub branches: Vec<BranchInfo>,
    pub tags: Vec<TagInfo>,
    pub decorations: DecorationMap,
}

pub(crate) fn load(repo: &git2::Repository) -> Result<RefSet> {
    let mut decorations: DecorationMap = HashMap::new();
    let branches = load_branches(repo, &mut decorations)?;
    let tags = load_tags(repo, &mut decorations)?;
    sort_decorations(&mut decorations);
    Ok(RefSet {
        branches,
        tags,
        decorations,
    })
}

pub(crate) fn load_head(repo: &git2::Repository) -> Result<HeadInfo> {
    match repo.head() {
        Ok(head) => head_from_reference(&head),
        Err(err) if err.code() == git2::ErrorCode::UnbornBranch => Ok(HeadInfo {
            kind: HeadKind::Unborn {
                name: unborn_branch_name(repo),
            },
        }),
        Err(err) => Err(err.into()),
    }
}

/// Detached `HEAD` is not a branch, so it is not added while listing branches.
pub(crate) fn decorate_detached_head(head: &HeadInfo, decorations: &mut DecorationMap) {
    let HeadKind::Detached { target } = &head.kind else {
        return;
    };
    let Ok(oid) = git2::Oid::from_str(target) else {
        return;
    };
    decorations.entry(oid).or_default().push(Decoration {
        name: "HEAD".to_owned(),
        kind: DecorationKind::Head,
        is_head: true,
    });
    sort_decorations_vec(decorations.get_mut(&oid).expect("just inserted"));
}

fn head_from_reference(head: &git2::Reference<'_>) -> Result<HeadInfo> {
    if head.is_branch() {
        let name = head.shorthand().unwrap_or("HEAD").to_owned();
        let target = match head.peel_to_commit() {
            Ok(commit) => commit.id().to_string(),
            Err(_) => head.target().map(|oid| oid.to_string()).unwrap_or_default(),
        };
        return Ok(HeadInfo {
            kind: HeadKind::Branch { name, target },
        });
    }

    if let Ok(commit) = head.peel_to_commit() {
        return Ok(HeadInfo {
            kind: HeadKind::Detached {
                target: commit.id().to_string(),
            },
        });
    }

    Ok(HeadInfo {
        kind: HeadKind::Unborn {
            name: head.shorthand().unwrap_or("HEAD").to_owned(),
        },
    })
}

fn unborn_branch_name(repo: &git2::Repository) -> String {
    let Ok(head) = repo.find_reference("HEAD") else {
        return "HEAD".to_owned();
    };
    let Ok(Some(target)) = head.symbolic_target() else {
        return "HEAD".to_owned();
    };
    target
        .strip_prefix("refs/heads/")
        .unwrap_or("HEAD")
        .to_owned()
}

fn load_branches(
    repo: &git2::Repository,
    decorations: &mut DecorationMap,
) -> Result<Vec<BranchInfo>> {
    let mut branches = Vec::new();
    for item in repo.branches(None)? {
        let (branch, kind) = item?;
        let Some(name) = branch.name()? else {
            continue;
        };
        let Ok(commit) = branch.get().peel_to_commit() else {
            continue;
        };
        let kind = match kind {
            git2::BranchType::Local => BranchKind::Local,
            git2::BranchType::Remote => BranchKind::Remote,
        };
        let is_head = branch.is_head();
        let upstream = branch
            .upstream()
            .ok()
            .and_then(|upstream| upstream.name().ok().flatten().map(str::to_owned));
        decorations
            .entry(commit.id())
            .or_default()
            .push(Decoration {
                name: name.to_owned(),
                kind: match kind {
                    BranchKind::Local => DecorationKind::LocalBranch,
                    BranchKind::Remote => DecorationKind::RemoteBranch,
                },
                is_head,
            });
        branches.push(BranchInfo {
            name: name.to_owned(),
            target: commit.id().to_string(),
            is_head,
            upstream,
            kind,
        });
    }
    branches.sort_by(|left, right| {
        right
            .is_head
            .cmp(&left.is_head)
            .then(kind_rank(left.kind).cmp(&kind_rank(right.kind)))
            .then(left.name.cmp(&right.name))
    });
    Ok(branches)
}

fn load_tags(repo: &git2::Repository, decorations: &mut DecorationMap) -> Result<Vec<TagInfo>> {
    let mut tags = Vec::new();
    for name in repo.tag_names(None)?.iter() {
        let Some(name) = name? else {
            continue;
        };
        let reference = repo.find_reference(&format!("refs/tags/{name}"))?;
        let peeled = reference.peel_to_commit().ok();
        let message = tag_summary(&reference);
        if let Some(commit) = &peeled {
            decorations
                .entry(commit.id())
                .or_default()
                .push(Decoration {
                    name: name.to_owned(),
                    kind: DecorationKind::Tag,
                    is_head: false,
                });
        }
        let target = reference
            .target()
            .map(|oid| oid.to_string())
            .or_else(|| peeled.as_ref().map(|commit| commit.id().to_string()))
            .unwrap_or_default();
        tags.push(TagInfo {
            name: name.to_owned(),
            target,
            peeled_commit: peeled.map(|commit| commit.id().to_string()),
            message,
        });
    }
    tags.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(tags)
}

fn tag_summary(reference: &git2::Reference<'_>) -> Option<String> {
    let tag = reference.peel_to_tag().ok()?;
    let message = tag.message().ok().flatten()?;
    let line = message.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

fn kind_rank(kind: BranchKind) -> u8 {
    match kind {
        BranchKind::Local => 0,
        BranchKind::Remote => 1,
    }
}

fn decoration_rank(kind: DecorationKind) -> u8 {
    match kind {
        DecorationKind::Head => 0,
        DecorationKind::LocalBranch => 1,
        DecorationKind::RemoteBranch => 2,
        DecorationKind::Tag => 3,
    }
}

fn sort_decorations(map: &mut DecorationMap) {
    for decorations in map.values_mut() {
        sort_decorations_vec(decorations);
    }
}

fn sort_decorations_vec(decorations: &mut [Decoration]) {
    decorations.sort_by(|left, right| {
        right
            .is_head
            .cmp(&left.is_head)
            .then(decoration_rank(left.kind).cmp(&decoration_rank(right.kind)))
            .then(left.name.cmp(&right.name))
    });
}
