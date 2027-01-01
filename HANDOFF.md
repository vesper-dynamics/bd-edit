# bd-edit · handoff

Updated 2027-01-01.

## True now

- Unified minimal header on the Dragon palette (`header_menu_region` for `File`/`Edit`/`View`, clean document tabs, contextual `Save` when dirty, `Find`), slim 40px collapsible project rail (`Ctrl+B`), splits, quick open, search/replace, syntax colors, Git gutters and Code, Vim or Helix keys.
- Three-mode synced Markdown (`Edit`, `Split`, `Read`) sharing one buffer, selection, and bidirectional scroll sync (`Ctrl+Shift+M`).
- Saving is atomic and refuses files changed elsewhere. Unsaved tabs ask first.
- Opens text and source files by default inside Baby Dragon only.
- Independent version `0.5.1`.

## Broken or untested

- Preview covers a subset of Markdown; real workstation scroll behavior remains to be reviewed.
- Highlighting is simple and line by line; there is no language server.
- Large files, input methods and saving during log out are untested.

## Next

- Highlighting state across lines.
- Save prompts when the session ends.
