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

## Everyday editing surface
Open, New, contextual Save, project/find icons and More are the normal
toolbar. Advanced actions and keymaps are in an anchored menu that
dismisses without moving the document; open/new/copy paths and active
search controls only appear when requested. No permanent instructions,
document-path rows or empty chrome. Close on an unsaved tab stages an
explicit exact-revision review. File writes remain in existing guarded
save paths. Shared rounded controls and quieter separators apply suite-wide;
the editor also requests transparent client window corners when floating.
Strict checks and private empty/single/split renders, actual More opening
and outside dismissal, native shortcuts and stale discard refusal cover
the change. No physical window or user document was touched.

Unified floating editor header: Open/New/Save, compact scrollable document
tabs, project/find and More share the same 42px draggable titlebar and
window controls. The document no longer loses separate toolbar/tab rows.
The More menu is aligned below its command, not the close button. The
actual isolated empty/single/split captures and independent More open/
dismiss test passed. Existing guarded close, save and input checks passed.

The secondary-action menu now uses the shared three-line Menu icon,
with a More actions tooltip and accessible label. Native render checks passed.
