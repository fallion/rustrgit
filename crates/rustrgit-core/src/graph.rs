//! Column layout for a commit graph.
//!
//! `commits` is newest-first, the order a history view draws from top to bottom.
//! The first parent keeps the commit's column. Each extra parent opens a column
//! to the side, or joins a column that is already waiting for that commit.
//! A later row reuses the column that was reserved for it, so a branch stays in
//! one lane until it merges.

/// One commit, reduced to the ids the layout needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSpec<I> {
    /// This commit.
    pub id: I,
    /// Parents, first parent first. Ids that never appear as [`Self::id`] simply
    /// leave a lane open at the bottom of the list (a truncated history).
    pub parents: Vec<I>,
}

/// A lane crossing a row: which column, and which palette index to paint it with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneSegment {
    /// Column index, starting at 0 on the left.
    pub column: usize,
    /// Palette index. The renderer maps this onto a color table.
    pub color: u8,
}

/// Geometry of one history row.
///
/// Paint in this order:
/// 1. [`Self::through`] lanes run the full height of the row.
/// 2. If [`Self::incoming`], draw a line from the top of the row to the node.
/// 3. [`Self::parents`] leave the node (the vertical center) and reach the
///    bottom of the row in [`LaneSegment::column`].
/// 4. Draw the node in [`Self::column`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRow {
    /// Column of this commit's node.
    pub column: usize,
    /// Palette index of the node and of the first-parent lane.
    pub color: u8,
    /// A previous row reserved this column for this commit.
    pub incoming: bool,
    /// Lanes that pass straight through the row because they are waiting for
    /// some other commit.
    pub through: Vec<LaneSegment>,
    /// Lines from this node down to its parents. The first entry is the first parent.
    pub parents: Vec<LaneSegment>,
}

impl GraphRow {
    /// Columns this row occupies, counting from zero. At least 1.
    #[must_use]
    pub fn span(&self) -> usize {
        let mut span = self.column.saturating_add(1);
        for segment in self.through.iter().chain(self.parents.iter()) {
            span = span.max(segment.column.saturating_add(1));
        }
        span
    }
}

#[derive(Clone, Copy)]
struct Lane<I> {
    expected: Option<I>,
    color: u8,
}

/// Lay out `commits` (newest first) into one [`GraphRow`] per commit.
#[must_use]
pub fn layout<I: Copy + Eq>(commits: &[CommitSpec<I>]) -> Vec<GraphRow> {
    let mut lanes: Vec<Lane<I>> = Vec::new();
    let mut next_color: u8 = 0;
    let mut rows = Vec::with_capacity(commits.len());

    for commit in commits {
        let found = lanes
            .iter()
            .position(|lane| lane.expected == Some(commit.id));
        let incoming = found.is_some();
        let column = if let Some(column) = found {
            column
        } else if let Some(column) = lanes.iter().position(|lane| lane.expected.is_none()) {
            lanes[column].color = alloc_color(&mut next_color);
            column
        } else {
            let color = alloc_color(&mut next_color);
            lanes.push(Lane {
                expected: None,
                color,
            });
            lanes.len() - 1
        };
        let color = lanes[column].color;

        let through = lanes
            .iter()
            .enumerate()
            .filter(|(index, lane)| *index != column && lane.expected.is_some())
            .map(|(index, lane)| LaneSegment {
                column: index,
                color: lane.color,
            })
            .collect();

        let mut parents = Vec::with_capacity(commit.parents.len());
        if let Some(first) = commit.parents.first().copied() {
            if let Some(existing) = lanes.iter().position(|lane| lane.expected == Some(first)) {
                parents.push(LaneSegment {
                    column: existing,
                    color: lanes[existing].color,
                });
                if existing != column {
                    lanes[column].expected = None;
                }
            } else {
                lanes[column].expected = Some(first);
                lanes[column].color = color;
                parents.push(LaneSegment { column, color });
            }
        } else {
            lanes[column].expected = None;
        }

        for parent in commit.parents.iter().copied().skip(1) {
            if let Some(existing) = lanes.iter().position(|lane| lane.expected == Some(parent)) {
                parents.push(LaneSegment {
                    column: existing,
                    color: lanes[existing].color,
                });
                continue;
            }
            let parent_color = alloc_color(&mut next_color);
            if let Some(free) = lanes.iter().position(|lane| lane.expected.is_none()) {
                lanes[free].expected = Some(parent);
                lanes[free].color = parent_color;
                parents.push(LaneSegment {
                    column: free,
                    color: parent_color,
                });
            } else {
                lanes.push(Lane {
                    expected: Some(parent),
                    color: parent_color,
                });
                parents.push(LaneSegment {
                    column: lanes.len() - 1,
                    color: parent_color,
                });
            }
        }

        while lanes.last().is_some_and(|lane| lane.expected.is_none()) {
            lanes.pop();
        }

        rows.push(GraphRow {
            column,
            color,
            incoming,
            through,
            parents,
        });
    }

    rows
}

fn alloc_color(next: &mut u8) -> u8 {
    let color = *next;
    *next = next.wrapping_add(1);
    color
}

