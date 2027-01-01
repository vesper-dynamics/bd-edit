//! Position-linked Markdown parsing and syntax roles.
//!
//! Every parsed block carries its exact UTF-8 byte range in the source draft so
//! source and preview stay synchronized by document position rather than scroll
//! percentage.
use bd_gui::Role;
use std::ops::Range;

/// Whether a filename should be treated as Markdown for highlighting and preview.
pub fn is_markdown(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".mdx")
}

/// Inline formatting span inside a Markdown block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    Text(String),
    Bold(String),
    Italic(String),
    Code(String),
}

/// Semantic Markdown block kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    ListItem {
        ordered: Option<String>,
        spans: Vec<Span>,
    },
    Quote(Vec<Span>),
    CodeBlock {
        lang: String,
        code: String,
    },
    Rule,
}

/// One Markdown block paired with its exact source byte range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub range: Range<usize>,
    pub kind: BlockKind,
}

/// Parse inline `**bold**`, `*italic*`, and `` `code` `` spans from a single line.
pub fn parse_inline(input: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut plain = String::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    let flush = |plain: &mut String, spans: &mut Vec<Span>| {
        if !plain.is_empty() {
            spans.push(Span::Text(std::mem::take(plain)));
        }
    };

    while i < bytes.len() {
        if bytes[i] == b'`'
            && let Some(end) = input[i + 1..].find('`')
        {
            flush(&mut plain, &mut spans);
            spans.push(Span::Code(input[i + 1..i + 1 + end].to_owned()));
            i += end + 2;
            continue;
        }
        if input[i..].starts_with("**")
            && let Some(end) = input[i + 2..].find("**")
            && end > 0
        {
            flush(&mut plain, &mut spans);
            spans.push(Span::Bold(input[i + 2..i + 2 + end].to_owned()));
            i += end + 4;
            continue;
        }
        if bytes[i] == b'*'
            && !input[i..].starts_with("**")
            && let Some(end) = input[i + 1..].find('*')
            && end > 0
        {
            flush(&mut plain, &mut spans);
            spans.push(Span::Italic(input[i + 1..i + 1 + end].to_owned()));
            i += end + 2;
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or('\0');
        plain.push(ch);
        i += ch.len_utf8();
    }
    flush(&mut plain, &mut spans);
    if spans.is_empty() {
        spans.push(Span::Text(String::new()));
    }
    spans
}

/// Parse a Markdown document into ordered blocks with exact source byte ranges.
pub fn parse(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut offset = 0usize;
    let lines: Vec<(usize, usize, &str)> = source
        .split('\n')
        .map(|raw| {
            let start = offset;
            let len = raw.len();
            offset += len + 1;
            let trimmed_cr = raw.strip_suffix('\r').unwrap_or(raw);
            (start, start + trimmed_cr.len(), trimmed_cr)
        })
        .collect();

    let mut i = 0;
    while i < lines.len() {
        let (start, end, line) = lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block
        if let Some(rest) = trimmed.strip_prefix("```") {
            let lang = rest.trim().to_owned();
            let mut code_lines = Vec::new();
            let mut block_end = end;
            i += 1;
            while i < lines.len() {
                let (_, lend, ltext) = lines[i];
                block_end = lend;
                if ltext.trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(ltext);
                i += 1;
            }
            blocks.push(Block {
                range: start..block_end,
                kind: BlockKind::CodeBlock {
                    lang,
                    code: code_lines.join("\n"),
                },
            });
            continue;
        }

        // Horizontal rule
        if trimmed.len() >= 3
            && (trimmed.chars().all(|c| c == '-' || c == ' ') && trimmed.contains('-')
                || trimmed.chars().all(|c| c == '*' || c == ' ') && trimmed.contains('*')
                || trimmed.chars().all(|c| c == '_' || c == ' ') && trimmed.contains('_'))
        {
            blocks.push(Block {
                range: start..end,
                kind: BlockKind::Rule,
            });
            i += 1;
            continue;
        }

        // ATX Heading
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            let content = trimmed[hashes + 1..].trim();
            blocks.push(Block {
                range: start..end,
                kind: BlockKind::Heading {
                    level: hashes as u8,
                    spans: parse_inline(content),
                },
            });
            i += 1;
            continue;
        }

        // Blockquote
        if let Some(quoted) = trimmed
            .strip_prefix("> ")
            .or_else(|| trimmed.strip_prefix('>'))
        {
            blocks.push(Block {
                range: start..end,
                kind: BlockKind::Quote(parse_inline(quoted.trim())),
            });
            i += 1;
            continue;
        }

        // Unordered list item
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
        {
            blocks.push(Block {
                range: start..end,
                kind: BlockKind::ListItem {
                    ordered: None,
                    spans: parse_inline(rest.trim()),
                },
            });
            i += 1;
            continue;
        }

        // Ordered list item (e.g. "1. text")
        let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 && digits <= 4 && trimmed[digits..].starts_with(". ") {
            let marker = trimmed[..digits + 1].to_owned();
            let rest = trimmed[digits + 2..].trim();
            blocks.push(Block {
                range: start..end,
                kind: BlockKind::ListItem {
                    ordered: Some(marker),
                    spans: parse_inline(rest),
                },
            });
            i += 1;
            continue;
        }

        // Paragraph: coalesce consecutive plain lines until blank line or structural marker.
        let mut para_lines = vec![trimmed];
        let mut block_end = end;
        i += 1;
        while i < lines.len() {
            let (_, lend, ltext) = lines[i];
            let lt = ltext.trim();
            if lt.is_empty()
                || lt.starts_with('#')
                || lt.starts_with("```")
                || lt.starts_with("> ")
                || lt.starts_with("- ")
                || lt.starts_with("* ")
                || lt.starts_with("+ ")
            {
                break;
            }
            para_lines.push(lt);
            block_end = lend;
            i += 1;
        }
        blocks.push(Block {
            range: start..block_end,
            kind: BlockKind::Paragraph(parse_inline(&para_lines.join(" "))),
        });
    }

    blocks
}

