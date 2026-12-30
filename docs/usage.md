# Using FlowVoice

## The four ways to start a dictation

| | How | When it is the right one |
| --- | --- | --- |
| Menu / desktop icon | click FlowVoice | first run, or to reach settings |
| Tray icon | right click → *Start dictation*, or left click → *Open FlowVoice* | when the widget is hidden |
| Widget button | **Talk** / **Insert** in the floating card | mouse-driven, or when the shortcut is taken by another app |
| Global shortcut | hold **Alt+Space** (default) | everyday dictation |

The shortcut is configurable in Preferences. Two behaviours:

- **Hold to talk** (default): press, speak, release → the text is inserted. End-of-turn is used to insert early when
  you pause *and* the model is confident the sentence ended.
- **Press to toggle**: press to start, press again to stop. Better for long paragraphs and for people who need the
  keyboard for something else while dictating.

The shortcut must include Ctrl, Alt, or Super. If the app fails to register it (another app owns the combination),
Preferences shows the error and keeps the old shortcut.

## The floating widget

```
┌───────────────────────────────────────────────┐
│ [(|||)]  বাংলা            [ Insert ]          │  language badge · waveform · action
│ আমি আমার কম্পিউটারে বাংলায় কথা বলতে চাই।       │  committed words (ink) + open words (grey)
│ listening · release to insert        3.4 s    │  state · duration
└───────────────────────────────────────────────┘
```

- The waveform animates only while audio is live; the card border turns amber while recording.
- The grey text at the end is the recognizer's open guess: it will be rewritten by the full-context pass. The ink
  text is final.
- `end of sentence · 93%` appears when the end-of-turn head is confident, which is when the app is willing to insert
  before you release.
- It is dragged by its card (`-webkit-app-region: drag`), sits bottom-centre, 96 px above the bottom edge, and hides
  itself 0.9 s after insertion unless *Hide the floating widget when idle* is off.

## Modes

- **Exact** — the recognizer's words, only whitespace tidied. For terminals, code, editors, anything where a helpful
  rewrite is a bug.
- **Refine** — drops fillers, applies spoken punctuation and commands, fixes sentence case, respects the dictionary.
  Details and the full command table: [text-processing.md](text-processing.md).

**Both run at the same time.** There is nothing to switch between dictations: before each one the app looks at the
focused window's title and picks the processor that fits it.

| The window you are typing in | Processor |
| --- | --- |
| a shell — `terminal`, `console`, `kitty`, `alacritty`, `wezterm`, `xterm`, `tmux`, `zsh`, `bash`, `fish`, `pwsh`, `powershell` | Exact |
| an editor or IDE — `vim`, `nvim`, `emacs`, `nano`, `helix`, `micro`, `code`, `zed`, `sublime`, `intellij`, `pycharm`, `webstorm`, `goland`, `clion`, `android studio`, `xcode`, … | Exact |
| anything else — a browser, a chat box, a mail composer, nothing focused | Refine |

Words are matched whole from the title, so `Fisher Price — website` stays prose and `~/src — fish` is a shell. If a
title mentions both, the shell wins: the command is the thing being typed.

Turn the rule off in **Preferences → Choose the processor from the window**, or from the Dictation tab, where *Pin
Exact* / *Pin Refine* fix one processor for every app and *Route by window* brings the rule back. History records the
mode each entry actually used, so a refined sentence and an exact command sit side by side in the same list.

## Language

- **Auto** (default): `tinylid` decides between English and Bengali from the first second of speech.
- **English** / **বাংলা**: pin it. Faster start, no chance of a mis-decision, and the right choice if you are
  dictating one language only.

One dictation is one language. Switching mid-sentence starts a new sentence.

## Dictionary

Two mechanisms in the Dictionary tab:

1. **Phrases** — one name/brand per line, applied to every dictation in both languages. This is context biasing
   inside the recognizer, the stronger of the two. `ফ্লোভয়েস`, `FlowVoice`, `Shubhankar`, `ChatGPT` are good examples.
   *Push harder* raises the bias strength (0 = tinyasr's default; 3–5 for stubborn words).
2. **Replacements** — whole-word, case-insensitive rewrites applied after recognition, for words the model has no
   token for at all. `ফ্লোভেস → ফ্লোভয়েস` is the shipped example, from the benchmark clip.

Phrases take priority over the focused-window context when both are set.

## History

Every dictation that produced text is stored with its language, mode, duration, the app title it went into, the
method used, and both the raw and the final text. Copy any entry again, delete one, clear all, or cap the list in
Preferences. The file is plain JSON in the app config directory; nothing is uploaded.

## Preferences

| Setting | Effect |
| --- | --- |
| Shortcut + mode | as above |
| Insert automatically when I stop | off = copy to clipboard only |
| Type characters instead of pasting | for apps that ignore synthetic Ctrl+V (some terminals, games, VMs) |
| Put my clipboard back afterwards | restores your previous clipboard ~0.2 s after pasting |
| Use the focused window as context | reads the window title before speaking and biases rare words toward it |
| Hide the floating widget when idle | widget appears only while dictating |
| History limit | 10–5000 entries |

The Preferences tab also reports what the machine can actually do: clipboard available, which program sends the
paste keystroke, which types text, and whether the window title can be read. If it says *no paste tool*, install
`xdotool`/`ydotool`/`wtype` (see [platform-integration.md](platform-integration.md)).

## Keyboard-free workflow

1. `Alt+Space`, speak, release → text appears where you were typing.
2. `Alt+Space`, say "new paragraph", speak → paragraph break honored by Refine mode.
3. Say "scratch that" (or "বাতিল করো") at the end → the last sentence is dropped before inserting.