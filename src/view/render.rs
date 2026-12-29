//! Native chrome, virtual tree, tab row and one or two shared document surfaces.
use super::{EditView, SearchMode};
use bd_editor::document::bindings::Keymap;
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, col, color, divider_h, divider_v,
    drag_spacer, icon_button, icon_view, keyboard_group, resize_grips, row, section_label,
    titlebar_shell,
};
use gpui::{Context, Div, Window, div, prelude::*, px};
use std::path::PathBuf;
fn available(ok: bool) -> ActionAvailability {
    if ok {
        ActionAvailability::Ready
    } else {
        ActionAvailability::Disabled
    }
}
impl EditView {
    fn chrome(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        let controls = w.window_controls();
        let maximized = w.is_maximized();
        titlebar_shell()
            .child(
                row()
                    .h_full()
                    .px_2()
                    .gap_2()
                    .child(icon_view(Icon::Review, 18., Role::Accent))
                    .child("Vesper · Edit")
                    .when(client, |d| {
                        d.on_mouse_down(gpui::MouseButton::Left, |e, w, _| {
                            if e.click_count == 2 {
                                w.zoom_window()
                            } else {
                                w.start_window_move()
                            }
                        })
                        .on_mouse_down(gpui::MouseButton::Right, |e, w, _| {
                            w.show_window_menu(e.position)
                        })
                    }),
            )
            .child(drag_spacer(client))
            .when(client, |d| {
                d.when(controls.minimize, |d| {
                    d.child(
                        icon_button("win-min", Icon::Minimize, "Minimize", false)
                            .on_click(|_, w, _| w.minimize_window()),
                    )
                })
                .when(controls.maximize, |d| {
                    d.child(
                        icon_button(
                            "win-max",
                            if maximized {
                                Icon::Restore
                            } else {
                                Icon::Maximize
                            },
                            "Maximize / restore",
                            false,
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                })
                .child(
                    icon_button("win-close", Icon::Close, "Close", false).on_click(cx.listener(
                        |v, _, w, cx| {
                            if v.can_close(cx) {
                                w.remove_window()
                            }
                        },
                    )),
                )
            })
    }
    fn toolbar(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let current = self.focused(w, cx).and_then(|id| self.tab(id));
        let dirty = current.is_some_and(|t| t.dirty);
        row()
            .gap_2()
            .py_1()
            .px_2()
            .flex_wrap()
            .child(action_button(
                "save",
                "Save",
                ButtonVariant::Primary,
                available(dirty && !self.busy),
                cx.listener(|v, _, w, cx| v.save(w, cx)),
            ))
            .child(action_button(
                "split",
                if self.split { "Unsplit" } else { "Split" },
                ButtonVariant::Secondary,
                available(self.tabs.len() > 1 || self.split),
                cx.listener(|v, _, _, cx| v.toggle_split(cx)),
            ))
            .child(action_button(
                "toggle-project",
                if self.project_visible {
                    "Hide project"
                } else {
                    "Project"
                },
                if self.project_visible {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                ActionAvailability::Ready,
                cx.listener(|v, _, w, cx| v.toggle_project(w, cx)),
            ))
            .child(action_button(
                "quick",
                "Quick Open",
                ButtonVariant::Ghost,
                ActionAvailability::Ready,
                cx.listener(|v, _, w, cx| v.show(SearchMode::Quick, w, cx)),
            ))
            .child(action_button(
                "project-search",
                "Project Search",
                ButtonVariant::Ghost,
                ActionAvailability::Ready,
                cx.listener(|v, _, w, cx| v.show(SearchMode::Project, w, cx)),
            ))
            .child(action_button(
                "find",
                "Find",
                ButtonVariant::Ghost,
                available(current.is_some()),
                cx.listener(|v, _, w, cx| v.show(SearchMode::Find, w, cx)),
            ))
            .child(action_button(
                "replace",
                "Replace",
                ButtonVariant::Ghost,
                available(current.is_some()),
                cx.listener(|v, _, w, cx| v.show(SearchMode::Replace, w, cx)),
            ))
            .child(div().flex_1())
            .children(
                [
                    (Keymap::Code, "Code"),
                    (Keymap::Vim, "Vim"),
                    (Keymap::Helix, "Helix"),
                ]
                .into_iter()
                .map(|(map, label)| {
                    action_button(
                        label,
                        label,
                        ButtonVariant::Ghost,
                        available(current.is_some()),
                        cx.listener(move |v, _, w, cx| v.change_map(map, w, cx)),
                    )
                }),
            )
            .child(action_button(
                "discard",
                if self.discard_pending.is_some() {
                    "Confirm Discard"
                } else {
                    "Discard tab"
                },
                ButtonVariant::Secondary,
                available(dirty && !self.busy),
                cx.listener(|v, _, w, cx| v.discard_tab(w, cx)),
            ))
            .when(self.discard_pending.is_some(), |d| {
                d.child(action_button(
                    "cancel-discard",
                    "Cancel",
                    ButtonVariant::Ghost,
                    ActionAvailability::Ready,
                    cx.listener(|v, _, _, cx| {
                        v.discard_pending = None;
                        cx.notify()
                    }),
                ))
            })
    }
    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let mut result = row().gap_1().py_1().px_2();
        for t in &self.tabs {
            let id = t.id;
            let label = format!(
                "{}{}",
                t.base
                    .path()
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy(),
                if t.dirty { " •" } else { "" }
            );
            result = result.child(
                div().id(("tab-scope", id)).flex_none().child(
                    row()
                        .gap_1()
                        .flex_none()
                        .child(action_button(
                            "tab",
                            label,
                            if Some(id) == self.target {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Secondary
                            },
                            ActionAvailability::Ready,
                            cx.listener(move |v, _, w, cx| v.focus_tab(id, w, cx)),
                        ))
                        .child(
                            icon_button("close-tab", Icon::Close, "Close tab", false)
                                .on_click(cx.listener(move |v, _, w, cx| v.close_tab(id, w, cx))),
                        ),
                ),
            );
        }
        div().child(div().id("tabs").w_full().overflow_x_scroll().child(result))
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let host = cx.entity();
        let list = bd_gui::interaction::virtual_list(
            "edit-tree",
            self.tree.len(),
            &self.scroll,
            move |i, _, cx| {
                let v = host.read(cx);
                let Some((c, e)) = v.catalog.as_ref().and_then(|c| {
                    v.tree
                        .get(i)
                        .and_then(|j| c.entries.get(*j))
                        .map(|e| (c, e))
                }) else {
                    return div().h(px(28.)).into_any_element();
                };
                let relative = e.path.clone();
                let directory = e.directory;
                let path = c.root.join(&relative);
                let label = if v.quick.read(cx).text().trim().is_empty() {
                    relative
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                } else {
                    relative.display().to_string()
                };
                let indent = if v.quick.read(cx).text().trim().is_empty() {
                    relative.components().count().saturating_sub(1).min(10) as f32 * 10.
                } else {
                    0.
                };
                let arrow = if directory {
                    if v.collapsed.contains(&relative) {
                        "▸"
                    } else {
                        "▾"
                    }
                } else {
                    "·"
                };
                let mark = v
                    .git_status
                    .get(relative.to_str().unwrap_or_default())
                    .cloned()
                    .unwrap_or_default();
                let selected = v
                    .target
                    .and_then(|id| v.tab(id))
                    .is_some_and(|t| t.base.path() == path);
                let target = host.clone();
                bd_gui::list_row(("tree", i), selected)
                    .aria_label(relative.display().to_string())
                    .flex()
                    .h(px(28.))
                    .w_full()
                    .gap_1()
                    .items_center()
                    .overflow_hidden()
                    .pl(px(8. + indent))
                    .child(div().text_color(color(Role::Muted)).child(arrow))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(label),
                    )
                    .child(div().text_color(color(Role::Changed)).child(mark))
                    .on_click(move |_, w, cx| {
                        target.update(cx, |v, cx| {
                            if directory {
                                if !v.collapsed.remove(&relative) {
                                    v.collapsed.insert(relative.clone());
                                }
                                v.update_tree(cx);
                                cx.notify();
                            } else {
                                v.open_file(path.clone(), false, w, cx);
                            }
                        })
                    })
                    .into_any_element()
            },
        );
        col()
            .h_full()
            .min_h(px(0.))
            .w(px(265.))
            .flex_none()
            .gap_2()
            .p_2()
            .bg(color(Role::Panel))
            .child(section_label("PROJECT"))
            .child(self.project_path.clone())
            .child(action_button(
                "browse-project",
                "Browse folder",
                ButtonVariant::Secondary,
                available(!self.busy && !self.picking),
                cx.listener(|v, _, w, cx| v.browse(true, w, cx)),
            ))
            .child(action_button(
                "open-project",
                "Open / refresh project",
                ButtonVariant::Secondary,
                available(!self.busy),
                cx.listener(|v, _, _, cx| {
                    v.open_project(PathBuf::from(v.project_path.read(cx).text().trim()), cx)
                }),
            ))
            .child(self.quick.clone())
            .child(div().flex_1().min_h(px(0.)).child(list))
            .child(
                div()
                    .text_size(bd_gui::TypeScale::sm())
                    .text_color(color(Role::Muted))
                    .child(self.git_label.clone()),
            )
    }
    fn search_bar(&self, cx: &mut Context<Self>) -> Div {
        let mut root = col().gap_2().p_2().bg(color(Role::Panel));
        match self.mode{
            SearchMode::Quick=>{root=root.child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("Ctrl+B Project · Ctrl+P Quick Open · Ctrl+Shift+F Project Search · Ctrl+F Find · Ctrl+S Save"))}
            SearchMode::Project=>{
                root=root.child(row().gap_2().child(div().flex_1().child(self.project_query.clone())).child(action_button("run-search","Search",ButtonVariant::Primary,available(self.catalog.is_some()),cx.listener(|v,_,_,cx|v.project_search(cx)))));
                let mut rows=col().gap_1();
                for (i,h) in self.hits.iter().enumerate(){let hit=h.clone();rows=rows.child(bd_gui::list_row(("hit",i),false).child(div().w(px(260.)).overflow_hidden().child(format!("{}:{}",h.path.display(),h.line))).child(div().flex_1().overflow_hidden().whitespace_nowrap().child(h.text.clone())).on_click(cx.listener(move|v,_,w,cx|v.open_hit(hit.clone(),w,cx))))}
                root=root.child(div().id("project-results").max_h(px(190.)).overflow_y_scroll().child(rows))
            }
            SearchMode::Find|SearchMode::Replace=>{
                root=root.child(row().gap_2().child(div().flex_1().child(self.find.clone()))
                    .child(action_button("prev","Previous",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.find_next(true,w,cx))))
                    .child(action_button("next","Next",ButtonVariant::Primary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.find_next(false,w,cx)))));
                if self.mode==SearchMode::Replace{
                    root=root.child(row().gap_2().child(div().flex_1().child(self.replacement.clone()))
                    .child(action_button("replace-one","Replace match",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.replace(false,w,cx))))
                    .child(action_button("replace-all","Replace all in buffer",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.replace(true,w,cx)))));
                }
            }
        }
        root
    }
    fn pane(&self, id: Option<u64>) -> Div {
        let Some(tab) = id.and_then(|id| self.tab(id)) else {
            return col()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .justify_center()
                .child(section_label("Vesper Edit"))
                .child("Open a file, or use Project to browse a folder.");
        };
        col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_size(bd_gui::TypeScale::sm())
                    .text_color(color(Role::Muted))
                    .overflow_hidden()
                    .child(tab.base.path().display().to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .child(tab.editor.clone()),
            )
    }
}
impl gpui::Render for EditView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let details = self
            .focused(w, cx)
            .and_then(|id| self.tab(id))
            .map(|t| {
                let f = t.editor.read(cx);
                let snap = f.snapshot();
                let (line, col) = snap.position(f.selection().head).unwrap_or((0, 0));
                format!(
                    "{} · Ln {}, Col {} · {} lines{}",
                    f.mode_label(),
                    line + 1,
                    col + 1,
                    snap.lines(),
                    if t.dirty { " · Unsaved" } else { "" }
                )
            })
            .unwrap_or_default();
        keyboard_group(div().relative())
            .size_full()
            .flex()
            .flex_col()
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .on_key_down(cx.listener(Self::key))
            .child(self.chrome(w, cx))
            .child(divider_h())
            .child(self.toolbar(w, cx))
            .child(divider_h())
            .child(
                row()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .child(div().flex_1().child(self.file_path.clone()))
                    .child(action_button(
                        "browse-files",
                        "Browse",
                        ButtonVariant::Secondary,
                        available(!self.busy && !self.picking),
                        cx.listener(|v, _, w, cx| v.browse(false, w, cx)),
                    ))
                    .child(action_button(
                        "save-copy",
                        "Save copy",
                        ButtonVariant::Secondary,
                        available(
                            self.active.is_some()
                                && !self.busy
                                && !self.file_path.read(cx).text().trim().is_empty(),
                        ),
                        cx.listener(|v, _, w, cx| v.save_copy(w, cx)),
                    ))
                    .child(action_button(
                        "open",
                        "Open file",
                        ButtonVariant::Secondary,
                        ActionAvailability::Ready,
                        cx.listener(|v, _, w, cx| {
                            v.open_file(
                                PathBuf::from(v.file_path.read(cx).text().trim()),
                                false,
                                w,
                                cx,
                            )
                        }),
                    ))
                    .child(action_button(
                        "new",
                        "New file",
                        ButtonVariant::Secondary,
                        ActionAvailability::Ready,
                        cx.listener(|v, _, w, cx| {
                            v.open_file(
                                PathBuf::from(v.file_path.read(cx).text().trim()),
                                true,
                                w,
                                cx,
                            )
                        }),
                    )),
            )
            .child(divider_h())
            .child(
                div()
                    .flex()
                    .items_stretch()
                    .flex_1()
                    .min_h(px(0.))
                    .when(self.project_visible, |d| {
                        d.child(self.sidebar(cx)).child(divider_v())
                    })
                    .child(
                        col()
                            .h_full()
                            .flex_1()
                            .min_w(px(0.))
                            .min_h(px(0.))
                            .child(self.tabs(cx))
                            .child(divider_h())
                            .child(self.search_bar(cx))
                            .child(
                                div()
                                    .flex()
                                    .items_stretch()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .child(self.pane(self.active))
                                    .when(self.split, |d| {
                                        d.child(divider_v()).child(self.pane(self.other))
                                    }),
                            ),
                    ),
            )
            .child(divider_h())
            .child(
                row()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .flex_1()
                            .text_size(bd_gui::TypeScale::sm())
                            .text_color(color(Role::Muted))
                            .child(self.status.clone()),
                    )
                    .child(
                        div()
                            .text_size(bd_gui::TypeScale::sm())
                            .text_color(color(Role::Accent))
                            .child(details),
                    ),
            )
            .children(resize_grips(w))
    }
}
