# Ownership

- `files.rs` owns regular local UTF-8 snapshots, timestamps, identity, pure
  LF/CRLF conversion and explicit atomic save. Linux openat/no-follow,
  pinned directory fd, exact before/after metadata + content check,
  owner/mode/link/xattr refusal, fsync and no-clobber new-file publication.
  Optimistic external-edit detection is not a filesystem transaction against
  a noncooperating attacker in the final check/rename interval.
- `project.rs` lists an explicit bounded directory, no default home crawl,
  hidden/build subtree and link avoidance. Quick Open ranks names; explicit
  project search uses bd-search in a background task with a byte/hit budget.
- `find.rs` navigates immutable bd-editor snapshots with bd-search Find,
  converting line-local matches to complete grapheme byte ranges.
- `syntax.rs` provides lightweight bounded per-line role spans, not a full
  grammar; the optional shared code surface paints line numbers, monospaced
  text and markers. No second text/shaping or keymap implementation.
- `git.rs` reads explicit trusted worktree via bd-git. Index coordinates
  are never overlaid on divergent working text. Indicators disappear on
  unsaved edits.
- `view` owns tab/pane identity, exact explicit save copies, application
  actions and stale asynchronous results; each tab retains its own
  DocumentField with the same shared engine and undo history.
