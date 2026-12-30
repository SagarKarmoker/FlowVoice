//! The text processor: what happens between "the ASR said this" and "this gets typed into the app".
//!
//! Three modes, as in the FlowVoice architecture:
//! - [`Mode::Exact`] — the recognizer's words untouched (whitespace normalized). For terminals, code and editors,
//!   where anything clever is a bug.
//! - [`Mode::Refine`] — drops fillers, applies spoken punctuation and commands ("new paragraph", "scratch that"),
//!   capitalizes sentence starts and tidies spacing. Bengali has no letter case, so its rules are punctuation only.
//! - The **Dictionary** is not a mode: it runs earlier, inside the recognizer (`tinyasr` context biasing, fed by
//!   `Engine::set_phrases`), plus the word replacements applied last here ([`Processor::with_replacements`]).
//!
//! The rules are deliberately conservative: dictation is an input method, and a silent "smart" rewrite is worse than
//! an extra word. Anything needing judgement belongs in a later LLM pass, not here.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    Exact,
    #[default]
    Refine,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Exact => "exact",
            Mode::Refine => "refine",
        }
    }

    pub fn parse(s: &str) -> Mode {
        match s.trim().to_ascii_lowercase().as_str() {
            "exact" | "raw" => Mode::Exact,
            _ => Mode::Refine,
        }
    }
}

/// A spoken phrase and what it turns into.
struct Rule {
    phrase: &'static str,
    replacement: &'static str,
}

const RULES: &[Rule] = &[
    // English
    Rule { phrase: "comma", replacement: ",", },
    Rule { phrase: "period", replacement: ".", },
    Rule { phrase: "full stop", replacement: ".", },
    Rule { phrase: "question mark", replacement: "?", },
    Rule { phrase: "exclamation mark", replacement: "!", },
    Rule { phrase: "exclamation point", replacement: "!", },
    Rule { phrase: "colon", replacement: ":", },
    Rule { phrase: "semicolon", replacement: ";", },
    Rule { phrase: "new line", replacement: "\n", },
    Rule { phrase: "newline", replacement: "\n", },
    Rule { phrase: "new paragraph", replacement: "\n\n", },
    Rule { phrase: "next paragraph", replacement: "\n\n", },
    // Bengali (and the shared danda)
    Rule { phrase: "কমা", replacement: ",", },
    Rule { phrase: "দাঁড়ি", replacement: "।", },
    Rule { phrase: "পূর্ণচ্ছেদ", replacement: "।", },
    Rule { phrase: "প্রশ্নচিহ্ন", replacement: "?", },
    Rule { phrase: "প্রশ্নবোধক চিহ্ন", replacement: "?", },
    Rule { phrase: "বিস্ময়চিহ্ন", replacement: "!", },
    Rule { phrase: "নতুন লাইন", replacement: "\n", },
    Rule { phrase: "নতুন প্যারা", replacement: "\n\n", },
    Rule { phrase: "নতুন অনুচ্ছেদ", replacement: "\n\n", },
];

/// Filler words dropped in Refine mode.
const FILLERS: &[&str] = &["um", "umm", "uh", "uhh", "er", "erm", "hmm", "hm", "ah", "eh", "মানে", "উম", "আহ"];

/// "take that back" commands, longest first.
const SCRATCH: &[&str] = &["scratch that", "delete that sentence", "বাতিল করো", "মুছে ফেলো"];

/// Word characters for the dictionary and for fillers. Combining marks count: in Bengali the vowel signs
/// (`\u{9cb}` and friends) are not alphanumeric, and without them no word would ever match.
fn is_word_char(c: char) -> bool {
    if c.is_ascii() {
        return c.is_alphanumeric() || c == '_' || c == '\'';
    }
    !c.is_whitespace() && !matches!(c, '\u{964}' | '\u{965}' | '\u{2019}' | '\u{201c}' | '\u{201d}' | '\u{2026}' | '\u{2014}')
}

fn is_glued(ch: char) -> bool {
    matches!(ch, ',' | '.' | '!' | '?' | ':' | ';' | '।' | ')')
}

fn ends_sentence(word: &str) -> bool {
    word.trim_end().ends_with(['.', '!', '?', '।'])
}

