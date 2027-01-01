//! Native chrome, virtual tree, tab row and one or two shared document surfaces.
use super::{EditView, FileAction, SearchMode};
use bd_editor::document::bindings::Keymap;
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, col, color, divider_h, divider_v,
    drag_spacer, header_menu_dropdown, header_menu_group_button, icon_button, icon_view,
    keyboard_group, resize_grips, row, section_label, titlebar_shell,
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
        let wide = w.viewport_size().width >= px(770.);
        // Bound the tab strip to its useful intrinsic width so unused
        // header space remains draggable rather than a giant empty widget.
        let tab_width: f32 = self
            .tabs
            .iter()
            .map(|tab| {
                let chars = tab
                    .base
                    .path()
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .chars()
                    .count()
                    .min(24);
                62. + chars as f32 * 7.5
            })
            .sum();
        let room = (f32::from(w.viewport_size().width) - 450.).max(30.);
        let menu_expanded = self.header_menu.is_expanded();
        titlebar_shell()
            .when(client && !w.is_maximized() && !w.is_fullscreen(), |d| {
                d.rounded_t_xl()
            })
            .child(
                icon_button("more", Icon::Menu, "Menu", menu_expanded).on_click(cx.listener(
                    |v, _, w, cx| {
                        v.header_menu.toggle();
                        if !v.header_menu.is_expanded() {
                            v.restore_editor_focus(w, cx);
                        }
                        cx.notify()
                    },
                )),
            )
            .child(
                icon_button(
                    "toggle-project",
                    Icon::PanelLeft,
                    "Project · Ctrl+B",
                    self.project_visible,
                )
                .on_click(cx.listener(|v, _, w, cx| v.toggle_project(w, cx))),
            )
            .when(menu_expanded, |d| d.child(self.header_menu_bar(cx)))
            .when(!menu_expanded, |d| {
                d.child(
                    row()
                        .h_full()
                        .px_1()
                        .gap_1()
                        .flex_none()
                        .child(icon_view(Icon::Review, 18., Role::Accent))
                        .when(wide && self.tabs.is_empty(), |d| d.child("Vesper · Edit"))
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
                .child(self.file_actions(w, cx))
            })
            .child(self.view_actions(w, cx))
            .when(!self.tabs.is_empty(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .min_w(px(0.))
                        .w(px(tab_width.min(room)))
                        .child(self.tabs(cx)),
                )
            })
            .child(drag_spacer(client).min_w(px(64.)))
            .when(client, |d| {
                d.child(bd_gui::header_window_buttons(
                    w,
                    cx.listener(|v, _, w, cx| {
                        if v.can_close(cx) {
                            w.remove_window()
                        }
                    }),
                ))
            })
    }
    fn file_actions(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let current = self.focused(w, cx).and_then(|id| self.tab(id));
        let dirty = current.is_some_and(|t| t.dirty);
        row()
            .gap_1()
            .flex_none()
            .child(action_button(
                "browse-files",
                "Open",
                ButtonVariant::Ghost,
                available(!self.busy && !self.picking),
                cx.listener(|v, _, w, cx| v.browse(false, w, cx)),
            ))
            .child(action_button(
                "new",
                "New",
                ButtonVariant::Ghost,
                available(!self.busy && !self.picking),
                cx.listener(|v, _, w, cx| v.begin_file_action(FileAction::New, w, cx)),
            ))
            .when(current.is_some(), |d| {
                d.child(action_button(
                    "save",
                    "Save",
                    if dirty {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    },
                    available(dirty && !self.busy),
                    cx.listener(|v, _, w, cx| v.save(w, cx)),
                ))
            })
    }
    fn view_actions(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let current = self.focused(w, cx).and_then(|id| self.tab(id));
        row()
            .gap_1()
            .flex_none()
            .when(
                current.is_some_and(|t| {
                    bd_edit::markdown::is_markdown(&t.base.path().to_string_lossy())
                }),
                |d| {
                    d.child(
                        icon_button(
                            "markdown-preview-toggle",
                            Icon::Preview,
                            "Markdown preview · Ctrl+Shift+M",
                            current.is_some_and(|t| t.preview),
                        )
                        .on_click(cx.listener(|v, _, w, cx| v.toggle_preview(w, cx))),
                    )
                },
            )
            .when(current.is_some(), |d| {
                d.child(
                    icon_button(
                        "find",
                        Icon::Search,
                        "Find · Ctrl+F",
                        matches!(self.mode, SearchMode::Find | SearchMode::Replace),
                    )
                    .on_click(cx.listener(|v, _, w, cx| v.show(SearchMode::Find, w, cx))),
                )
            })
    }
    fn header_menu_bar(&self, cx: &mut Context<Self>) -> Div {
        let active = self.header_menu.active_group;
        let mut bar = row().flex_none().gap_1().items_center().px_1();
        for (index, label) in ["File", "Edit", "View"].into_iter().enumerate() {
            bar = bar.child(
                header_menu_group_button(("edit-menu-group", index), label, active == Some(index))
                    .on_hover(cx.listener(move |v, hovered: &bool, _, cx| {
                        if *hovered {
                            v.header_menu.hover_group(index);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.header_menu.toggle_group(index);
                        cx.notify();
                    })),
            );
        }
        bar
    }
    fn more(&self, group: usize, w: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.focused(w, cx);
        let dirty = current.and_then(|id| self.tab(id)).is_some_and(|t| t.dirty);
        let left_offset = match group {
            0 => px(78.),
            1 => px(122.),
            _ => px(168.),
        };
        let mut menu = header_menu_dropdown()
            .id("more-menu")
            .absolute()
            .left(left_offset)
            .top(px(bd_gui::HEADER_HEIGHT + 2.))
            .w(px(235.))
            .max_h((w.viewport_size().height - px(92.)).max(px(100.)))
            .overflow_y_scroll()
            .occlude();

        match group {
            // File
            0 => {
                menu = menu
                    .child(action_button(
                        "menu-open-file",
                        "Open…",
                        ButtonVariant::Ghost,
                        available(!self.busy && !self.picking),
                        cx.listener(|v, _, w, cx| {
                            v.header_menu.dismiss();
                            v.browse(false, w, cx);
                        }),
                    ))
                    .child(action_button(
                        "open-path",
                        "Open path…",
                        ButtonVariant::Ghost,
                        available(!self.busy),
                        cx.listener(|v, _, w, cx| v.begin_file_action(FileAction::OpenPath, w, cx)),
                    ))
                    .child(action_button(
                        "menu-new-file",
                        "New…",
                        ButtonVariant::Ghost,
                        available(!self.busy && !self.picking),
                        cx.listener(|v, _, w, cx| v.begin_file_action(FileAction::New, w, cx)),
                    ));
                if let Some(id) = current {
                    menu = menu
                        .child(divider_h())
                        .child(action_button(
                            "menu-save",
                            "Save",
                            ButtonVariant::Ghost,
                            available(dirty && !self.busy),
                            cx.listener(|v, _, w, cx| {
                                v.header_menu.dismiss();
                                v.save(w, cx);
                            }),
                        ))
                        .child(action_button(
                            "save-copy",
                            "Save copy…",
                            ButtonVariant::Ghost,
                            available(!self.busy),
                            cx.listener(move |v, _, w, cx| {
                                v.begin_file_action(FileAction::Copy(id), w, cx)
                            }),
                        ))
                        .when(dirty, |d| {
                            d.child(action_button(
                                "discard",
                                "Discard tab…",
                                ButtonVariant::Ghost,
                                available(!self.busy),
                                cx.listener(move |v, _, _, cx| v.stage_discard(id, cx)),
                            ))
                        });
                }
            }
            // Edit
            1 => {
                menu = menu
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
                        "replace",
                        "Replace",
                        ButtonVariant::Ghost,
                        available(current.is_some()),
                        cx.listener(|v, _, w, cx| v.show(SearchMode::Replace, w, cx)),
                    ))
                    .when(current.is_some(), |d| {
                        d.child(divider_h()).child(
                            col()
                                .px_1()
                                .gap_1()
                                .child(section_label("Editing mode"))
                                .child(
                                    row().gap_1().children(
                                        [
                                            (Keymap::Code, "Code"),
                                            (Keymap::Vim, "Vim"),
                                            (Keymap::Helix, "Helix"),
                                        ]
                                        .into_iter()
                                        .map(
                                            |(map, label)| {
                                                action_button(
                                                    label,
                                                    label,
                                                    ButtonVariant::Ghost,
                                                    ActionAvailability::Ready,
                                                    cx.listener(move |v, _, w, cx| {
                                                        v.change_map(map, w, cx);
                                                        v.header_menu.dismiss();
                                                        cx.notify()
                                                    }),
                                                )
                                            },
                                        ),
                                    ),
                                ),
                        )
                    });
            }
            // View
            _ => {
                menu = menu
                    .child(action_button(
                        "menu-toggle-project",
                        if self.project_visible {
                            "Hide project sidebar"
                        } else {
                            "Show project sidebar"
                        },
                        ButtonVariant::Ghost,
                        ActionAvailability::Ready,
                        cx.listener(|v, _, w, cx| {
                            v.header_menu.dismiss();
                            v.toggle_project(w, cx);
                        }),
                    ))
                    .child(action_button(
                        "split",
                        if self.split {
                            "Merge panes"
                        } else {
                            "Split panes"
                        },
                        ButtonVariant::Ghost,
                        available(self.tabs.len() > 1 || self.split),
                        cx.listener(|v, _, w, cx| {
                            v.toggle_split(cx);
                            v.header_menu.dismiss();
                            v.restore_editor_focus(w, cx);
                            cx.notify()
                        }),
                    ));
            }
        }
        menu
    }
    fn file_sheet(&self, cx: &mut Context<Self>) -> Div {
        let label = match self.file_action {
            Some(FileAction::New) => "Create new file",
            Some(FileAction::Copy(_)) => "Save copy",
            _ => "Open file",
        };
        row()
            .gap_2()
            .px_3()
            .py_2()
            .bg(color(Role::Panel))
            .child(div().flex_1().child(self.file_path.clone()))
            .child(action_button(
                "confirm-path",
                label,
                ButtonVariant::Primary,
                available(!self.busy && !self.file_path.read(cx).text().trim().is_empty()),
                cx.listener(|v, _, w, cx| v.confirm_file_action(w, cx)),
            ))
            .child(action_button(
                "cancel-path",
                "Cancel",
                ButtonVariant::Ghost,
                ActionAvailability::Ready,
                cx.listener(|v, _, w, cx| v.cancel_file_action(w, cx)),
            ))
    }
    fn discard_review(&self, cx: &mut Context<Self>) -> Div {
        let name = self
            .discard_pending
            .and_then(|(id, _)| self.tab(id))
            .and_then(|t| t.base.path().file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        row()
            .gap_2()
            .px_3()
            .py_2()
            .bg(color(Role::Panel))
            .child(
                div()
                    .flex_1()
                    .child(format!("Discard unsaved changes to {name}?")),
            )
            .child(action_button(
                "confirm-discard",
                "Discard changes",
                ButtonVariant::Danger,
                available(!self.busy),
                cx.listener(|v, _, w, cx| v.confirm_discard(w, cx)),
            ))
            .child(action_button(
                "cancel-discard",
                "Keep editing",
                ButtonVariant::Secondary,
                ActionAvailability::Ready,
                cx.listener(|v, _, _, cx| {
                    v.discard_pending = None;
                    cx.notify()
                }),
            ))
    }
    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let mut result = row().gap_1().px_1();
        for t in &self.tabs {
            let id = t.id;
            let label = format!(
                "{}{}",
                {
                    let name = t
                        .base
                        .path()
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    if name.chars().count() > 24 {
                        format!("{}…", name.chars().take(23).collect::<String>())
                    } else {
                        name.into_owned()
                    }
                },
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
                                ButtonVariant::Ghost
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
            .child(
                row()
                    .justify_between()
                    .child(
                        div().flex_1().truncate().child(
                            self.catalog
                                .as_ref()
                                .and_then(|c| c.root.file_name())
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "Project".into()),
                        ),
                    )
                    .child(
                        icon_button("browse-project", Icon::Files, "Open folder", false)
                            .on_click(cx.listener(|v, _, w, cx| v.browse(true, w, cx))),
                    )
                    .when(self.catalog.is_some(), |d| {
                        d.child(
                            icon_button("refresh-project", Icon::Refresh, "Refresh project", false)
                                .on_click(cx.listener(|v, _, _, cx| {
                                    if let Some(root) = v.catalog.as_ref().map(|c| c.root.clone()) {
                                        v.open_project(root, cx)
                                    }
                                })),
                        )
                    }),
            )
            .when(self.catalog.is_none(), |d| {
                d.child(self.project_path.clone()).child(action_button(
                    "open-project",
                    "Open folder path",
                    ButtonVariant::Secondary,
                    available(!self.busy),
                    cx.listener(|v, _, _, cx| {
                        v.open_project(PathBuf::from(v.project_path.read(cx).text().trim()), cx)
                    }),
                ))
            })
            .when(self.catalog.is_some(), |d| d.child(self.quick.clone()))
            .child(div().flex_1().min_h(px(0.)).child(list))
            .child(
                div()
                    .text_size(bd_gui::TypeScale::sm())
                    .text_color(color(Role::Muted))
                    .child(self.git_label.clone()),
            )
    }
    fn search_bar(&self, cx: &mut Context<Self>) -> Div {
        let close = |cx: &mut Context<Self>| {
            icon_button("close-search", Icon::Close, "Close search · Esc", false).on_click(
                cx.listener(|v, _, w, cx| {
                    v.mode = SearchMode::Quick;
                    v.restore_editor_focus(w, cx);
                    cx.notify()
                }),
            )
        };
        let mut root = col().gap_1().px_3().py_2().bg(color(Role::Panel));
        match self.mode {
            SearchMode::Quick => {}
            SearchMode::Project => {
                root = root.child(
                    row()
                        .gap_1()
                        .child(div().flex_1().child(self.project_query.clone()))
                        .child(action_button(
                            "run-search",
                            "Search",
                            ButtonVariant::Primary,
                            available(self.catalog.is_some()),
                            cx.listener(|v, _, _, cx| v.project_search(cx)),
                        ))
                        .child(close(cx)),
                );
                let mut rows = col().gap_1();
                for (i, h) in self.hits.iter().enumerate() {
                    let hit = h.clone();
                    rows = rows.child(
                        bd_gui::list_row(("hit", i), false)
                            .child(div().w(px(260.)).overflow_hidden().child(format!(
                                "{}:{}",
                                h.path.display(),
                                h.line
                            )))
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(h.text.clone()),
                            )
                            .on_click(
                                cx.listener(move |v, _, w, cx| v.open_hit(hit.clone(), w, cx)),
                            ),
                    );
                }
                if !self.hits.is_empty() {
                    root = root.child(
                        div()
                            .id("project-results")
                            .max_h(px(190.))
                            .overflow_y_scroll()
                            .child(rows),
                    );
                }
            }
            SearchMode::Find | SearchMode::Replace => {
                root = root.child(
                    row()
                        .gap_1()
                        .child(div().flex_1().child(self.find.clone()))
                        .child(action_button(
                            "prev",
                            "Previous",
                            ButtonVariant::Ghost,
                            ActionAvailability::Ready,
                            cx.listener(|v, _, w, cx| v.find_next(true, w, cx)),
                        ))
                        .child(action_button(
                            "next",
                            "Next",
                            ButtonVariant::Ghost,
                            ActionAvailability::Ready,
                            cx.listener(|v, _, w, cx| v.find_next(false, w, cx)),
                        ))
                        .child(close(cx)),
                );
                if self.mode == SearchMode::Replace {
                    root = root.child(
                        row()
                            .gap_1()
                            .child(div().flex_1().child(self.replacement.clone()))
                            .child(action_button(
                                "replace-one",
                                "Replace",
                                ButtonVariant::Secondary,
                                ActionAvailability::Ready,
                                cx.listener(|v, _, w, cx| v.replace(false, w, cx)),
                            ))
                            .child(action_button(
                                "replace-all",
                                "Replace all",
                                ButtonVariant::Secondary,
                                ActionAvailability::Ready,
                                cx.listener(|v, _, w, cx| v.replace(true, w, cx)),
                            )),
                    );
                }
            }
        }
        root
    }
    fn pane(&self, id: Option<u64>, cx: &mut Context<Self>) -> Div {
        let Some(tab) = id.and_then(|id| self.tab(id)) else {
            return col()
                .flex_1()
                .min_w(px(0.))
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_color(color(Role::Muted))
                        .text_size(bd_gui::TypeScale::base())
                        .child("Open a file or create a new one"),
                );
        };
        col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .when(self.split, |d| {
                d.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_size(bd_gui::TypeScale::sm())
                        .text_color(color(Role::Muted))
                        .overflow_hidden()
                        .child(
                            tab.base
                                .path()
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .flex()
                    .items_stretch()
                    .child(div().flex_1().min_w_0().child(tab.editor.clone()))
                    .when(
                        tab.preview
                            && bd_edit::markdown::is_markdown(&tab.base.path().to_string_lossy()),
                        |d| {
                            let field = tab.editor.read(cx);
                            let snapshot = field.snapshot();
                            let source = snapshot.read(0..snapshot.bytes()).unwrap_or_default();
                            let caret = field.selection().head;
                            d.child(divider_v()).child(div().flex_1().min_w_0().child(
                                super::markdown::render_preview(
                                    tab.id,
                                    &source,
                                    caret,
                                    &tab.preview_scroll,
                                    cx,
                                ),
                            ))
                        },
                    ),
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
                    "Ln {}, Col {}{}{}",
                    line + 1,
                    col + 1,
                    if f.mode_label() == "Code" {
                        String::new()
                    } else {
                        format!(" · {}", f.mode_label())
                    },
                    if t.dirty { " · Unsaved" } else { "" }
                )
            })
            .unwrap_or_default();
        keyboard_group(div().relative())
            .when(
                matches!(w.window_decorations(), gpui::Decorations::Client { .. })
                    && !w.is_maximized()
                    && !w.is_fullscreen(),
                |d| d.rounded_xl().overflow_hidden(),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(bd_gui::canvas_bg())
            .text_color(color(Role::Body))
            .on_key_down(cx.listener(Self::key))
            .child(self.chrome(w, cx))
            .when(self.header_menu.is_expanded(), |d| {
                d.child(gpui::deferred(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(bd_gui::HEADER_HEIGHT + 1.))
                        .bottom_0()
                        .occlude()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, w, cx| {
                                v.header_menu.dismiss();
                                v.restore_editor_focus(w, cx);
                                cx.notify()
                            }),
                        ),
                ))
                .when_some(self.header_menu.active_group, |d, group| {
                    d.child(gpui::deferred(self.more(group, w, cx)).with_priority(1))
                })
            })
            .when(self.file_action.is_some(), |d| d.child(self.file_sheet(cx)))
            .when(self.discard_pending.is_some(), |d| {
                d.child(self.discard_review(cx))
            })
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
                            .when(self.mode != SearchMode::Quick, |d| {
                                d.child(self.search_bar(cx))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_stretch()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .child(self.pane(self.active, cx))
                                    .when(self.split, |d| {
                                        d.child(divider_v()).child(self.pane(self.other, cx))
                                    }),
                            ),
                    ),
            )
            .when(!self.status.is_empty() || !details.is_empty(), |d| {
                d.child(divider_h()).child(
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
                                .text_color(color(Role::Muted))
                                .child(details),
                        ),
                )
            })
            .children(resize_grips(w))
    }
}
