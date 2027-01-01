//! Per-tab Markdown preview and source navigation, reusing the shared document field.
use super::{EditView, MarkdownView};
use bd_edit::markdown;
use bd_gui::ui::{Context, Focusable, Window, point, px};

impl EditView {
    pub(super) fn toggle_preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.focused(w, cx) else {
            return;
        };
        let Some(tab) = self.tab(id) else {
            return;
        };
        let next = match tab.markdown_view {
            MarkdownView::Edit => MarkdownView::Split,
            MarkdownView::Split => MarkdownView::Read,
            MarkdownView::Read => MarkdownView::Edit,
        };
        self.set_markdown_view(next, w, cx);
    }

    pub(super) fn set_markdown_view(
        &mut self,
        mode: MarkdownView,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.focused(w, cx) else {
            return;
        };
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        if !markdown::is_markdown(&tab.base.path().to_string_lossy()) {
            return;
        }
        tab.markdown_view = mode;
        tab.preview_anchor = None;
        if mode != MarkdownView::Edit {
            self.sync_preview_from_editor(id, cx);
        }
        self.restore_editor_focus(w, cx);
        cx.notify();
    }

    pub(super) fn sync_preview_from_editor(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.markdown_view != MarkdownView::Edit)
        else {
            return;
        };
        let field = tab.editor.read(cx);
        let snap = field.snapshot();
        let anchor = field.viewport_anchor();
        if tab.preview_anchor == Some((snap.revision(), anchor)) {
            return;
        }
        tab.preview_anchor = Some((snap.revision(), anchor));
        let Some(text) = snap.read(0..snap.bytes()) else {
            return;
        };
        let fraction = markdown::source_byte_to_preview_fraction(&markdown::parse(&text), anchor);
        let max = tab.preview_scroll.max_offset().y;
        tab.preview_scroll
            .set_offset(point(px(0.), -max * fraction));
    }

    pub(super) fn sync_editor_from_preview(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id && t.markdown_view != MarkdownView::Edit)
        else {
            return;
        };
        let max = f32::from(tab.preview_scroll.max_offset().y);
        if max <= 0. {
            return;
        }
        let fraction = (-f32::from(tab.preview_scroll.offset().y) / max).clamp(0., 1.);
        let snap = tab.editor.read(cx).snapshot();
        let Some(text) = snap.read(0..snap.bytes()) else {
            return;
        };
        let byte = markdown::preview_fraction_to_source_byte(&markdown::parse(&text), fraction);
        let at = snap.snap(byte, bd_editor::buffer::Bias::Left);
        let (line, _) = snap.position(at).unwrap_or((0, 0));
        tab.preview_anchor = Some((snap.revision(), snap.offset(line).unwrap_or(0)));
        tab.editor
            .update(cx, |doc, cx| doc.scroll_to_line(line, cx));
        cx.notify();
    }

    pub(super) fn jump_preview(
        &mut self,
        id: u64,
        byte: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id)
            && tab.markdown_view == MarkdownView::Read
        {
            tab.markdown_view = MarkdownView::Split;
        }
        let Some(tab) = self.tab(id) else {
            return;
        };
        let field = tab.editor.clone();
        let snap = field.read(cx).snapshot();
        let at = snap.snap(byte.min(snap.bytes()), bd_editor::buffer::Bias::Left);
        let _ = field.update(cx, |doc, cx| {
            doc.select_range(snap.revision(), at..at, w, cx)
        });
        w.focus(&field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }
}
