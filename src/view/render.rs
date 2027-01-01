//! Native chrome, collapsible project rail, document tabs and synced Markdown/source surfaces.
use super::{
    EditView, FileAction, MarkdownView, SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_EXPANDED_WIDTH, SearchMode,
};
use bd_editor::document::bindings::Keymap;
use bd_gui::{
    ActionAvailability, ButtonVariant, HEADER_HEIGHT, HeaderMenuIntent, Icon, Role, Shape,
    TypeScale, action_button, col, color, divider_h, divider_v, drag_spacer, header_menu_dropdown,
    header_menu_left, header_menu_region, header_window_buttons, icon_button, keyboard_group,
    motion::MORPH, resize_grips, row, section_label, segmented_track, titlebar_shell,
};
use gpui::{Context, Div, IntoElement, SharedString, Window, div, prelude::*, px};
use std::time::{Duration, Instant};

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
        let current = self.focused(w, cx).and_then(|id| self.tab(id));
        let dirty = current.is_some_and(|t| t.dirty);
        let md_mode = current
            .filter(|t| bd_edit::markdown::is_markdown(&t.base.path().to_string_lossy()))
            .map(|t| t.markdown_view);

        let slot_width = if self.header_menu.is_expanded() {
            px(148.)
        } else {
            px(0.)
        };
        let menu_region = header_menu_region(
            "edit-menu",
            slot_width,
            &self.header_menu,
            &["File", "Edit", "View"],
            div(),
            cx.listener(|v, intent: &HeaderMenuIntent, w, cx| v.apply_menu(*intent, w, cx)),
        );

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
                46. + chars as f32 * 7.5
            })
            .sum();
        let reserved =
            240. + if md_mode.is_some() { 160. } else { 0. } + if dirty { 64. } else { 0. };
        let room = (f32::from(w.viewport_size().width) - reserved).max(40.);

        titlebar_shell()
            .when(client && !w.is_maximized() && !w.is_fullscreen(), |d| {
                d.rounded_t_xl()
            })
            .child(menu_region)
            .when(!self.tabs.is_empty(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .min_w(px(0.))
                        .w(px(tab_width.min(room)))
                        .child(self.tabs(cx)),
                )
            })
            .child(drag_spacer(client).min_w(px(48.)))
            .when(dirty, |d| {
                d.child(action_button(
                    "save",
                    "Save",
                    ButtonVariant::Primary,
                    available(!self.busy),
                    cx.listener(|v, _, w, cx| v.save(w, cx)),
                ))
            })
            .when_some(md_mode, |d, mode| d.child(self.markdown_switcher(mode, cx)))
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
            .when(client, |d| {
                d.child(header_window_buttons(
                    w,
                    cx.listener(|v, _, w, cx| {
                        if v.can_close(cx) {
                            w.remove_window()
                        }
                    }),
                ))
            })
    }

    fn markdown_switcher(&self, active: MarkdownView, cx: &mut Context<Self>) -> Div {
        let mut track = segmented_track().flex_none();
        for (mode, id, label) in [
            (MarkdownView::Edit, "md-mode-edit", "Edit"),
            (MarkdownView::Split, "md-mode-split", "Split"),
            (MarkdownView::Read, "md-mode-read", "Read"),
        ] {
            let selected = active == mode;
            track = track.child(
                div()
                    .id(id)
                    .role(gpui::Role::Button)
                    .aria_label(format!("Markdown {label} view"))
                    .aria_selected(selected)
                    .tab_index(0)
                    .focus_visible(|d| d.border_1().border_color(color(Role::Accent)))
                    .px_2()
                    .py(px(2.))
                    .rounded(Shape::sm())
                    .cursor_pointer()
                    .text_size(TypeScale::sm())
                    .when(selected, |d| {
                        d.bg(color(Role::Focus)).text_color(color(Role::Body))
                    })
                    .when(!selected, |d| {
                        d.text_color(color(Role::Muted))
                            .hover(|h| h.bg(color(Role::Hover)).text_color(color(Role::Body)))
                    })
                    .on_click(cx.listener(move |v, _, w, cx| v.set_markdown_view(mode, w, cx)))
                    .child(label),
            );
        }
        track
    }

    fn more(&self, group: usize, w: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.focused(w, cx);
        let dirty = current.and_then(|id| self.tab(id)).is_some_and(|t| t.dirty);
        let left_offset = match group {
            0 => header_menu_left(1),
            1 => header_menu_left(1) + px(44.),
            _ => header_menu_left(1) + px(88.),
        };
        let mut menu = header_menu_dropdown()
            .id("more-menu")
            .absolute()
            .left(left_offset)
            .top(px(HEADER_HEIGHT + 4.))
            .w(px(225.))
            .max_h((w.viewport_size().height - px(92.)).max(px(100.)))
            .overflow_y_scroll()
            .occlude();

        match group {
            // File
            0 => {
                menu = menu
                    .child(action_button(
                        "menu-open-file",
                        "Open",
                        ButtonVariant::Ghost,
                        available(!self.busy && !self.picking),
                        cx.listener(|v, _, w, cx| {
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                            v.browse(false, w, cx);
                        }),
                    ))
                    .child(action_button(
                        "menu-new-file",
                        "New",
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
                                v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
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
                        .child(action_button(
                            "menu-close-tab",
                            "Close tab",
                            ButtonVariant::Ghost,
                            available(!self.busy),
                            cx.listener(move |v, _, w, cx| {
                                v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                                v.close_tab(id, w, cx);
                            }),
                        ))
                        .when(dirty, |d| {
                            d.child(action_button(
                                "discard",
                                "Discard changes…",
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
                                                        v.apply_menu(
                                                            HeaderMenuIntent::Dismiss,
                                                            w,
                                                            cx,
                                                        );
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
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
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
                            v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
                        }),
                    ));
            }
        }
        menu
    }

    fn file_sheet(&self, cx: &mut Context<Self>) -> Div {
        let label = match self.file_action {
            Some(FileAction::New) => "Create",
            Some(FileAction::Copy(_)) => "Save copy",
            None => "Confirm",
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
            let active = Some(id) == self.target;
            let name = t
                .base
                .path()
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            let short = if name.chars().count() > 24 {
                format!("{}…", name.chars().take(23).collect::<String>())
            } else {
                name.into_owned()
            };
            let label = if t.dirty {
                format!("{short} •")
            } else {
                short
            };

            result = result.child(
                div()
                    .id(("tab-scope", id))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py(px(3.))
                    .rounded_md()
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .when(active, |d| {
                        d.bg(color(Role::Focus)).text_color(color(Role::Body))
                    })
                    .when(!active, |d| {
                        d.text_color(color(Role::Muted))
                            .hover(|h| h.bg(color(Role::Hover)).text_color(color(Role::Body)))
                    })
                    .on_click(cx.listener(move |v, _, w, cx| v.focus_tab(id, w, cx)))
                    .child(SharedString::from(label))
                    .child(
                        div()
                            .id(("close-tab", id))
                            .role(gpui::Role::Button)
                            .aria_label("Close tab")
                            .px(px(3.))
                            .rounded_sm()
                            .text_size(px(11.))
                            .text_color(color(Role::Muted))
                            .hover(|h| h.bg(color(Role::Raised)).text_color(color(Role::Body)))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                cx.stop_propagation();
                                v.close_tab(id, w, cx);
                            }))
                            .child("×"),
                    ),
            );
        }
        div().child(div().id("tabs").w_full().overflow_x_scroll().child(result))
    }

    fn sidebar(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let toggle_btn = icon_button(
            "toggle-project",
            Icon::PanelLeft,
            if self.project_visible {
                "Collapse project · Ctrl+B"
            } else {
                "Show project · Ctrl+B"
            },
            self.project_visible,
        )
        .on_click(cx.listener(|v, _, w, cx| v.toggle_project(w, cx)));

        if width < 96. {
            return col()
                .w(px(width))
                .flex_none()
                .h_full()
                .items_center()
                .py_1()
                .bg(color(Role::Panel))
                .border_r_1()
                .border_color(color(Role::Border).opacity(0.45))
                .child(toggle_btn);
        }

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
            .w(px(SIDEBAR_EXPANDED_WIDTH))
            .flex_none()
            .gap_2()
            .p_1()
            .bg(color(Role::Panel))
            .border_r_1()
            .border_color(color(Role::Border).opacity(0.45))
            .child(
                row()
                    .gap_1()
                    .items_center()
                    .child(toggle_btn)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(TypeScale::sm())
                            .text_color(color(Role::Muted))
                            .child(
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
                            icon_button("refresh-project", Icon::Refresh, "Refresh", false)
                                .on_click(cx.listener(|v, _, _, cx| {
                                    if let Some(root) = v.catalog.as_ref().map(|c| c.root.clone()) {
                                        v.open_project(root, cx)
                                    }
                                })),
                        )
                    }),
            )
            .when(self.catalog.is_none(), |d| {
                d.child(div().px_2().py_2().child(action_button(
                    "open-project",
                    "Open folder",
                    ButtonVariant::Secondary,
                    available(!self.busy && !self.picking),
                    cx.listener(|v, _, w, cx| v.browse(true, w, cx)),
                )))
            })
            .when(self.catalog.is_some(), |d| {
                d.child(div().px_1().child(self.quick.clone()))
            })
            .child(div().flex_1().min_h(px(0.)).child(list))
            .when(self.catalog.is_some(), |d| {
                d.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_size(TypeScale::sm())
                        .text_color(color(Role::Muted))
                        .child(self.git_label.clone()),
                )
            })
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
                    row()
                        .gap_2()
                        .child(action_button(
                            "empty-open",
                            "Open",
                            ButtonVariant::Primary,
                            available(!self.busy && !self.picking),
                            cx.listener(|v, _, w, cx| v.browse(false, w, cx)),
                        ))
                        .child(action_button(
                            "empty-new",
                            "New",
                            ButtonVariant::Ghost,
                            available(!self.busy && !self.picking),
                            cx.listener(|v, _, w, cx| v.begin_file_action(FileAction::New, w, cx)),
                        )),
                );
        };
        let is_md = bd_edit::markdown::is_markdown(&tab.base.path().to_string_lossy());
        let mode = if is_md {
            tab.markdown_view
        } else {
            MarkdownView::Edit
        };
        let preview_pane = |cx: &mut Context<Self>| {
            let field = tab.editor.read(cx);
            let snapshot = field.snapshot();
            let source = snapshot.read(0..snapshot.bytes()).unwrap_or_default();
            let caret = field.selection().head;
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .child(super::markdown::render_preview(
                    tab.id,
                    &source,
                    caret,
                    &tab.preview_scroll,
                    cx,
                ))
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
                        .text_size(TypeScale::sm())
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
                    .when(mode == MarkdownView::Edit, |d| {
                        d.child(div().flex_1().min_w_0().child(tab.editor.clone()))
                    })
                    .when(mode == MarkdownView::Split, |d| {
                        d.child(div().flex_1().min_w_0().child(tab.editor.clone()))
                            .child(divider_v())
                            .child(preview_pane(cx))
                    })
                    .when(mode == MarkdownView::Read, |d| d.child(preview_pane(cx))),
            )
    }
}