/// Post-processing for one dictation.
pub struct Processor {
    mode: Mode,
    replacements: Vec<(String, String)>,
    /// Capitalize sentence starts (Refine mode; does nothing for scripts without case).
    pub capitalize: bool,
}

impl Default for Processor {
    fn default() -> Self {
        Processor { mode: Mode::Refine, replacements: Vec::new(), capitalize: true }
    }
}

impl Processor {
    pub fn new(mode: Mode) -> Processor {
        Processor { mode, ..Default::default() }
    }

    /// Wrong -> right pairs applied last, matched as whole words, case-insensitively. This is the half of the
    /// dictionary that context biasing cannot fix: a name the model has no token for at all.
    pub fn with_replacements(mut self, replacements: Vec<(String, String)>) -> Processor {
        self.replacements = replacements
            .into_iter()
            .filter(|(from, _)| !from.trim().is_empty())
            .map(|(from, to)| (from.trim().to_lowercase(), to))
            .collect();
        self
    }

    /// Run the full pipeline on one dictation's text.
    pub fn process(&self, text: &str) -> String {
        let text = match self.mode {
            Mode::Exact => compact(text),
            Mode::Refine => refine(text, self.capitalize),
        };
        self.apply_replacements(&text)
    }

    fn apply_replacements(&self, text: &str) -> String {
        if self.replacements.is_empty() {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut word = String::new();
        for ch in text.chars() {
            if is_word_char(ch) {
                word.push(ch);
                continue;
            }
            push_replaced(&mut out, &word, &self.replacements);
            word.clear();
            out.push(ch);
        }
        push_replaced(&mut out, &word, &self.replacements);
        out
    }
}

fn push_replaced(out: &mut String, word: &str, replacements: &[(String, String)]) {
    if word.is_empty() {
        return;
    }
    let lower = word.to_lowercase();
    match replacements.iter().find(|(from, _)| *from == lower) {
        Some((_, to)) => out.push_str(to),
        None => out.push_str(word),
    }
}

/// What the joined text is made of.
enum Piece {
    Word(String),
    Mark(&'static str),
}

/// Whitespace normalization that keeps line breaks: single spaces between words, no stray space before punctuation,
/// no more than one blank line.
fn compact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    let mut newlines = 0;
    for ch in text.trim().chars() {
        // `text.trim()` above means the first character is never a break, so no leading-newline guard is needed.
        if ch == '\n' {
            newlines += 1;
            if newlines <= 2 {
                out.push('\n'); // at most one blank line
            }
            pending_space = false;
            continue;
        }
        newlines = 0;
        if ch.is_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space && !out.is_empty() && !out.ends_with('\n') && !is_glued(ch) {
            out.push(' ');
        }
        pending_space = false;
        out.push(ch);
    }
    out
}

fn refine(text: &str, capitalize: bool) -> String {
    let mut pieces = Vec::new();
    let mut written = false;
    let mut blanks = 0usize;

    for line in text.split('\n') {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            blanks += 1;
            continue;
        }
        if written {
            // One empty line in the source is a line break, more make a paragraph.
            pieces.push(Piece::Mark(if blanks + 1 >= 2 { "\n\n" } else { "\n" }));
        }
        written = true;
        blanks = 0;

        let mut i = 0;
        while i < words.len() {
            match match_rule(&words[i..]) {
                Some((rule, used)) => {
                    pieces.push(Piece::Mark(rule.replacement));
                    i += used;
                }
                None => {
                    if !is_filler(words[i]) {
                        pieces.push(Piece::Word(words[i].to_string()));
                    }
                    i += 1;
                }
            }
        }
    }
    scratch(&mut pieces);

    let joined = join(&pieces);
    let joined = if capitalize { capitalize_sentences(&joined) } else { joined };
    compact(&joined)
}

/// The first spoken phrase that matches at the front of `words` (the table lists longer phrases first,
/// `new paragraph` before any single word that could shadow it).
fn match_rule(words: &[&str]) -> Option<(&'static Rule, usize)> {
    RULES.iter().find_map(|rule| {
        let phrase: Vec<&str> = rule.phrase.split_whitespace().collect();
        let same = phrase.len() <= words.len()
            && phrase.iter().zip(words).all(|(a, b)| a.to_lowercase() == b.to_lowercase());
        same.then_some((rule, phrase.len()))
    })
}

