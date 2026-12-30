//! Keeps the latest tree and turns each new one into the events of what
//! changed, together with the announcements pages asked for.

use std::sync::Arc;

use super::{Change, Tree, changes};
use crate::reveal::Target;
use crate::theme::accessibility::ANNOUNCEMENTS_MOST;

/// How announcements reach a screen reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    /// The system can be handed words to say.
    Notification,
    /// The system can only be told that the name of a node is news. The
    /// tree then carries such a node, [`Tree::NEWS`], named after the
    /// latest announcement.
    LiveRegion,
}

/// The trees of a panel, one after the other.
#[derive(Debug)]
pub struct Feed {
    voice: Voice,
    tree: Arc<Tree>,
    /// What pages asked to have said since the last frame.
    waiting: Vec<String>,
    /// The latest announcement, which the news node keeps showing.
    said: String,
}

impl Feed {
    pub fn new(voice: Voice) -> Self {
        Self {
            voice,
            tree: Arc::new(Tree::hidden()),
            waiting: Vec::new(),
            said: String::new(),
        }
    }

    /// The latest tree.
    pub fn tree(&self) -> Arc<Tree> {
        Arc::clone(&self.tree)
    }

    /// Asks for `words` to be said with the next frame. Words that are
    /// already waiting are not said twice, and when more wait than a
    /// listener would sit through, the oldest are dropped.
    pub fn announce(&mut self, words: &str) {
        let words = words.trim();
        if words.is_empty() || self.waiting.iter().any(|waiting| waiting == words) {
            return;
        }
        if self.waiting.len() >= ANNOUNCEMENTS_MOST {
            self.waiting.remove(0);
        }
        self.waiting.push(words.to_owned());
    }

    /// Takes the tree of a new frame and says what a screen reader has to
    /// be told about it. A hidden panel says nothing out loud: what waited
    /// is forgotten, since news is not news later.
    pub fn advance(&mut self, next: Tree) -> Vec<Change> {
        let waiting = std::mem::take(&mut self.waiting);
        let speaks = next.shown() != Target::Hidden;
        if speaks && let Some(latest) = waiting.last() {
            self.said.clone_from(latest);
        }
        let next = match self.voice {
            Voice::Notification => next,
            Voice::LiveRegion => next.with_news(&self.said),
        };
        let mut out = changes(&self.tree, &next);
        self.tree = Arc::new(next);
        if speaks {
            out.extend(waiting.into_iter().map(Change::Announce));
        }
        out
    }

    /// Takes a tree without telling anyone what changed: a screen reader
    /// that asks for it for the first time is about to read all of it.
    pub fn adopt(&mut self, tree: Tree) {
        self.tree = Arc::new(tree);
    }

    /// Forgets the tree and what waited to be said: nobody was there to
    /// be told. The next frame is reported as a panel that just appeared.
    pub fn forget(&mut self) {
        self.adopt(Tree::hidden());
        self.waiting.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::testing::{SAVE, open, page};

    fn announcements(changes: &[Change]) -> Vec<&str> {
        changes
            .iter()
            .filter_map(|change| match change {
                Change::Announce(words) => Some(words.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_first_frame_is_a_panel_that_appeared() {
        let mut feed = Feed::new(Voice::Notification);
        let changes = feed.advance(open(&page()));
        assert_eq!(changes, [Change::Structure(None), Change::Name(None)]);
        assert!(feed.tree().node(SAVE).is_some());
        assert_eq!(feed.advance(open(&page())), []);
    }

    #[test]
    fn what_a_page_asks_for_is_said_once_with_the_next_frame() {
        let mut feed = Feed::new(Voice::Notification);
        feed.advance(open(&page()));
        feed.announce("  Gekopieerd ");
        feed.announce("Gekopieerd");
        feed.announce("");
        let changes = feed.advance(open(&page()));
        assert_eq!(changes, [Change::Announce("Gekopieerd".to_owned())]);
        assert_eq!(feed.advance(open(&page())), []);
    }

    #[test]
    fn only_the_latest_announcements_are_kept() {
        let mut feed = Feed::new(Voice::Notification);
        feed.advance(open(&page()));
        for number in 0..ANNOUNCEMENTS_MOST + 2 {
            feed.announce(&format!("bericht {number}"));
        }
        let changes = feed.advance(open(&page()));
        let said = announcements(&changes);
        assert_eq!(said.len(), ANNOUNCEMENTS_MOST);
        assert_eq!(said.first(), Some(&"bericht 2"));
        let last = format!("bericht {}", ANNOUNCEMENTS_MOST + 1);
        assert_eq!(said.last(), Some(&last.as_str()));
    }

    #[test]
    fn a_hidden_panel_says_nothing_and_does_not_save_it_for_later() {
        let mut feed = Feed::new(Voice::Notification);
        feed.announce("Gekopieerd");
        assert_eq!(feed.advance(Tree::hidden()), []);
        let changes = feed.advance(open(&page()));
        assert!(announcements(&changes).is_empty());
    }

    #[test]
    fn without_notifications_the_news_is_the_name_of_a_node() {
        let mut feed = Feed::new(Voice::LiveRegion);
        feed.advance(open(&page()));
        let news = feed.tree().node(Tree::NEWS).cloned().unwrap();
        assert!(news.live && news.name.is_empty());
        feed.announce("Gekopieerd");
        let changes = feed.advance(open(&page()));
        // The name of the node changes, and the announcement says so.
        assert_eq!(
            changes,
            [
                Change::Name(Some(Tree::NEWS)),
                Change::Announce("Gekopieerd".to_owned())
            ]
        );
        // The node keeps its words, so the tree stays as it is.
        assert_eq!(feed.advance(open(&page())), []);
        assert_eq!(feed.tree().node(Tree::NEWS).unwrap().name, "Gekopieerd");
    }

    #[test]
    fn with_notifications_the_tree_has_no_news_node() {
        let mut feed = Feed::new(Voice::Notification);
        feed.announce("Gekopieerd");
        feed.advance(open(&page()));
        assert!(feed.tree().node(Tree::NEWS).is_none());
    }

    #[test]
    fn a_forgotten_tree_is_reported_anew() {
        let mut feed = Feed::new(Voice::Notification);
        feed.advance(open(&page()));
        feed.announce("Gekopieerd");
        feed.forget();
        assert_eq!(feed.tree().nodes().len(), 0);
        let changes = feed.advance(open(&page()));
        assert_eq!(changes.first(), Some(&Change::Structure(None)));
        assert!(announcements(&changes).is_empty());
    }

    #[test]
    fn an_adopted_tree_is_not_reported() {
        let mut feed = Feed::new(Voice::Notification);
        feed.adopt(open(&page()));
        assert!(feed.tree().node(SAVE).is_some());
        assert_eq!(feed.advance(open(&page())), []);
    }
}
