//! Lightweight per-line lexical roles, not a parser or language server.
use bd_gui::Role;
use std::ops::Range;
pub fn source(line: &str) -> Vec<(Range<usize>, Role)> {
    let mut out = vec![];
    let mut i = 0;
    while i < line.len() {
        let tail = &line[i..];
        let c = tail.chars().next().expect("nonempty");
        if tail.starts_with("//") || tail.starts_with('#') {
            out.push((i..line.len(), Role::Comment));
            break;
        }
        if matches!(c, '"' | '\'') {
            let start = i;
            i += c.len_utf8();
            let mut escaped = false;
            for ch in line[i..].chars() {
                i += ch.len_utf8();
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true
                } else if ch == c {
                    break;
                }
            }
            out.push((start..i, Role::Literal));
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < line.len() && line.as_bytes()[i].is_ascii_alphanumeric() {
                i += 1
            }
            out.push((start..i, Role::Literal));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            i += c.len_utf8();
            for ch in line[i..].chars() {
                if !ch.is_alphanumeric() && ch != '_' {
                    break;
                }
                i += ch.len_utf8()
            }
            if matches!(
                &line[start..i],
                "fn" | "let"
                    | "mut"
                    | "struct"
                    | "enum"
                    | "impl"
                    | "pub"
                    | "use"
                    | "mod"
                    | "match"
                    | "if"
                    | "else"
                    | "while"
                    | "for"
                    | "in"
                    | "return"
                    | "break"
                    | "continue"
                    | "const"
                    | "static"
                    | "trait"
                    | "async"
                    | "await"
                    | "def"
                    | "class"
                    | "import"
                    | "from"
                    | "with"
                    | "try"
                    | "except"
                    | "raise"
                    | "yield"
                    | "function"
                    | "var"
                    | "export"
                    | "interface"
                    | "type"
                    | "switch"
                    | "case"
                    | "void"
                    | "int"
                    | "bool"
                    | "auto"
                    | "namespace"
                    | "true"
                    | "false"
                    | "None"
                    | "null"
            ) {
                out.push((start..i, Role::Keyword))
            }
        } else {
            i += c.len_utf8()
        }
    }
    out
}