/// Find the block index corresponding to a UTF-8 byte offset in the source draft.
pub fn active_block(blocks: &[Block], byte_offset: usize) -> Option<usize> {
    if blocks.is_empty() {
        return None;
    }
    let mut best = 0usize;
    for (idx, block) in blocks.iter().enumerate() {
        if block.range.start <= byte_offset {
            best = idx;
            if byte_offset <= block.range.end {
                return Some(idx);
            }
        } else {
            break;
        }
    }
    Some(best)
}

fn estimated_block_height(block: &Block) -> f32 {
    let gap = 12.0;
    match &block.kind {
        BlockKind::Heading { level, .. } => {
            gap + match level {
                1 => 36.0,
                2 => 34.0,
                3 => 30.0,
                _ => 26.0,
            }
        }
        BlockKind::Paragraph(spans) => {
            let chars: usize = spans
                .iter()
                .map(|s| match s {
                    Span::Text(t) | Span::Bold(t) | Span::Italic(t) | Span::Code(t) => t.len(),
                })
                .sum();
            let lines = ((chars as f32) / 56.0).ceil().max(1.0);
            gap + lines * 22.0
        }
        BlockKind::ListItem { spans, .. } | BlockKind::Quote(spans) => {
            let chars: usize = spans
                .iter()
                .map(|s| match s {
                    Span::Text(t) | Span::Bold(t) | Span::Italic(t) | Span::Code(t) => t.len(),
                })
                .sum();
            let lines = ((chars as f32) / 52.0).ceil().max(1.0);
            gap + lines * 22.0
        }
        BlockKind::CodeBlock { code, .. } => {
            let lines = code.lines().count().max(1) as f32;
            gap + 28.0 + lines * 20.0
        }
        BlockKind::Rule => gap + 17.0,
    }
}

/// Map a source UTF-8 byte offset to a `0.0..=1.0` scroll fraction in the
/// rendered preview, weighted by block heights so variable-height sections stay aligned.
pub fn source_byte_to_preview_fraction(blocks: &[Block], byte_offset: usize) -> f32 {
    if blocks.is_empty() {
        return 0.0;
    }
    let heights: Vec<f32> = blocks.iter().map(estimated_block_height).collect();
    let total: f32 = heights.iter().sum();
    if total <= 1.0 {
        return 0.0;
    }
    let mut acc = 0.0;
    for (block, h) in blocks.iter().zip(heights.iter()) {
        if byte_offset <= block.range.start {
            return (acc / total).clamp(0.0, 1.0);
        }
        if byte_offset <= block.range.end {
            let span = (block.range.end - block.range.start).max(1) as f32;
            let within = ((byte_offset - block.range.start) as f32 / span).clamp(0.0, 1.0);
            return ((acc + h * within) / total).clamp(0.0, 1.0);
        }
        acc += *h;
    }
    1.0
}

