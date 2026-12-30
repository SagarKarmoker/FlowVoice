//! tinyasr events -> text you can show and insert.

use tinyasr::{Event, Word};

/// Join words: a space between them unless the model marks the word as glued (`join`, e.g. Khmer syllables and
/// Chinese characters), or unless the word itself starts with whitespace/newlines from `tinypar`.
pub fn join_words(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        let glued = w.join || w.text.starts_with(['\n', ' ']) || s.is_empty();
        if !glued {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s
}

/// The text of one dictation: final words (never change) plus what is still open.
#[derive(Default, Clone, Debug)]
pub struct Transcript {
    committed: Vec<Word>,
    open: Vec<Word>,
    tail: Vec<Word>,
    eou: Option<f32>,
}

impl Transcript {
    pub fn new() -> Transcript {
        Transcript::default()
    }

    pub fn apply(&mut self, events: &[Event]) {
        for e in events {
            match e {
                Event::Commit(words) => {
                    self.committed.extend(words.iter().cloned());
                    self.open.clear();
                    self.tail.clear();
                }
                Event::Replace(words) => {
                    self.committed = words.clone();
                    self.open.clear();
                    self.tail.clear();
                }
                Event::Partial { open, tail } => {
                    self.open = open.clone();
                    self.tail = tail.clone();
                }
                Event::Eou { p, .. } => self.eou = Some(*p),
            }
        }
    }

    /// Words that will not change any more.
    pub fn committed(&self) -> String {
        join_words(&self.committed)
    }

    /// Committed words followed by the open ones: repaint this on every update.
    pub fn live(&self) -> String {
        let mut words = self.committed.clone();
        words.extend(self.open.iter().cloned());
        words.extend(self.tail.iter().cloned());
        join_words(&words)
    }

    /// P(the speaker has finished the sentence) at the last pause.
    pub fn eou(&self) -> Option<f32> {
        self.eou
    }

    pub fn is_empty(&self) -> bool {
        self.committed.is_empty() && self.open.is_empty() && self.tail.is_empty()
    }

    /// Number of final words so far.
    pub fn committed_len(&self) -> usize {
        self.committed.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word { text: text.to_string(), start: 0.0, end: 0.1, join }
    }

    #[test]
    fn joins_with_spaces_unless_glued() {
        assert_eq!(join_words(&[word("Hello,", false), word("world.", false)]), "Hello, world.");
        assert_eq!(join_words(&[word("你好", true), word("世界", true)]), "你好世界");
        assert_eq!(join_words(&[word("\nnew paragraph", false)]), "\nnew paragraph");
        assert_eq!(join_words(&[]), "");
    }

    #[test]
    fn commit_partial_replace_eou() {
        let mut transcript = Transcript::new();
        transcript.apply(&[Event::Commit(vec![word("One", false)])]);
        assert_eq!(transcript.committed(), "One");
        assert_eq!(transcript.committed_len(), 1);

        transcript.apply(&[Event::Partial { open: vec![word("two", false)], tail: vec![word("three", false)] }]);
        assert_eq!(transcript.live(), "One two three");
        assert_eq!(transcript.committed(), "One");

        transcript.apply(&[Event::Eou { at: 1.5, p: 0.82 }]);
        assert_eq!(transcript.eou(), Some(0.82));

        transcript.apply(&[Event::Commit(vec![word("two.", false)]), Event::Commit(vec![word("Three.", false)])]);
        assert_eq!(transcript.committed(), "One two. Three.");
        assert_eq!(transcript.live(), "One two. Three.");

        // tinypar rewrites the whole text at finish.
        transcript.apply(&[Event::Replace(vec![word("All", false), word("new.", false)])]);
        assert_eq!(transcript.committed(), "All new.");
        assert!(transcript.is_empty() == false);
    }
}
