# Working on bd-edit

Read docs/architecture.md and HANDOFF.md. Keep source navigation, bounded disk
I/O, lexical roles and Git read projections separate from the GPUI host.
Reuse bd-editor and bd-gui DocumentField; do not implement a second editor,
history, IME or modal engine. All writes require explicit user action; never
automatically save, restore document paths, set host MIME preferences, stage
Git changes or overwrite externally edited files. Use synthetic files and
private nested mount/net/PID/Wayland/DBus tests. Run scripts/check, inspect
changed code and update HANDOFF before publishing as system.
