# Vesper Edit

<img align="right" src="assets/icons/hicolor/256x256/apps/org.babydragon.edit.png" width="112" alt="Vesper Edit application icon">

**A native text and code editor that puts your document first.**

Open a file, edit immediately, or bring in a project only when you need it.
Vesper Edit combines straightforward editing, tabs, split views, fast local
search and Git hints without an AI service or automatic file writes.

Part of [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon) for Vesper
Linux. **Development preview** — usable for local text and source editing;
not a full IDE, parser or LSP client.

![Vesper Edit with a left hamburger and split Rust and Markdown documents](assets/screenshots/main.png)

*Real native editor captured in an isolated nested Wayland session using a synthetic sample project.*

## Quick start

Build with the pinned Rust compiler and Linux GPUI build/runtime dependencies.
Keep the required [Baby Dragon sibling checkouts](https://github.com/vesper-dynamics/baby-dragon#run-something)
side by side; from the integration repository use `./scripts/guide --deps bd-edit`
for the exact list. From this checkout:

```sh
cargo build --locked
./target/debug/bd-edit
./target/debug/bd-edit /absolute/project /absolute/project/src/main.rs
./target/debug/bd-edit --split /absolute/file1 /absolute/file2
```

## Features

- Unified header: Open, New, contextual Save, scrollable document tabs, project and find icons share the 42px titlebar. **More** opens an anchored menu without moving the document. Path entry, editing modes, split and project search appear only when requested.
- Document-first layout. The project explorer starts collapsed even when a
  project is supplied; toggle it with the project icon or Ctrl+B. Ctrl+P reveals
  Quick Open. Explicit project selection, virtual collapsible tree, tabs
  with dirty indicators, and two independent editor panes.
- Native document input, undo/redo, line numbers, monospaced source and
  lightweight line-based lexical highlight roles across the shared palettes.
  Switch explicitly between Code, Vim-style and Helix-style shared bindings.
- Ctrl+P (Quick Open), Ctrl+Shift+F (bounded project search), Ctrl+F (literal
  find), Ctrl+H (replace single/all in the buffer), Ctrl+S (Save), Ctrl+Shift+S (save a copy), Ctrl+O (open), Ctrl+N (new), Ctrl+W
  (close tab; unsaved changes require review). Esc dismisses contextual controls. Search results jump to the corresponding document.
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
The shared `bd-editor` engine owns the document and undo history, `bd-gui` provides native editing and theme roles, `bd-search` handles project search, and `bd-git` reads local Git state. [Synweft](https://github.com/vesper-dynamics/synweft) remains the collaborative workspace.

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

[Baby Dragon family mark](assets/repo-mark.svg)
