//! Read-only Git projections; never stage, commit or invoke an external agent.
use bd_git::Comparison;
use bd_gui::Role;
use std::{collections::BTreeMap, path::Path};
pub fn status(root: &Path) -> (String, BTreeMap<String, String>) {
    let Ok(snapshot) = bd_git::inspect(root, 0) else {
        return ("No Git worktree at selected root".into(), BTreeMap::new());
    };
    let label = format!(
        "Git · {}",
        snapshot.status.branch.unwrap_or_else(|| "detached".into())
    );
    let files = snapshot
        .files
        .into_iter()
        .map(|f| {
            let code = format!(
                "{}{}",
                f.staged.map_or(' ', |k| k.code()),
                f.worktree.map_or(' ', |k| k.code())
            );
            (f.path, code)
        })
        .collect();
    (label, files)
}
pub fn markers(root: &Path, path: &Path) -> BTreeMap<usize, Role> {
    let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
        return BTreeMap::new();
    };
    let mut markers = BTreeMap::new();
    let Ok(worktree) = bd_git::diff_file(root, relative, Comparison::Worktree, 0) else {
        return markers;
    };
    if worktree.binary {
        return markers;
    }
    // Staged line coordinates refer to the index, not a divergent worktree.
    // Only use them when the worktree has no unstaged content changes.
    let diff = if worktree.hunks.is_empty() {
        bd_git::diff_file(root, relative, Comparison::Staged, 0).unwrap_or(worktree)
    } else {
        worktree
    };
    if diff.binary {
        return markers;
    }
    let lines =
        crate::files::FileBase::open(path, false).map_or(1, |base| base.text().split('\n').count());
    for hunk in diff.hunks {
        let mut nearby = hunk.new_start.max(1).min(lines);
        for row in hunk.lines {
            if let Some(line) = row.new_line {
                nearby = line.min(lines);
                match row.kind {
                    bd_git::LineKind::Added => {
                        markers.insert(nearby, Role::Success);
                    }
                    bd_git::LineKind::Modified => {
                        markers.insert(nearby, Role::Changed);
                    }
                    _ => {}
                }
            } else if row.kind == bd_git::LineKind::Removed {
                markers.entry(nearby).or_insert(Role::Error);
            }
        }
    }
    markers
}
