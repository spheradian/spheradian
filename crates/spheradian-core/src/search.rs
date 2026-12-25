//! Universal keyboard-first search index across windows, workspaces, commands, and apps.

use crate::domain::{WindowId, WorkspaceId};
use std::cmp::Reverse;

/// Category of an entry indexed by [`UniversalSearchIndex`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchKind {
    Window(WindowId),
    Workspace(WorkspaceId),
    Command(&'static str),
    Application(String),
}

/// Single searchable item in the desktop shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchItem {
    pub kind: SearchKind,
    pub title: String,
    pub subtitle: String,
    pub keywords: Vec<String>,
}

/// Ranked result returned by [`UniversalSearchIndex::query`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub item: SearchItem,
    pub score: u32,
}

/// Case-insensitive universal search index with deterministic ranking.
#[derive(Clone, Debug, Default)]
pub struct UniversalSearchIndex {
    items: Vec<SearchItem>,
}

impl UniversalSearchIndex {
    /// Creates an empty search index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all indexed items.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Adds an item to the search index.
    pub fn add(&mut self, item: SearchItem) {
        self.items.push(item);
    }

    /// Queries the index and returns at most `limit` deterministically ranked matches.
    pub fn query(&self, raw_query: &str, limit: usize) -> Vec<SearchMatch> {
        if limit == 0 {
            return Vec::new();
        }
        let needle = raw_query.trim().to_lowercase();
        if needle.is_empty() {
            return self
                .items
                .iter()
                .take(limit)
                .cloned()
                .map(|item| SearchMatch { item, score: 1 })
                .collect();
        }

        let mut matches: Vec<SearchMatch> = self
            .items
            .iter()
            .filter_map(|item| {
                score_item(item, &needle).map(|score| SearchMatch {
                    item: item.clone(),
                    score,
                })
            })
            .collect();

        matches.sort_by(|a, b| {
            (Reverse(a.score), a.item.title.to_lowercase())
                .cmp(&(Reverse(b.score), b.item.title.to_lowercase()))
        });
        matches.truncate(limit);
        matches
    }
}

fn score_item(item: &SearchItem, needle: &str) -> Option<u32> {
    let title = item.title.to_lowercase();
    if title == needle {
        return Some(1000);
    }
    if title.starts_with(needle) {
        return Some(700);
    }
    if title.contains(needle) {
        return Some(500);
    }
    let subtitle = item.subtitle.to_lowercase();
    if subtitle.contains(needle)
        || item
            .keywords
            .iter()
            .any(|k| k.to_lowercase().contains(needle))
    {
        return Some(300);
    }
    if is_subsequence(needle, &title) {
        return Some(150);
    }
    None
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = needle.chars();
    let Some(mut expected) = chars.next() else {
        return true;
    };
    for ch in haystack.chars() {
        if ch == expected {
            match chars.next() {
                Some(next) => expected = next,
                None => return true,
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_index() -> UniversalSearchIndex {
        let mut idx = UniversalSearchIndex::new();
        idx.add(SearchItem {
            kind: SearchKind::Window(WindowId(1)),
            title: "Terminal".to_string(),
            subtitle: "TRUSTED // VERIFIED".to_string(),
            keywords: vec!["foot".to_string(), "shell".to_string()],
        });
        idx.add(SearchItem {
            kind: SearchKind::Window(WindowId(2)),
            title: "Terminal Settings".to_string(),
            subtitle: "ISOLATED // SANDBOX".to_string(),
            keywords: vec!["prefs".to_string()],
        });
        idx.add(SearchItem {
            kind: SearchKind::Workspace(WorkspaceId(1)),
            title: "Andromeda".to_string(),
            subtitle: "Workspace 2".to_string(),
            keywords: vec!["workspace".to_string()],
        });
        idx.add(SearchItem {
            kind: SearchKind::Command("hide_windows"),
            title: "Switch to 2D Planisphere".to_string(),
            subtitle: "Command".to_string(),
            keywords: vec!["2d".to_string(), "flat".to_string()],
        });
        idx
    }

    #[test]
    fn empty_query_returns_initial_items_up_to_limit() {
        let idx = sample_index();
        let res = idx.query("   ", 2);
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].item.title, "Terminal");
        assert_eq!(res[1].item.title, "Terminal Settings");
    }

    #[test]
    fn ranking_prefers_exact_then_prefix_then_substring_then_keywords() {
        let idx = sample_index();
        let res = idx.query("terminal", 10);
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].item.title, "Terminal");
        assert_eq!(res[0].score, 1000);
        assert_eq!(res[1].item.title, "Terminal Settings");
        assert_eq!(res[1].score, 700);

        let kw = idx.query("flat", 5);
        assert_eq!(kw.len(), 1);
        assert_eq!(kw[0].item.kind, SearchKind::Command("hide_windows"));
        assert_eq!(kw[0].score, 300);

        assert!(idx.query("nonexistent_xyz", 5).is_empty());
    }
}