#[cfg(test)]
mod tests {
    use super::{layout, CommitSpec, GraphRow};

    fn spec(id: u32, parents: &[u32]) -> CommitSpec<u32> {
        CommitSpec {
            id,
            parents: parents.to_vec(),
        }
    }

    fn parent_columns(row: &GraphRow) -> Vec<usize> {
        row.parents.iter().map(|segment| segment.column).collect()
    }

    fn through_columns(row: &GraphRow) -> Vec<usize> {
        row.through.iter().map(|segment| segment.column).collect()
    }

    #[test]
    fn empty_history_has_no_rows() {
        let rows = layout::<u32>(&[]);
        assert!(rows.is_empty());
    }

    #[test]
    fn single_root_is_one_column() {
        let rows = layout(&[spec(1, &[])]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].column, 0);
        assert!(!rows[0].incoming);
        assert!(rows[0].parents.is_empty());
        assert!(rows[0].through.is_empty());
        assert_eq!(rows[0].span(), 1);
    }

    #[test]
    fn linear_history_stays_in_column_zero() {
        let rows = layout(&[spec(3, &[2]), spec(2, &[1]), spec(1, &[])]);
        assert!(rows.iter().all(|row| row.column == 0));
        assert!(!rows[0].incoming);
        assert!(rows[1].incoming && rows[2].incoming);
        assert_eq!(parent_columns(&rows[0]), vec![0]);
        assert_eq!(parent_columns(&rows[1]), vec![0]);
        assert!(rows[2].parents.is_empty());
        assert!(rows.iter().all(|row| row.color == 0));
        assert!(rows.iter().all(|row| row.span() == 1));
    }

    #[test]
    fn two_tips_of_one_root_open_a_second_column() {
        // A and B both parent R. Drawn newest first.
        let rows = layout(&[spec(1, &[3]), spec(2, &[3]), spec(3, &[])]);
        assert_eq!(rows[0].column, 0);
        assert_eq!(parent_columns(&rows[0]), vec![0]);
        assert_eq!(rows[1].column, 1);
        assert!(!rows[1].incoming);
        assert_eq!(through_columns(&rows[1]), vec![0]);
        assert_eq!(parent_columns(&rows[1]), vec![0]);
        assert_ne!(rows[0].color, rows[1].color);
        assert_eq!(rows[2].column, 0);
        assert!(rows[2].incoming);
        assert!(rows[2].parents.is_empty());
    }

    #[test]
    fn merge_reserves_a_lane_for_the_side_branch() {
        // M parents [A, B], A parents [R], B parents [R], R is the root.
        let rows = layout(&[spec(1, &[2, 3]), spec(2, &[4]), spec(3, &[4]), spec(4, &[])]);
        assert_eq!(rows[0].column, 0);
        assert_eq!(parent_columns(&rows[0]), vec![0, 1]);
        assert_eq!(rows[0].parents[0].color, rows[0].color);
        assert_ne!(rows[0].parents[1].color, rows[0].color);

        assert_eq!(rows[1].column, 0);
        assert!(rows[1].incoming);
        assert_eq!(through_columns(&rows[1]), vec![1]);
        assert_eq!(parent_columns(&rows[1]), vec![0]);

        assert_eq!(rows[2].column, 1);
        assert!(rows[2].incoming);
        assert_eq!(through_columns(&rows[2]), vec![0]);
        assert_eq!(parent_columns(&rows[2]), vec![0]);

        assert_eq!(rows[3].column, 0);
        assert!(rows[3].incoming);
        assert!(rows[3].parents.is_empty());
        assert_eq!(rows.iter().map(GraphRow::span).max(), Some(2));
    }

    #[test]
    fn sequential_merges_reuse_lanes() {
        // C parents [B, T2], B parents [A, T1], T2 and T1 parent A, A is the root.
        let rows = layout(&[
            spec(5, &[4, 3]),
            spec(4, &[1, 2]),
            spec(3, &[1]),
            spec(2, &[1]),
            spec(1, &[]),
        ]);
        assert_eq!(parent_columns(&rows[0]), vec![0, 1]);
        assert_eq!(rows[1].column, 0);
        assert_eq!(through_columns(&rows[1]), vec![1]);
        assert_eq!(parent_columns(&rows[1]), vec![0, 2]);
        assert_eq!(rows[2].column, 1);
        assert_eq!(parent_columns(&rows[2]), vec![0]);
        assert_eq!(rows[3].column, 2);
        assert_eq!(parent_columns(&rows[3]), vec![0]);
        assert_eq!(rows[4].column, 0);
        assert!(rows[4].parents.is_empty());
        assert!(rows.iter().all(|row| row.span() <= 3));
    }

    #[test]
    fn octopus_merge_opens_one_column_per_extra_parent() {
        let rows = layout(&[spec(1, &[2, 3, 4])]);
        assert_eq!(rows[0].column, 0);
        assert_eq!(parent_columns(&rows[0]), vec![0, 1, 2]);
        assert_eq!(rows[0].span(), 3);
    }
}