/// Drop a trailing "scratch that": the command words and the sentence it refers to.
fn scratch(pieces: &mut Vec<Piece>) {
    trim_marks(pieces);
    let mut tail: Vec<String> = Vec::new();
    let mut idx = pieces.len();
    while idx > 0 {
        idx -= 1;
        match &pieces[idx] {
            Piece::Word(w) => tail.insert(0, w.to_lowercase()),
            Piece::Mark(_) => break,
        }
    }
    if tail.is_empty() {
        return;
    }
    for cmd in SCRATCH {
        let cmd_words: Vec<String> = cmd.split_whitespace().map(str::to_lowercase).collect();
        if tail.len() >= cmd_words.len() && tail[tail.len() - cmd_words.len()..] == cmd_words[..] {
            let keep = tail.len() - cmd_words.len();
            // The sentence the command refers to is the last one left: everything after the previous sentence end.
            let prev_end = tail[..keep.saturating_sub(1)]
                .iter()
                .rposition(|w| ends_sentence(w))
                .map_or(0, |i| i + 1);
            // The words of that sentence are the last `drop_words` pieces (the tail holds no marks: it stopped at
            // the last one), followed by the command words themselves.
            for _ in 0..keep - prev_end + cmd_words.len() {
                pieces.pop();
            }
            trim_marks(pieces);
            return;
        }
    }
}

/// Trailing line breaks are noise until something is written after them.
fn trim_marks(pieces: &mut Vec<Piece>) {
    while matches!(pieces.last(), Some(Piece::Mark("\n"))) {
        pieces.pop();
    }
}

fn join(pieces: &[Piece]) -> String {
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Piece::Word(word) => {
                let glued = word.chars().next().is_some_and(is_glued);
                if !out.is_empty() && !out.ends_with(['\n', ' ']) && !glued {
                    out.push(' ');
                }
                out.push_str(word);
            }
            Piece::Mark(text) if *text == "\n" || *text == "\n\n" => {
                // Consecutive breaks add up: one `new line` is a line break, two make a blank line.
                let mut existing = 0;
                while out.ends_with('\n') {
                    out.pop();
                    existing += 1;
                }
                for _ in 0..(existing + text.len()).min(2) {
                    out.push('\n');
                }
            }
            // An inline mark (`,` `.` `।`): it hugs the word before it.
            Piece::Mark(text) => out.push_str(text),
        }
    }
    out
}

fn is_filler(word: &str) -> bool {
    let bare = word.trim_matches(|c: char| !is_word_char(c)).to_lowercase();
    FILLERS.contains(&bare.as_str())
}

