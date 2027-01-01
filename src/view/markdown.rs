//! Native rendering and navigation for position-linked Markdown preview.
use super::EditView;
use bd_edit::markdown::{self, BlockKind, Span};
use bd_gui::{
    Role, color,
    prelude::*,
    ui::{
        Context, Div, FontStyle, FontWeight, HighlightStyle, ScrollHandle, StyledText, div, px,
        transparent_black,
    },
};
fn styled_spans(spans: &[Span], base_role: Role) -> StyledText {
    let mut text = String::new();
    let mut runs = Vec::new();
    for span in spans {
        let start = text.len();
        match span {
            Span::Text(s) => {
                text.push_str(s);
                runs.push((
                    start..text.len(),
                    HighlightStyle {
                        color: Some(color(base_role)),
                        ..Default::default()
                    },
                ));
            }
            Span::Bold(s) => {
                text.push_str(s);
                runs.push((
                    start..text.len(),
                    HighlightStyle {
                        color: Some(color(Role::Body)),
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                ));
            }
            Span::Italic(s) => {
                text.push_str(s);
                runs.push((
                    start..text.len(),
                    HighlightStyle {
                        color: Some(color(Role::Muted)),
                        font_style: Some(FontStyle::Italic),
                        ..Default::default()
                    },
                ));
            }
            Span::Code(s) => {
                text.push_str(s);
                runs.push((
                    start..text.len(),
                    HighlightStyle {
                        color: Some(color(Role::Literal)),
                        background_color: Some(color(Role::Raised)),
                        ..Default::default()
                    },
                ));
            }
        }
    }
    StyledText::new(text).with_highlights(runs)
}

/// Render a position-linked Markdown preview pane. Clicking any block jumps the
/// editor caret directly to that block's source position.
pub(super) fn render_preview(
    tab_id: u64,
    source: &str,
    cursor_offset: usize,
    scroll: &ScrollHandle,
    cx: &mut Context<EditView>,
) -> Div {
    let blocks = markdown::parse(source);
    let active = markdown::active_block(&blocks, cursor_offset);
    let mut list = div()
        .id(("markdown-preview", tab_id))
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .on_scroll(cx.listener(move |host, _, w, cx| {
            let entity = cx.entity().downgrade();
            w.defer(cx, move |_, cx| {
                let _ = entity.update(cx, |host, cx| host.sync_editor_from_preview(tab_id, cx));
            });
            let _ = host;
        }))
        .px_6()
        .py_5()
        .flex()
        .flex_col()
        .gap_3();

    if blocks.is_empty() {
        list = list.child(
            div()
                .text_size(px(14.))
                .text_color(color(Role::Muted))
                .child("Markdown preview updates as you write."),
        );
    }

    for (idx, block) in blocks.into_iter().enumerate() {
        let is_active = active == Some(idx);
        let jump_to = block.range.start;
        let inner = match block.kind {
            BlockKind::Heading { level, spans } => {
                let (size, lh) = match level {
                    1 => (24., 32.),
                    2 => (18., 26.),
                    3 => (16., 23.),
                    _ => (14., 21.),
                };
                div()
                    .pt(px(if level == 1 { 2. } else { 8. }))
                    .text_size(px(size))
                    .line_height(px(lh))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(styled_spans(&spans, Role::Body))
            }
            BlockKind::Paragraph(spans) => div()
                .text_size(px(14.))
                .line_height(px(22.))
                .child(styled_spans(&spans, Role::Body)),
            BlockKind::ListItem { ordered, spans } => {
                let bullet = ordered.unwrap_or_else(|| "•".into());
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .pl_2()
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .child(
                        div()
                            .flex_none()
                            .text_color(color(Role::Accent))
                            .child(bullet),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(styled_spans(&spans, Role::Body)),
                    )
            }
            BlockKind::Quote(spans) => div()
                .pl_3()
                .py_1()
                .border_l_2()
                .border_color(color(Role::Accent))
                .text_size(px(14.))
                .line_height(px(22.))
                .child(styled_spans(&spans, Role::Muted)),
            BlockKind::CodeBlock { lang, code } => div()
                .rounded_lg()
                .border_1()
                .border_color(color(Role::Border))
                .bg(color(Role::Raised))
                .p_3()
                .flex()
                .flex_col()
                .gap_1()
                .when(!lang.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(color(Role::Muted))
                            .child(lang),
                    )
                })
                .child(
                    div()
                        .font_family("Noto Sans Mono")
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(color(Role::Literal))
                        .child(code),
                ),
            BlockKind::Rule => div().my_2().h(px(1.)).w_full().bg(color(Role::Border)),
        };

        let row = div()
            .id(("md-block", idx))
            .pl_2()
            .border_l_2()
            .border_color(if is_active {
                color(Role::Accent)
            } else {
                transparent_black()
            })
            .rounded_sm()
            .cursor_pointer()
            .hover(|d| d.bg(color(Role::Raised)))
            .on_click(cx.listener(move |host, _, w, cx| {
                host.jump_preview(tab_id, jump_to, w, cx);
            }))
            .child(inner);

        list = list.child(row);
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(color(Role::Panel))
        .child(
            div()
                .flex_none()
                .h(px(34.))
                .px_4()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(color(Role::Border))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(color(Role::Muted))
                        .child("Preview · Linked"),
                ),
        )
        .child(list)
}