impl gpui::Render for EditView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let target = if self.project_visible {
            SIDEBAR_EXPANDED_WIDTH
        } else {
            SIDEBAR_COLLAPSED_WIDTH
        };
        self.sidebar_extent.retarget(
            target,
            if cx.reduce_motion() {
                Duration::ZERO
            } else {
                MORPH
            },
            now,
        );
        if self.sidebar_extent.moving(now) {
            w.request_animation_frame();
        }
        let sidebar_width = self
            .sidebar_extent
            .value(now)
            .clamp(SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_EXPANDED_WIDTH);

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
            .track_focus(&self.focus)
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
                        .top(px(HEADER_HEIGHT + 1.))
                        .bottom_0()
                        .occlude()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|v, _, w, cx| {
                                v.apply_menu(HeaderMenuIntent::Dismiss, w, cx);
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
                    .child(
                        div()
                            .w(px(sidebar_width))
                            .flex_none()
                            .overflow_hidden()
                            .child(self.sidebar(sidebar_width, cx)),
                    )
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
                                .text_size(TypeScale::sm())
                                .text_color(color(Role::Muted))
                                .child(self.status.clone()),
                        )
                        .child(
                            div()
                                .text_size(TypeScale::sm())
                                .text_color(color(Role::Muted))
                                .child(details),
                        ),
                )
            })
            .children(resize_grips(w))
    }
}
