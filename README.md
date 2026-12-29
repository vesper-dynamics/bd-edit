# Vesper Edit · bd-edit

<img align="right" src="assets/repo-mark.svg" width="96" height="96" alt="Vesper Edit document mark">

A native GPUI text and source editor for Vesper Linux and the Baby Dragon
desktop. The shared `bd-editor` engine owns the document and undo history,
`bd-gui` supplies native editing and theme roles, `bd-search` handles navigation
and search, and `bd-git` reads local Git state. No AI dependency or background
service. Synweft remains the collaborative workspace.

```sh
cargo build --locked
./target/debug/bd-edit
./target/debug/bd-edit /absolute/project /absolute/project/src/main.rs
./target/debug/bd-edit --split /absolute/file1 /absolute/file2
```

- Document-first layout. The project explorer starts collapsed even when a
  project is supplied; toggle it with **Project** or Ctrl+B. Ctrl+P reveals
  Quick Open. Explicit project selection, virtual collapsible tree, tabs
  with dirty indicators, and two independent editor panes.
- Native document input, undo/redo, line numbers, monospaced source and
  lightweight line-based lexical highlight roles across the shared palettes.
  Switch explicitly between Code, Vim-style and Helix-style shared bindings.
- Ctrl+P (Quick Open), Ctrl+Shift+F (bounded project search), Ctrl+F (literal
  find), Ctrl+H (replace single/all in the buffer), Ctrl+S (Save), Ctrl+W
  (close a clean tab). Search results jump to the corresponding document.
- Read-only Git status and line markers: worktree changes use current disk
  coordinates; staged markers are shown when there are no unstaged edits.
  A dirty buffer hides disk-based gutter markers.
- Explicit Save checks observed identity and text immediately before atomic
  replacement. Existing linked/specially owned files, changed disk contents,
  symlinks, ACLs/xattrs and unsupported text are refused. Save copy creates a
  new path without overwriting; the original buffer stays open. New files are
  not created until Save. Dirty tabs block closing until saved or deliberately
  discarded. Pure LF and CRLF are preserved.

The folder scan lists names only, skips hidden/build folders and does not follow
directory links. Project content search is explicit, bounded, and local.
Ordinary edits and clipboard operations use the shared native field; there is
no autosave, network lookup, or persistent index. Input is bounded to 512 KiB
per document, 32 open tabs, 4,000 project entries and 200 search hits.
This is a development editor, not yet a full IDE, parser or LSP client.

## Desktop entry

`org.babydragon.edit.desktop` declares common text, configuration and source
MIME types. `babydragon-mimeapps.list` supplies Vesper-specific defaults in an
explicit stage or package, while retaining the user's existing choices.
`./scripts/install-desktop /absolute/new/staging-prefix debug` stages the binary,
entry, mark and defaults. It does not change host MIME associations.

## Verify

`./scripts/check` runs strict build, tests, documentation, actual headless
document interaction and desktop staging. `./scripts/visual-smoke` maps the
native editor in a fresh private nested Wayland session using built sibling
compositor and viewer binaries (no physical display or host bus), and captures
only its synthetic source file window.

[Architecture](docs/architecture.md) · [Handoff](HANDOFF.md) · [Roadmap](ROADMAP.md)
