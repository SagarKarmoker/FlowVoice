# Text processing

Between the recognizer's words and the text that appears in your app there are three things: a **mode**, the
**dictionary**, and — later — an optional LLM pass. This page is the reference for the first two.

```
tinyasr words → Mode (Exact | Refine) → dictionary replacements → insertion
```

Which mode runs is decided per dictation, from the focused window's title: shells and editors get Exact, everything
else gets Refine, so both are active in a single session (`logic::mode_for`). Pin one in Preferences to override.

The processor lives in `crates/flowvoice-refine`; it is pure (text in, text out) and covered by unit tests.

## Modes

### Exact

Whitespace only: runs of spaces become one, spaces before punctuation are removed, more than one blank line
collapses. Words, fillers and casing are exactly what the recognizer produced.

Use it for terminals, code editors, commit messages, anything where an automatic "helpful" rewrite is a bug.

```text
input:   "  um, hello   world\n\n\n\nsecond line  "
exact:   "um, hello world\n\nsecond line"
```

### Refine

Five rules, applied in this order:

1. **Scratch-that** — if the dictation ends with `scratch that`, `delete that sentence`, `বাতিল করো` or
   `মুছে ফেলো`, that command and the sentence it refers to are dropped.
2. **Spoken punctuation** — whole-word phrases become marks (table below).
3. **Fillers** — standalone `um`, `umm`, `uh`, `uhh`, `er`, `erm`, `hmm`, `hm`, `ah`, `eh`, `মানে`, `উম`, `আহ` are
   removed. Nothing else is removed: `like`, `you know`, `মানে` inside a sentence are left alone unless they are a
   standalone word from that list.
4. **Capitalization** — the first letter after the start, `.`, `!`, `?`, `।` or a line break is uppercased. Bengali
   has no letter case, so this rule is a no-op there.
5. **Tidy** — spacing around marks, single spaces, at most one blank line, no trailing whitespace.

Spoken punctuation:

| English | becomes | Bengali | becomes |
| --- | --- | --- | --- |
| `comma` | `,` | `কমা` | `,` |
| `period`, `full stop` | `.` | `দাঁড়ি`, `পূর্ণচ্ছেদ` | `।` |
| `question mark` | `?` | `প্রশ্নচিহ্ন`, `প্রশ্নবোধক চিহ্ন` | `?` |
| `exclamation mark`, `exclamation point` | `!` | `বিস্ময়চিহ্ন` | `!` |
| `colon` | `:` | — | — |
| `semicolon` | `;` | — | — |
| `new line`, `newline` | line break | `নতুন লাইন` | line break |
| `new paragraph`, `next paragraph` | blank line | `নতুন প্যারা`, `নতুন অনুচ্ছেদ` | blank line |

Two consecutive `new line` commands make a blank line; three collapse to one. A blank line that came from `tinypar`
(paragraph segmentation) is preserved as a paragraph break.

```text
input:   "so um hello comma world period new paragraph second thought"
refine:  "So hello, world.\n\nSecond thought"
```

### When the mode is applied

At **insertion time**, on the final text — not while you speak. The widget shows what the recognizer wrote; the mode
shapes what lands in the app. That keeps the live view honest, and it is why the mode can be picked from the window
the text is going into: nothing has been rewritten yet when the choice is made.

## Dictionary

Two mechanisms, deliberately different:

### Phrases (context biasing, inside the recognizer)

`settings.phrases` → `tinylib::Session::set_context_phrases`. The decoder is biased toward those words *while it
decodes*, which is why it can fix a word the model would otherwise never produce (`ফ্লোভয়েস`, `FlowVoice`,
`Shubhankar`, product names, code identifiers).

- One word or short phrase per line.
- Applies to both languages.
- Strength: `score` (`0` = tinyasr's default 1.5, try 3–5 for stubborn words). Higher pushes harder and slightly
  increases the chance of a false positive.
- Common words the model already knows as a single token are filtered out upstream, so a long list of ordinary words
  changes nothing.

The focused window's title is the fallback context when no phrases are set: `Message to Rahim - Slack` biases toward
*Rahim*. One context graph at a time, so phrases win.

### Replacements (after recognition)

Whole-word, case-insensitive rewrites applied last, as `heard → wanted` pairs. This is for what biasing cannot fix:
a word the model has no token for at all, a spelling you always want changed, an acronym's casing.

```text
phrases:       ফ্লোভয়েস, FlowVoice, Shubhankar
replacements:  ফ্লোভেস → ফ্লোভয়েস, flowvoice → FlowVoice, chat gpt → ChatGPT
```

Word boundaries are respected: replacing `flow` does not touch `flowchart`. Combining marks count as part of a word,
which is what makes Bengali replacements work at all.

## Why this order

- Biasing first, because a decoder that is steered is more accurate than a string that is rewritten.
- Replacements last, because they are deterministic and should not interfere with the model's own decisions.
- Nothing "smart" beyond these rules: no synonym substitution, no grammar rewriting, no tone matching. That is the
  LLM pass in [roadmap.md](roadmap.md), which is opt-in by design — a silent rewrite of what the user said is worse
  than an extra "um".

## Tests

```bash
cargo test -p flowvoice-refine       # 15 tests: every rule above, in both languages
./scripts/test.sh refine             # same, through the workspace helper
```

The rule tables are data (`RULES`, `FILLERS`, `SCRATCH`), so adding a phrase means adding a row and a test — the
coverage gate keeps the two in sync.