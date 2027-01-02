//! Bounded project tree and explicit content search; no implicit content scanning.
use crate::files::{FileBase, LIMIT};
use bd_search::{Query, QueryError};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
const MAX_ENTRIES: usize = 12_000;
const MAX_FILES: usize = 4000;
const MAX_SEARCH_BYTES: usize = 32 * 1024 * 1024;
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
}
#[derive(Clone)]
pub struct Catalog {
    pub root: PathBuf,
    pub entries: Vec<Entry>,
    pub capped: bool,
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
    pub column: usize,
}
impl Catalog {
    pub fn scan(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        if !root.is_dir() {
            return Err(io::Error::other("Choose a project directory"));
        }
        let mut result = Self {
            root,
            entries: vec![],
            capped: false,
        };
        let mut stack = vec![(PathBuf::new(), 0usize)];
        let mut visited = 0;
        while let Some((rel, depth)) = stack.pop() {
            let dir = result.root.join(&rel);
            if dir.canonicalize().ok().as_ref() != Some(&dir) {
                continue;
            }
            let Ok(listing) = fs::read_dir(&dir) else {
                continue;
            };
            let mut sorted = listing
                .take(MAX_ENTRIES + 1)
                .filter_map(|r| r.ok())
                .collect::<Vec<_>>();
            sorted.sort_by_key(|e| e.file_name());
            for entry in sorted {
                visited += 1;
                if visited > MAX_ENTRIES || result.entries.len() >= MAX_FILES {
                    result.capped = true;
                    break;
                }
                let name = entry.file_name();
                let Some(n) = name.to_str() else { continue };
                if n.starts_with('.')
                    || matches!(n, "target" | "node_modules" | "dist" | "build" | ".git")
                {
                    continue;
                }
                let path = rel.join(&name);
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    result.entries.push(Entry {
                        path: path.clone(),
                        directory: true,
                    });
                    if depth < 12 {
                        stack.push((path, depth + 1))
                    } else {
                        result.capped = true
                    }
                } else if kind.is_file() {
                    result.entries.push(Entry {
                        path,
                        directory: false,
                    });
                }
            }
            if visited > MAX_ENTRIES || result.entries.len() >= MAX_FILES {
                break;
            }
        }
        result.entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(result)
    }
    pub fn quick(&self, query: &str) -> Result<Vec<usize>, &'static str> {
        if query.trim().is_empty() {
            return Ok(self.entries.iter().enumerate().map(|(i, _)| i).collect());
        }
        let matcher = Query::parse(query).map_err(QueryError::message)?;
        let mut values = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.directory)
            .filter_map(|(i, e)| matcher.find(&e.path.to_string_lossy()).map(|m| (m.cost, i)))
            .collect::<Vec<_>>();
        values.sort_unstable();
        Ok(values.into_iter().map(|(_, i)| i).collect())
    }
    pub fn search(&self, query: &str) -> Result<(Vec<Hit>, bool), &'static str> {
        if query.trim().is_empty() {
            return Err("Enter a project search query");
        }
        let matcher = Query::parse(query).map_err(QueryError::message)?;
        let mut hits = Vec::new();
        let mut bytes = 0;
        for entry in self.entries.iter().filter(|e| !e.directory) {
            if bytes + LIMIT > MAX_SEARCH_BYTES {
                return Ok((hits, true));
            }
            let Ok(base) = FileBase::open(&self.root.join(&entry.path), false) else {
                continue;
            };
            bytes += base.text().len();
            for (line, text) in base.text().lines().enumerate() {
                if let Some(m) = matcher.find(text) {
                    let snippet = text.chars().take(200).collect();
                    hits.push(Hit {
                        path: entry.path.clone(),
                        line: line + 1,
                        text: snippet,
                        column: m.anchor,
                    });
                    if hits.len() >= 200 {
                        return Ok((hits, true));
                    }
                }
            }
        }
        Ok((hits, self.capped))
    }
}
