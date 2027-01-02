//! Literal find over the shared committed document snapshot; offsets are UTF-8.
use bd_editor::document::Snapshot;
use bd_search::{Direction, Find, FindOptions, FindProgress, QueryError};
use std::ops::Range;
pub fn next(
    snapshot: &Snapshot,
    needle: &str,
    offset: usize,
    backwards: bool,
) -> Result<Option<Range<usize>>, &'static str> {
    let options = FindOptions {
        direction: if backwards {
            Direction::Backward
        } else {
            Direction::Forward
        },
        ..Default::default()
    };
    let start = snapshot.position(offset).ok_or("Invalid search start")?;
    let mut cursor = Find::literal(
        snapshot.revision(),
        snapshot.lines(),
        start,
        needle,
        options,
    )
    .map_err(QueryError::message)?;
    loop {
        match cursor.advance(snapshot.revision(), 256, |i| snapshot.line(i)) {
            FindProgress::Found(row, r) => {
                let base = snapshot.offset(row).ok_or("Invalid search row")?;
                let range = base + r.start..base + r.end;
                if snapshot.snap(range.start, bd_editor::buffer::Bias::Left) == range.start
                    && snapshot.snap(range.end, bd_editor::buffer::Bias::Right) == range.end
                {
                    return Ok(Some(range));
                }
            }
            FindProgress::Pending => {}
            FindProgress::End => return Ok(None),
            FindProgress::Stale => return Err("Search became stale"),
        }
    }
}
