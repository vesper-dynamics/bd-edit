# Development checkpoint

Document-first follow-up: project explorer starts hidden, including on a
project launch. Project/Ctrl+B toggles it, and Ctrl+P reveals Quick Open.
Closing the pane restores editing focus without changing document state.
Headless shortcut and native visual checks cover the default layout.

The initial standalone editor uses shared GPUI DocumentField, bounded project
tree and search, multi-tab/split UI, exact source selection and replacement,
shared Code/Vim/Helix keymaps and theme-role code painting. The private
headless fixture opens two tabs/project, activates split and edits one
synthetic file without writing it. Five domain tests exercise pure CRLF and
external-edit refusal, linked/new file collision, UTF-8 search and real local
synthetic Git status/gutters. The actual native nested editor mapped and its
screenshot was inspected for readable tree, tabs, source syntax, line numbers
and monospaced code in two real side-by-side panes. Actual supervised session
GIO text-open launched the managed Edit window via its desktop entry; the
synthetic file stayed unchanged. All actual files read in tests are synthetic.

Private GIO queries confirmed defaults for text/plain and text/rust. Desktop MIME defaults scope to BabyDragon desktop and explicit staging,
not user MIME configuration. Physical keys, actual chooser selection,
multilingual composition, complete screen-reader navigation, large files,
full grammar, syntax state across lines and application save coordination
on native session logout require further testing or development.
