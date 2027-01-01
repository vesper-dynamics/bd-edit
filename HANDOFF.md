# bd-edit · handoff

Updated 2026-12-31.

## True now

- Tabs, splits, project tree, quick open, search and replace, syntax colors, Git
  gutters and Code, Vim or Helix keys.
- Markdown preview and source-position navigation adapted from synweft.
- Saving is atomic and refuses files changed elsewhere. Unsaved tabs ask first.
- Opens text and source files by default inside Baby Dragon only.

## Broken or untested

- Preview covers a subset of Markdown; real workstation scroll behavior remains to be reviewed.
- Highlighting is simple and line by line; there is no language server.
- Large files, input methods and saving during log out are untested.

## Next

- Highlighting state across lines.
- Save prompts when the session ends.