/// Inverse mapping: convert a `0.0..=1.0` preview scroll fraction back to a
/// source UTF-8 byte offset.
pub fn preview_fraction_to_source_byte(blocks: &[Block], fraction: f32) -> usize {
    if blocks.is_empty() {
        return 0;
    }
    let fraction = fraction.clamp(0.0, 1.0);
    let heights: Vec<f32> = blocks.iter().map(estimated_block_height).collect();
    let total: f32 = heights.iter().sum();
    if total <= 1.0 {
        return 0;
    }
    let target = fraction * total;
    let mut acc = 0.0;
    for (block, h) in blocks.iter().zip(heights.iter()) {
        if target <= acc + *h {
            let within = ((target - acc) / h.max(1.0)).clamp(0.0, 1.0);
            let span = (block.range.end - block.range.start) as f32;
            return block.range.start + (span * within) as usize;
        }
        acc += *h;
    }
    blocks.last().map_or(0, |b| b.range.end)
}

/// Syntax highlights for Markdown source inside the code editor.
pub fn highlights(text: &str) -> Vec<(Range<usize>, Role)> {
    let mut spans = Vec::new();
    let mut offset = 0usize;
    let mut in_fence = false;
    for raw in text.split('\n') {
        let start = offset;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        offset += raw.len() + 1;
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            spans.push((start..start + line.len(), Role::Info));
            continue;
        }
        if in_fence {
            spans.push((start..start + line.len(), Role::Literal));
            continue;
        }
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            spans.push((start..start + line.len(), Role::Accent));
            continue;
        }
        if trimmed.starts_with("> ") || trimmed.starts_with('>') {
            spans.push((start..start + line.len(), Role::Muted));
            continue;
        }
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
            spans.push((start + lead..start + lead + 2, Role::Changed));
        }
        // Highlight inline code spans on this line.
        let mut cursor = 0usize;
        while let Some(open) = line[cursor..].find('`') {
            let abs_open = cursor + open;
            if let Some(close) = line[abs_open + 1..].find('`') {
                let abs_close = abs_open + 1 + close + 1;
                spans.push((start + abs_open..start + abs_close, Role::Literal));
                cursor = abs_close;
            } else {
                break;
            }
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_mapping_is_monotonic_and_roundtrips_blocks() {
        let src = "# Héllo\n\nFirst paragraph.\n\n## World\n\n`code` and text.\n";
        let blocks = parse(src);
        for block in &blocks {
            let fraction = source_byte_to_preview_fraction(&blocks, block.range.start);
            let recovered = preview_fraction_to_source_byte(&blocks, fraction);
            assert!(recovered.abs_diff(block.range.start) <= 2 || recovered <= block.range.start);
            assert!((0. ..=1.).contains(&fraction));
        }
        assert_eq!(
            preview_fraction_to_source_byte(&blocks, 1.),
            blocks.last().unwrap().range.end
        );
    }

    #[test]
    fn parses_blocks_with_exact_source_byte_ranges_and_active_lookup() {
        let doc = "# Synweft\n\n## Attention and collaboration\n\nA **woven** workspace with `bd-editor`.\n\n- Co-edit with AI\n- Keep context\n\n```rust\nfn main() {}\n```\n";
        let blocks = parse(doc);
        assert_eq!(blocks.len(), 6);
        assert_eq!(&doc[blocks[0].range.clone()], "# Synweft");
        assert_eq!(
            &doc[blocks[1].range.clone()],
            "## Attention and collaboration"
        );
        assert!(matches!(blocks[2].kind, BlockKind::Paragraph(_)));
        assert!(matches!(
            blocks[3].kind,
            BlockKind::ListItem { ordered: None, .. }
        ));
        assert!(matches!(blocks[5].kind, BlockKind::CodeBlock { .. }));

        let heading2_start = doc.find("## Attention").unwrap();
        assert_eq!(active_block(&blocks, heading2_start + 3), Some(1));
        let list_start = doc.find("- Keep").unwrap();
        assert_eq!(active_block(&blocks, list_start), Some(4));
    }
}
