use super::{EditView, SearchMode};
use bd_edit::{find, project::Hit};
use bd_gui::{
    document::DocumentField,
    ui::{Context, Entity, Focusable, Window},
};
impl EditView {
    pub(super) fn show(&mut self, mode: SearchMode, w: &mut Window, cx: &mut Context<Self>) {
        self.target = self.focused(w, cx);
        self.header_menu.dismiss();
        self.file_action = None;
        self.mode = mode;
        // Show the project explorer only when requested, including Quick Open.
        if mode == SearchMode::Quick || (mode == SearchMode::Project && self.catalog.is_none()) {
            self.project_visible = true;
        }
        let field = match mode {
            SearchMode::Quick if self.catalog.is_none() => None,
            SearchMode::Project if self.catalog.is_none() => {
                self.status = "Open a project folder first.".into();
                None
            }
            SearchMode::Quick => Some(&self.quick),
            SearchMode::Project => Some(&self.project_query),
            SearchMode::Find | SearchMode::Replace => Some(&self.find),
        };
        if let Some(field) = field {
            w.focus(&field.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }
    pub(super) fn project_search(&mut self, cx: &mut Context<Self>) {
        let Some(catalog) = self.catalog.clone() else {
            self.status = "Open a project folder first.".into();
            cx.notify();
            return;
        };
        let query = self.project_query.read(cx).text().to_owned();
        self.search_generation += 1;
        let generation = self.search_generation;
        self.status = "Searching bounded project text…".into();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { catalog.search(&query) })
                .await;
            let _ = weak.update(cx, |v, cx| {
                if v.search_generation != generation {
                    return;
                }
                match result {
                    Ok((hits, capped)) => {
                        v.status = format!(
                            "{} line matches{}",
                            hits.len(),
                            if capped { " (bounded)" } else { "" }
                        );
                        v.hits = hits
                    }
                    Err(e) => {
                        v.hits.clear();
                        v.status = e.into()
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn open_hit(&mut self, hit: Hit, w: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.catalog.as_ref().map(|c| c.root.join(hit.path)) else {
            return;
        };
        self.open_file(path.clone(), false, w, cx);
        if let Some(t) = self
            .active
            .and_then(|id| self.tab(id))
            .filter(|t| t.base.path() == path)
        {
            let snap = t.editor.read(cx).snapshot();
            if let Some(offset) = snap.offset(hit.line.saturating_sub(1)) {
                let row = snap.line(hit.line.saturating_sub(1)).unwrap_or_default();
                let at = snap.snap(
                    offset + hit.column.min(row.len()),
                    bd_editor::buffer::Bias::Left,
                );
                t.editor.update(cx, |doc, cx| {
                    let _ = doc.select_range(snap.revision(), at..at, w, cx);
                });
            }
        }
    }
    fn current(&self, w: &Window, cx: &Context<Self>) -> Option<Entity<DocumentField>> {
        self.focused(w, cx)
            .and_then(|id| self.tab(id))
            .map(|t| t.editor.clone())
    }
    pub(super) fn find_next(&mut self, back: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.current(w, cx) else {
            return;
        };
        let field = editor.read(cx);
        let snap = field.snapshot();
        let selection = field.selection().range();
        let needle = self.find.read(cx).text().to_owned();
        let start = if back { selection.start } else { selection.end };
        let found = find::next(&snap, &needle, start, back).and_then(|r| {
            if r.is_some() {
                Ok(r)
            } else {
                find::next(&snap, &needle, if back { snap.bytes() } else { 0 }, back)
            }
        });
        match found {
            Ok(Some(range)) => {
                let result = editor.update(cx, |doc, cx| {
                    doc.select_range(snap.revision(), range, w, cx)
                });
                if result.is_ok() {
                    w.focus(&editor.read(cx).focus_handle(cx), cx);
                    self.status = "Match selected.".into()
                } else {
                    self.status = "Match became stale.".into()
                }
            }
            Ok(None) => self.status = "No match found.".into(),
            Err(e) => self.status = e.into(),
        }
        cx.notify();
    }
    pub(super) fn replace(&mut self, all: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.current(w, cx) else {
            return;
        };
        let field = editor.read(cx);
        let snap = field.snapshot();
        let selection = field.selection().range();
        let needle = self.find.read(cx).text().to_owned();
        let replacement = self.replacement.read(cx).text().to_owned();
        if needle.is_empty() {
            self.status = "Empty search is not a replacement.".into();
            cx.notify();
            return;
        }
        let result = if all {
            let Some(original) = snap.read(0..snap.bytes()) else {
                return;
            };
            let mut result = String::new();
            let mut from = 0;
            let mut count = 0;
            while let Ok(Some(hit)) = find::next(&snap, &needle, from, false) {
                result.push_str(&original[from..hit.start]);
                result.push_str(&replacement);
                from = hit.end;
                count += 1;
                if result.len() > bd_edit::files::LIMIT {
                    self.status = "Replacement exceeds document limit.".into();
                    cx.notify();
                    return;
                }
            }
            if count == 0 {
                self.status = "No matches to replace.".into();
                cx.notify();
                return;
            }
            result.push_str(&original[from..]);
            editor.update(cx, |doc, cx| {
                doc.replace_range(snap.revision(), 0..snap.bytes(), &result, w, cx)
            })
        } else {
            if snap.read(selection.clone()).as_deref() != Some(&needle) {
                self.find_next(false, w, cx);
                return;
            }
            editor.update(cx, |doc, cx| {
                doc.replace_range(snap.revision(), selection, &replacement, w, cx)
            })
        };
        self.status = if result.is_ok() {
            "Replacement applied to buffer. Save explicitly to write.".into()
        } else {
            "Replacement refused: document changed or text invalid.".into()
        };
        cx.notify();
    }
}
