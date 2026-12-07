//! Everything Snipr has copied this session, newest first.
//!
//! Kept in memory only: never written to disk, cleared on quit or with
//! "Clear History". Capped, so a long session can't grow without bound.

use std::collections::VecDeque;

/// How many copies to keep.
pub const CAPACITY: usize = 50;
/// Characters of an entry shown in the menu.
const LABEL_CHARS: usize = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Stable for the life of the entry, so a menu click always finds the
    /// right text even after the menu was rebuilt.
    pub id: u64,
    pub text: String,
    pub qr: bool,
}

pub struct History {
    entries: VecDeque<Entry>,
    next_id: u64,
    capacity: usize,
}

impl History {
    pub fn new(capacity: usize) -> Self {
        Self { entries: VecDeque::new(), next_id: 1, capacity: capacity.max(1) }
    }

    /// Record a copy. Copying the same text again moves it to the top
    /// instead of adding a duplicate.
    pub fn push(&mut self, text: &str, qr: bool) {
        if text.trim().is_empty() {
            return;
        }
        self.entries.retain(|e| e.text != text);
        self.entries.push_front(Entry { id: self.next_id, text: text.to_owned(), qr });
        self.next_id += 1;
        self.entries.truncate(self.capacity);
    }

    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Newest first.
    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }
}

/// One line for the tray menu: whitespace and control characters flattened,
/// shortened with an ellipsis, and `&` doubled (menus treat a single `&` as
/// a keyboard-mnemonic marker and would hide it).
pub fn menu_label(entry: &Entry) -> String {
    let flat: String = entry
        .text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let short = if flat.chars().count() > LABEL_CHARS {
        let cut: String = flat.chars().take(LABEL_CHARS - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        flat
    };
    let short = if entry.qr { format!("QR · {short}") } else { short };
    short.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_duplicates() {
        let mut h = History::new(3);
        h.push("one", false);
        h.push("two", false);
        h.push("one", false);
        let texts: Vec<&str> = h.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["one", "two"]);
        h.push("   ", false); // nothing worth keeping
        assert_eq!(h.len(), 2);
    }

    #[test]
    fn capped() {
        let mut h = History::new(3);
        for i in 0..10 {
            h.push(&i.to_string(), false);
        }
        assert_eq!(h.len(), 3);
        assert_eq!(h.iter().next().unwrap().text, "9");
    }

    #[test]
    fn ids_are_stable() {
        let mut h = History::new(5);
        h.push("a", false);
        let id = h.iter().next().unwrap().id;
        h.push("b", true);
        assert_eq!(h.get(id).unwrap().text, "a");
        h.clear();
        assert!(h.get(id).is_none() && h.is_empty());
    }

    #[test]
    fn labels() {
        let e = |t: &str, qr| Entry { id: 1, text: t.into(), qr };
        assert_eq!(menu_label(&e("Tom & Jerry\n\tshow", false)), "Tom && Jerry show");
        assert_eq!(menu_label(&e("https://x.y", true)), "QR · https://x.y");
        let long = menu_label(&e(&"word ".repeat(40), false));
        assert!(long.chars().count() <= LABEL_CHARS && long.ends_with('…'));
        assert_eq!(menu_label(&e("a\u{0}b\u{7}c", false)), "a b c");
    }
}