/// "hello. how are you" -> "Hello. How are you"
fn capitalize_sentences(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_start = true;
    for ch in text.chars() {
        if at_start && ch.is_alphabetic() {
            out.extend(ch.to_uppercase());
            at_start = false;
            continue;
        }
        out.push(ch);
        if matches!(ch, '.' | '!' | '?' | '\n' | '।') {
            at_start = true;
        } else if !ch.is_whitespace() && !is_glued(ch) {
            at_start = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refine_it(s: &str) -> String {
        Processor::new(Mode::Refine).process(s)
    }

    #[test]
    fn exact_keeps_words_and_fillers() {
        let p = Processor::new(Mode::Exact);
        assert_eq!(p.process("  um, hello   world  "), "um, hello world");
        assert_eq!(p.process("line one\nline two"), "line one\nline two");
    }

    #[test]
    fn drops_fillers() {
        assert_eq!(refine_it("um so i was uh going"), "So i was going");
        assert_eq!(refine_it("আমি মানে বলছি"), "আমি বলছি");
    }

    #[test]
    fn spoken_punctuation_glues() {
        assert_eq!(refine_it("hello comma world period"), "Hello, world.");
        assert_eq!(refine_it("প্রথম কমা দ্বিতীয় দাঁড়ি"), "প্রথম, দ্বিতীয়।");
        assert_eq!(refine_it("who question mark"), "Who?");
    }

    #[test]
    fn spoken_newlines() {
        assert_eq!(refine_it("first line new paragraph second"), "First line\n\nSecond");
        assert_eq!(refine_it("প্রথম নতুন লাইন দ্বিতীয়"), "প্রথম\nদ্বিতীয়");
        assert_eq!(refine_it("trailing new line"), "Trailing");
    }

    #[test]
    fn scratch_removes_last_sentence() {
        assert_eq!(refine_it("One sentence. Two sentences. scratch that"), "One sentence.");
        assert_eq!(refine_it("Only one. scratch that"), "");
        assert_eq!(refine_it("a b. c d. বাতিল করো"), "A b.");
    }

    #[test]
    fn capitalization_can_be_switched_off() {
        let processor = Processor { capitalize: false, ..Processor::new(Mode::Refine) };
        assert_eq!(processor.process("hello there. how are you?"), "hello there. how are you?");
    }

    #[test]
    fn capitalize_after_sentence_end() {
        assert_eq!(refine_it("hello there. how are you? fine"), "Hello there. How are you? Fine");
    }

    #[test]
    fn replacements_are_word_exact() {
        let p = Processor::new(Mode::Refine).with_replacements(vec![
            ("flowvoice".into(), "FlowVoice".into()),
            ("ফ্লোভেস".into(), "ফ্লোভয়েস".into()),
        ]);
        assert_eq!(p.process("use flowvoice flowvoices"), "Use FlowVoice flowvoices");
        assert_eq!(p.process("ফ্লোভেস আমার"), "ফ্লোভয়েস আমার");
    }

    #[test]
    fn mode_names_round_trip() {
        assert_eq!(Mode::Exact.as_str(), "exact");
        assert_eq!(Mode::Refine.as_str(), "refine");
        assert_eq!(Mode::parse(Mode::Exact.as_str()), Mode::Exact);
    }

    #[test]
    fn blank_lines_and_leading_breaks() {
        assert_eq!(refine_it("\n\nhello"), "Hello");
        assert_eq!(refine_it("hello\n\n\n\nworld"), "Hello\n\nWorld");
        assert_eq!(refine_it("hello   \nworld"), "Hello\nWorld");
        assert_eq!(refine_it("hello new line new line world"), "Hello\n\nWorld");
        assert_eq!(refine_it("hello, new line world"), "Hello,\nWorld");
    }

    #[test]
    fn exact_mode_tidies_line_breaks() {
        let p = Processor::new(Mode::Exact);
        assert_eq!(p.process("a   \nb"), "a\nb");
        assert_eq!(p.process("a \n\n\n\n\n b"), "a\n\nb");
        assert_eq!(p.process("  \n\n a"), "a");
        assert_eq!(p.process("hello \n  "), "hello");
        assert_eq!(p.process(""), "");
    }

    #[test]
    fn punctuation_at_the_start_has_no_word_before_it() {
        assert_eq!(refine_it(", hello"), ", Hello");
        let p = Processor::new(Mode::Exact);
        assert_eq!(p.process(", hello"), ", hello");
    }

    #[test]
    fn replacements_keep_punctuation_and_ignore_empty_pairs() {
        let p = Processor::new(Mode::Refine)
            .with_replacements(vec![("  ".into(), "ignored".into()), ("quilter".into(), "Quilter".into())]);
        assert_eq!(p.process("mr quilter, quilter!"), "Mr Quilter, Quilter!");
    }

    #[test]
    fn dictionary_words_survive_combining_marks() {
        // Bengali vowel signs are combining marks: the word splitter must not cut them in half.
        let p = Processor::new(Mode::Exact).with_replacements(vec![("বাংলা".into(), "বাংলা-ভাষা".into())]);
        assert_eq!(p.process("আমি বাংলা বলি"), "আমি বাংলা-ভাষা বলি");
    }

    #[test]
    fn mode_parsing() {
        assert_eq!(Mode::parse("Exact"), Mode::Exact);
        assert_eq!(Mode::parse("refine"), Mode::Refine);
        assert_eq!(Mode::parse("anything else"), Mode::Refine);
    }
}