# Changelog

## 0.5.1

- Independent editor version without `-dev`, defaulting to the Dragon black/red palette.
- Unified minimal header with `bd-gui::header_menu_region` (`File`, `Edit`, `View`), clean rectangular document tabs, contextual-only `Save` when dirty, and `Find`.
- Three-mode synced Markdown editing (`Edit`, `Split`, `Read`) sharing one document buffer, selection, and bidirectional scroll sync (`Ctrl+Shift+M`).
- Collapsible project sidebar moved to a slim 40px edge rail with its own toggle (`Ctrl+B`), single `Open` action, and minimal empty state.

## 0.5.0-dev

Initial native Vesper Edit: shared native editor with project tree and search,
tabs/splits, safe explicit save/new/copy, dirty close guard, lexical roles and
line numbers, shared modal maps, read-only Git status/gutters and staged
desktop entry with desktop-specific defaults.
