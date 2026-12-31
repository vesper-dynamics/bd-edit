# Working on bd-edit

Edit text and source files.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [docs/architecture.md](docs/architecture.md).

**Rules here**

- Keep source navigation, bounded disk I/O, lexical roles and Git reads separate from the GPUI host.
- Reuse bd-editor and bd-gui's DocumentField. No second editor, history, IME or modal engine.
- Every write is an explicit user action. Never save automatically, restore document paths, set
  MIME preferences, stage Git changes or overwrite externally edited files.
