//! Host state, tabs and explicit effects. The actual editor is a shared DocumentField.
mod markdown;
mod preview;
mod render;
mod searching;
use bd_edit::{
    files::{FileBase, LIMIT},
    git,
    project::{Catalog, Hit},
    syntax,
};
use bd_editor::document::bindings::Keymap;
use bd_gui::{
    HeaderMenuIntent, SIDEBAR_RAIL_WIDTH, TextField,
    document::{CodePresentation, DocumentField},
    motion::MotionValue,
    ui::{
        AppContext, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Keystroke,
        PathPromptOptions, ScrollHandle, Subscription, UniformListScrollHandle, Window,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::Instant,
};

pub(super) const SIDEBAR_COLLAPSED_WIDTH: f32 = SIDEBAR_RAIL_WIDTH;
pub(super) const SIDEBAR_EXPANDED_WIDTH: f32 = 260.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MarkdownView {
    #[default]
    Edit,
    Split,
    Read,
}

struct Tab {
    id: u64,
    base: FileBase,
    editor: Entity<DocumentField>,
    dirty: bool,
    revision: u64,
    _focus: Subscription,
    markdown_view: MarkdownView,
    preview_scroll: ScrollHandle,
    preview_anchor: Option<(u64, usize)>,
}
impl Tab {
    fn is_dirty(&self, cx: &Context<EditView>) -> bool {
        let snap = self.editor.read(cx).snapshot();
        self.base.is_new() || snap.read(0..snap.bytes()).as_deref() != Some(self.base.text())
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchMode {
    Quick,
    Project,
    Find,
    Replace,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileAction {
    New,
    Copy(u64),
}

pub struct EditView {
    file_path: Entity<TextField>,
    quick: Entity<TextField>,
    project_query: Entity<TextField>,
    find: Entity<TextField>,
    replacement: Entity<TextField>,
    catalog: Option<Catalog>,
    tree: Vec<usize>,
    collapsed: BTreeSet<PathBuf>,
    project_visible: bool,
    sidebar_extent: MotionValue,
    header_menu: bd_gui::HeaderMenuState,
    focus: FocusHandle,
    file_action: Option<FileAction>,
    tabs: Vec<Tab>,
    next_id: u64,
    active: Option<u64>,
    target: Option<u64>,
    other: Option<u64>,
    split: bool,
    mode: SearchMode,
    hits: Vec<Hit>,
    git_label: String,
    git_status: BTreeMap<String, String>,
    status: String,
    busy: bool,
    picking: bool,
    search_generation: u64,
    smoke_done: bool,
    scroll: UniformListScrollHandle,
    discard_pending: Option<(u64, u64)>,
}
impl EditView {
    pub fn new(paths: Vec<PathBuf>, split: bool, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = |cx: &mut Context<Self>, name, placeholder, limit| {
            cx.new(|cx| TextField::try_new(name, placeholder, "", limit, cx).expect("valid field"))
        };
        let file_path = field(cx, "File path", "Path for file…", 4096);
        let quick = field(cx, "Quick Open", "Find files…", 1024);
        let project_query = field(cx, "Project Search", "Search project files…", 1024);
        let find = field(cx, "Find", "Find text…", 1024);
        let replacement = field(cx, "Replace", "Replacement…", 4096);
        cx.observe(&quick, |v, _, cx| {
            v.update_tree(cx);
            cx.notify()
        })
        .detach();
        for f in [&file_path, &find, &replacement] {
            cx.observe(f, |_, _, cx| cx.notify()).detach();
        }
        cx.observe(&project_query, |v, _, cx| {
            v.search_generation += 1;
            v.hits.clear();
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle();
        let mut v = Self {
            file_path,
            quick,
            project_query,
            find,
            replacement,
            catalog: None,
            tree: vec![],
            collapsed: BTreeSet::new(),
            project_visible: false,
            sidebar_extent: MotionValue::new(SIDEBAR_COLLAPSED_WIDTH, Instant::now()),
            header_menu: bd_gui::HeaderMenuState::default(),
            focus: focus.clone(),
            file_action: None,
            tabs: vec![],
            next_id: 1,
            active: None,
            target: None,
            other: None,
            split: false,
            mode: SearchMode::Quick,
            hits: vec![],
            git_label: "No project".into(),
            git_status: BTreeMap::new(),
            status: String::new(),
            busy: false,
            picking: false,
            search_generation: 0,
            smoke_done: false,
            scroll: Default::default(),
            discard_pending: None,
        };
        for p in paths {
            if p.is_dir() {
                if v.catalog.is_none() {
                    v.open_project(p, cx)
                }
            } else {
                v.open_file(p, false, w, cx);
            }
        }
        if split {
            v.toggle_split(cx);
        }
        if v.tabs.is_empty() {
            w.focus(&focus, cx);
        }
        v
    }
    fn tab(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }
    fn focused(&self, w: &Window, cx: &Context<Self>) -> Option<u64> {
        for id in [self.active, self.other].into_iter().flatten() {
            if self
                .tab(id)
                .is_some_and(|t| t.editor.read(cx).focus_handle(cx).is_focused(w))
            {
                return Some(id);
            }
        }
        self.target
            .filter(|id| Some(*id) == self.active || (self.split && Some(*id) == self.other))
            .or(self.active)
    }
    fn focus_tab(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        if !(self.split && self.other == Some(id)) {
            self.active = Some(id);
        }
        self.target = Some(id);
        self.discard_pending = None;
        self.header_menu.dismiss();
        self.file_action = None;
        if let Some(t) = self.tab(id) {
            w.focus(&t.editor.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }
    fn open_file(&mut self, path: PathBuf, new: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() >= 32 {
            self.status = "At most 32 open tabs. Close a clean tab first.".into();
            cx.notify();
            return;
        }
        match FileBase::open(&path, new) {
            Err(e) => self.status = format!("Open refused: {e}"),
            Ok(base) => {
                if let Some(id) = self
                    .tabs
                    .iter()
                    .find(|t| t.base.path() == base.path())
                    .map(|t| t.id)
                {
                    self.focus_tab(id, w, cx);
                    return;
                }
                let id = self.next_id;
                self.next_id += 1;
                let source = base
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| {
                        matches!(
                            e,
                            "rs" | "c"
                                | "cc"
                                | "cpp"
                                | "h"
                                | "hpp"
                                | "py"
                                | "js"
                                | "ts"
                                | "jsx"
                                | "tsx"
                                | "sh"
                                | "bash"
                                | "go"
                                | "java"
                                | "toml"
                                | "json"
                                | "yaml"
                                | "yml"
                                | "ini"
                        )
                    });
                let label = base
                    .path()
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let markers = self
                    .catalog
                    .as_ref()
                    .filter(|_| !new)
                    .map_or_else(BTreeMap::new, |c| git::markers(&c.root, base.path()));
                let editor = cx.new(|cx| {
                    let mut field = DocumentField::try_new(label, base.text(), LIMIT, cx)
                        .expect("validated text");
                    field.set_code_presentation(
                        CodePresentation {
                            line_numbers: true,
                            syntax: if bd_edit::markdown::is_markdown(
                                &base.path().to_string_lossy(),
                            ) {
                                Some(bd_edit::markdown::highlights as bd_gui::document::SyntaxLine)
                            } else {
                                source.then_some(syntax::source as bd_gui::document::SyntaxLine)
                            },
                            markers,
                        },
                        cx,
                    );
                    field
                });
                cx.observe(&editor, move |v, f, cx| {
                    if let Some(tab) = v.tabs.iter_mut().find(|t| t.id == id) {
                        let snapshot = f.read(cx).snapshot();
                        if snapshot.revision() != tab.revision {
                            tab.revision = snapshot.revision();
                            tab.dirty = tab.base.is_new()
                                || snapshot.read(0..snapshot.bytes()).as_deref()
                                    != Some(tab.base.text());
                            if tab.dirty {
                                f.update(cx, |doc, cx| doc.set_gutter_markers(BTreeMap::new(), cx));
                            }
                        }
                        v.sync_preview_from_editor(id, cx);
                        cx.notify();
                    }
                })
                .detach();
                let handle = editor.read(cx).focus_handle(cx);
                let focus = cx.on_focus(&handle, w, move |v, _, cx| {
                    v.target = Some(id);
                    cx.notify();
                });
                self.tabs.push(Tab {
                    _focus: focus,
                    markdown_view: MarkdownView::Edit,
                    preview_scroll: ScrollHandle::new(),
                    preview_anchor: None,
                    id,
                    dirty: new,
                    revision: 0,
                    base,
                    editor,
                });
                self.focus_tab(id, w, cx);
                self.status = if new {
                    "Save creates your new file.".into()
                } else {
                    String::new()
                };
            }
        }
        cx.notify();
    }
    fn open_project(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.search_generation += 1;
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let catalog = Catalog::scan(&path)?;
                    let (label, status) = git::status(&catalog.root);
                    Ok::<_, std::io::Error>((catalog, label, status))
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.busy = false;
                v.hits.clear();
                v.collapsed.clear();
                match result {
                    Ok((catalog, label, status)) => {
                        v.catalog = Some(catalog);
                        v.git_label = label;
                        v.git_status = status;
                        v.update_tree(cx);
                        v.refresh_markers(cx);
                    }
                    Err(e) => v.status = format!("Project unavailable: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn refresh_markers(&self, cx: &mut Context<Self>) {
        let Some(root) = self.catalog.as_ref().map(|c| c.root.clone()) else {
            return;
        };
        let bases = self
            .tabs
            .iter()
            .filter(|t| !t.is_dirty(cx))
            .map(|t| (t.id, t.base.clone()))
            .collect::<Vec<_>>();
        cx.spawn(async move |weak, cx| {
            let root_for_work = root.clone();
            let results = cx
                .background_executor()
                .spawn(async move {
                    bases
                        .into_iter()
                        .filter_map(|(id, base)| {
                            if FileBase::open(base.path(), false).ok().as_ref() != Some(&base) {
                                return None;
                            }
                            let marks = git::markers(&root_for_work, base.path());
                            (FileBase::open(base.path(), false).ok().as_ref() == Some(&base))
                                .then_some((id, base, marks))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                if v.catalog.as_ref().map(|c| &c.root) != Some(&root) {
                    return;
                }
                for (id, base, marks) in results {
                    if let Some(t) = v.tab(id).filter(|t| t.base == base && !t.is_dirty(cx)) {
                        t.editor
                            .update(cx, |doc, cx| doc.set_gutter_markers(marks, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn browse(&mut self, folders: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.picking {
            return;
        }
        self.header_menu.dismiss();
        self.file_action = None;
        self.picking = true;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: !folders,
            prompt: Some(
                if folders {
                    "Select project folder"
                } else {
                    "Open text files"
                }
                .into(),
            ),
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = picker.await;
            let _ = weak.update_in(cx, |v, w, cx| {
                v.picking = false;
                if let Ok(Ok(Some(paths))) = result {
                    for path in paths.into_iter().take(16) {
                        if folders {
                            v.open_project(path, cx);
                            break;
                        } else {
                            v.open_file(path, false, w, cx)
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn begin_file_action(&mut self, action: FileAction, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.picking {
            return;
        }
        self.target = self.focused(w, cx);
        self.header_menu.dismiss();
        self.file_action = Some(action);
        self.file_path.update(cx, |f, cx| {
            let _ = f.set_text(String::new(), cx);
        });
        w.focus(&self.file_path.read(cx).focus_handle(cx), cx);
        cx.notify();
    }
    fn restore_editor_focus(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self
            .focused(w, cx)
            .and_then(|id| self.tab(id))
            .filter(|t| t.markdown_view != MarkdownView::Read)
        {
            w.focus(&t.editor.read(cx).focus_handle(cx), cx);
        } else {
            w.focus(&self.focus, cx);
        }
    }
    fn confirm_file_action(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.file_path.read(cx).text().trim().is_empty() {
            return;
        }
        let path = PathBuf::from(self.file_path.read(cx).text().trim());
        match self.file_action {
            Some(FileAction::New) => self.open_file(path, true, w, cx),
            Some(FileAction::Copy(id)) => self.save_copy(id, cx),
            None => {}
        }
    }
    fn cancel_file_action(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.file_action = None;
        self.restore_editor_focus(w, cx);
        cx.notify();
    }
    fn save_copy(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(tab) = self.tab(id) else {
            return;
        };
        let path = PathBuf::from(self.file_path.read(cx).text().trim());
        let target = match tab.base.copy_target(&path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Save copy refused: {e}");
                cx.notify();
                return;
            }
        };
        if self.tabs.iter().any(|t| t.base.path() == target.path()) {
            self.status = "Pick a different new path, not an open tab.".into();
            cx.notify();
            return;
        }
        let snapshot = tab.editor.read(cx).snapshot();
        let Some(text) = snapshot.read(0..snapshot.bytes()) else {
            return;
        };
        self.file_action = None;
        self.busy = true;
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { target.save(&text) })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.busy = false;
                v.status = match result {
                    Ok(saved) => format!(
                        "Saved copy to {}. Original buffer stays open unchanged.",
                        saved.path().display()
                    ),
                    Err(e) => format!("Save copy refused: {e}"),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn update_tree(&mut self, cx: &Context<Self>) {
        let query = self.quick.read(cx).text();
        self.tree = self
            .catalog
            .as_ref()
            .and_then(|c| c.quick(query).ok())
            .unwrap_or_default();
        if query.trim().is_empty()
            && let Some(c) = &self.catalog
        {
            self.tree.retain(|i| {
                !self
                    .collapsed
                    .iter()
                    .any(|p| c.entries[*i].path != *p && c.entries[*i].path.starts_with(p))
            });
        }
    }
    fn close_tab(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.tab(id).is_some_and(|t| t.is_dirty(cx)) {
            self.focus_tab(id, w, cx);
            self.stage_discard(id, cx);
            return;
        }
        self.remove_tab(id, w, cx);
    }
    fn remove_tab(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        self.tabs.retain(|t| t.id != id);
        if self.target == Some(id) {
            self.target = None;
        }
        if self.active == Some(id) {
            self.active = self.tabs.last().map(|t| t.id)
        }
        if self.other == Some(id) || self.other == self.active {
            self.other = None;
            self.split = false;
        }
        if let Some(id) = self.active {
            self.focus_tab(id, w, cx)
        }
        cx.notify();
    }
    pub fn can_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.busy || self.tabs.iter().any(|t| t.is_dirty(cx)) {
            self.status="Unsaved tabs or operation in progress. Save each tab or deliberately discard it first.".into();
            cx.notify();
            false
        } else {
            true
        }
    }
    fn stage_discard(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(tab) = self.tab(id) else {
            return;
        };
        if !tab.is_dirty(cx) {
            return;
        }
        self.discard_pending = Some((id, tab.editor.read(cx).snapshot().revision()));
        self.header_menu.dismiss();
        self.status.clear();
        cx.notify();
    }
    fn confirm_discard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some((id, revision)) = self.discard_pending.take() else {
            return;
        };
        if self
            .tab(id)
            .is_some_and(|t| t.editor.read(cx).snapshot().revision() == revision)
        {
            self.remove_tab(id, w, cx);
        } else {
            self.status = "Edits changed. Review the discard again.".into();
            cx.notify();
        }
    }
    fn save(&mut self, w: &Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(id) = self.focused(w, cx) else {
            return;
        };
        let Some(tab) = self.tab(id) else { return };
        if !tab.is_dirty(cx) {
            return;
        }
        let base = tab.base.clone();
        let snapshot = tab.editor.read(cx).snapshot();
        let Some(text) = snapshot.read(0..snapshot.bytes()) else {
            return;
        };
        let project = self.catalog.as_ref().map(|c| c.root.clone());
        self.busy = true;
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let saved = base.save(&text)?;
                    let markers = project
                        .as_ref()
                        .map_or_else(BTreeMap::new, |root| git::markers(root, saved.path()));
                    let status = project.as_ref().map(|root| git::status(root));
                    Ok::<_, std::io::Error>((saved, markers, status))
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.busy = false;
                match result {
                    Ok((saved, markers, status)) => {
                        if let Some(tab) = v.tabs.iter_mut().find(|t| t.id == id) {
                            tab.base = saved;
                            let snap = tab.editor.read(cx).snapshot();
                            tab.dirty =
                                snap.read(0..snap.bytes()).as_deref() != Some(tab.base.text());
                            if !tab.dirty {
                                tab.editor
                                    .update(cx, |doc, cx| doc.set_gutter_markers(markers, cx))
                            }
                        }
                        if let Some((label, status)) = status {
                            v.git_label = label;
                            v.git_status = status
                        }
                        v.status = "Saved".into();
                    }
                    Err(e) => v.status = format!("Save refused: {e}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn toggle_split(&mut self, cx: &mut Context<Self>) {
        if self.split {
            self.split = false;
            self.other = None;
            self.target = self.active;
        } else if let Some(id) = self
            .tabs
            .iter()
            .find(|t| Some(t.id) != self.active)
            .map(|t| t.id)
        {
            self.split = true;
            self.other = Some(id)
        } else {
            self.status = "Open a second tab to split the editor.".into()
        }
        cx.notify();
    }
    fn apply_menu(&mut self, intent: HeaderMenuIntent, w: &mut Window, cx: &mut Context<Self>) {
        let collapsed = self.header_menu.apply(intent);
        if collapsed {
            self.restore_editor_focus(w, cx);
        }
        cx.notify();
    }
    fn toggle_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.project_visible = !self.project_visible;
        // Don't lose document focus or selection when the explorer disappears.
        // A search field removed from the view must not retain keyboard focus.
        if !self.project_visible {
            if let Some(tab) = self.focused(w, cx).and_then(|id| self.tab(id)) {
                w.focus(&tab.editor.read(cx).focus_handle(cx), cx);
            } else {
                w.blur(cx);
            }
        } else if self.active.is_none() && self.catalog.is_some() {
            w.focus(&self.quick.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }
    fn change_map(&mut self, map: Keymap, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.focused(w, cx).and_then(|id| self.tab(id)) {
            t.editor.update(cx, |doc, cx| doc.set_keymap(map, w, cx));
        }
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if event.prefer_character_input {
            return;
        }
        if key.modifiers.control && !key.modifiers.alt {
            match (key.key.as_str(), key.modifiers.shift) {
                ("o", false) => self.browse(false, w, cx),
                ("n", false) => self.begin_file_action(FileAction::New, w, cx),
                ("s", true) => {
                    if let Some(id) = self.focused(w, cx) {
                        self.begin_file_action(FileAction::Copy(id), w, cx)
                    }
                }
                ("b", false) => self.toggle_project(w, cx),
                ("m", true) => self.toggle_preview(w, cx),
                ("p", false) => self.show(SearchMode::Quick, w, cx),
                ("f", true) => self.show(SearchMode::Project, w, cx),
                ("f", false) => self.show(SearchMode::Find, w, cx),
                ("h", false) => self.show(SearchMode::Replace, w, cx),
                ("s", false) => self.save(w, cx),
                ("w", false) => {
                    if let Some(id) = self.focused(w, cx) {
                        self.close_tab(id, w, cx)
                    }
                }
                _ => return,
            }
        } else if key.key == "escape"
            && (self.header_menu.is_expanded()
                || self.file_action.is_some()
                || self.mode != SearchMode::Quick
                || self.discard_pending.is_some())
        {
            if self.header_menu.is_expanded() {
                self.header_menu.dismiss();
            } else if self.file_action.is_some() {
                self.file_action = None;
            } else if self.discard_pending.is_some() {
                self.discard_pending = None;
            } else {
                self.mode = SearchMode::Quick;
            }
            self.restore_editor_focus(w, cx);
            cx.notify();
        } else if key.key == "enter" {
            if self.file_action.is_some() && self.file_path.read(cx).focus_handle(cx).is_focused(w)
            {
                self.confirm_file_action(w, cx);
            } else if self.quick.read(cx).focus_handle(cx).is_focused(w) {
                if let Some(path) = self.catalog.as_ref().and_then(|c| {
                    self.tree
                        .iter()
                        .find(|i| !c.entries[**i].directory)
                        .map(|i| c.root.join(&c.entries[*i].path))
                }) {
                    self.open_file(path, false, w, cx);
                }
            } else if self.project_query.read(cx).focus_handle(cx).is_focused(w) {
                self.project_search(cx)
            } else if self.find.read(cx).focus_handle(cx).is_focused(w) {
                self.find_next(false, w, cx)
            } else {
                return;
            }
        } else {
            return;
        }
        w.prevent_default();
        cx.stop_propagation();
    }
    pub fn smoke(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.smoke_done {
            return true;
        }
        if self.busy || self.catalog.is_none() || self.tabs.len() < 2 || self.tree.is_empty() {
            return false;
        }
        // A project passed on the command line must not open the explorer.
        assert!(
            !self.project_visible,
            "project explorer must start collapsed"
        );
        let shortcut = |key| KeyDownEvent {
            keystroke: Keystroke::parse(key).expect("valid fixture shortcut"),
            is_held: false,
            prefer_character_input: false,
        };
        assert!(
            !self.header_menu.is_expanded()
                && self.file_action.is_none()
                && self.mode == SearchMode::Quick
        );
        self.key(&shortcut("ctrl-n"), w, cx);
        assert_eq!(self.file_action, Some(FileAction::New));
        self.key(&shortcut("escape"), w, cx);
        assert!(self.file_action.is_none());
        self.key(&shortcut("ctrl-f"), w, cx);
        assert!(self.mode == SearchMode::Find);
        self.key(&shortcut("escape"), w, cx);
        assert!(self.mode == SearchMode::Quick);
        self.key(&shortcut("ctrl-b"), w, cx);
        assert!(self.project_visible);
        self.key(&shortcut("ctrl-b"), w, cx);
        assert!(!self.project_visible);
        self.key(&shortcut("ctrl-p"), w, cx);
        assert!(self.project_visible, "Quick Open must reveal its field");
        self.key(&shortcut("ctrl-b"), w, cx);
        assert!(!self.project_visible);
        if !self.split {
            self.toggle_split(cx);
        }
        if self.other == self.active || self.other.is_none() {
            return false;
        }
        let Some(id) = self.active else { return false };
        let Some(tab) = self.tab(id) else {
            return false;
        };
        let editor = tab.editor.clone();
        let snap = editor.read(cx).snapshot();
        let Some(range) = bd_edit::find::next(&snap, "fixture", 0, false)
            .ok()
            .flatten()
        else {
            return false;
        };
        let path = tab.base.path().to_path_buf();
        let before = std::fs::read(&path).ok();
        let result = editor.update(cx, |doc, cx| {
            doc.replace_range(snap.revision(), range, "edited", w, cx)
        });
        if result.is_err() {
            return false;
        }
        let after = editor.read(cx).snapshot();
        self.smoke_done = after
            .read(0..after.bytes())
            .is_some_and(|s| s.contains("edited"))
            && std::fs::read(&path).ok() == before;
        self.smoke_done = self.smoke_done && !self.can_close(cx);
        // Closing a dirty tab now exposes a review, bound to the exact tab
        // and revision rather than a permanent destructive toolbar button.
        self.close_tab(id, w, cx);
        assert_eq!(self.discard_pending.map(|p| p.0), Some(id));
        let changed = editor.read(cx).snapshot();
        assert!(
            editor
                .update(cx, |doc, cx| doc.replace_range(
                    changed.revision(),
                    0..0,
                    " ",
                    w,
                    cx
                ))
                .is_ok()
        );
        self.confirm_discard(w, cx);
        assert!(
            self.tab(id).is_some(),
            "a stale review must keep the edited tab"
        );
        assert_eq!(std::fs::read(&path).ok(), before);
        self.smoke_done
    }
}
