//! OS integration: put the finished text into whatever app has focus.
//!
//! Every operating system has a different way in, and every one of them can be unavailable:
//! - Clipboard: `arboard`, works on X11, Wayland, macOS and Windows with no extra install.
//! - Paste keystroke: `xdotool` / `ydotool` / `wtype` on Linux, `osascript` on macOS, PowerShell `SendKeys` on
//!   Windows. The first one present wins; [`caps`] reports what is actually available so the UI can say so.
//! - Typing: same tools, when paste is blocked (some terminals and games ignore synthetic Ctrl+V).
//!
//! This module is the *decision* half: which command to run, in what order, and what to do when it fails. The
//! commands themselves live in [`system`], so the logic here is tested with a fake machine.

pub mod system;

use serde::Serialize;

/// What this machine can do right now.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Caps {
    /// Clipboard access works.
    pub clipboard: bool,
    /// Program used to send the paste keystroke.
    pub paste: Option<String>,
    /// Program used to type text directly.
    pub type_text: Option<String>,
    /// Program that can name the focused window.
    pub focused_app: Option<String>,
    /// Short OS-level advice for the settings UI.
    pub note: String,
}

/// The way the text reached the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Clipboard set, paste keystroke sent.
    Paste,
    /// Characters typed one by one.
    Typed,
    /// Only copied to the clipboard; the user pastes.
    Clipboard,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Paste => "paste",
            Method::Typed => "typed",
            Method::Clipboard => "clipboard",
        }
    }
}

/// One program invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: &'static str,
    pub args: Vec<String>,
    /// What this is for: `paste`, `type`, `focus`.
    pub label: &'static str,
}

impl Command {
    fn new(program: &'static str, args: &[&str], label: &'static str) -> Command {
        Command { program, args: args.iter().map(|arg| (*arg).to_string()).collect(), label }
    }
}

/// The machine: what is installed, and how to run things. The real one is [`system::System`]; tests use a fake.
pub trait Effects {
    /// Is `program` on `PATH`?
    fn found(&self, program: &str) -> bool;
    fn clipboard_write(&self, text: &str) -> Result<(), String>;
    fn clipboard_read(&self) -> Option<String>;
    /// Run and wait. Errors carry the program's exit status.
    fn run(&self, command: &Command) -> Result<(), String>;
    /// Run and capture stdout.
    fn output(&self, command: &Command) -> Option<String>;
    fn sleep(&self, millis: u64);
}

/// What is available, and the advice that goes with it. `wayland`: the session is Wayland, which changes the advice.
pub fn caps_for(effects: &dyn Effects, wayland: bool) -> Caps {
    let mut caps = Caps { clipboard: effects.clipboard_read().is_some() || effects.clipboard_write("").is_ok(), ..Caps::default() };

    #[cfg(target_os = "linux")]
    {
        caps.paste = ["xdotool", "ydotool", "wtype"].into_iter().find(|p| effects.found(p)).map(str::to_string);
        caps.type_text = caps.paste.clone();
        caps.focused_app = effects.found("xdotool").then(|| "xdotool".to_string());
        caps.note = if caps.paste.is_none() {
            "Install xdotool (X11) or ydotool/wtype (Wayland) to let FlowVoice type into apps.".into()
        } else if wayland {
            "Wayland session: global shortcuts and typing depend on the compositor's portals.".into()
        } else {
            String::new()
        };
    }

    #[cfg(target_os = "macos")]
    {
        caps.paste = effects.found("osascript").then(|| "osascript".to_string());
        caps.type_text = caps.paste.clone();
        caps.focused_app = caps.paste.clone();
        caps.note = "Grant FlowVoice Accessibility (System Settings > Privacy & Security > Accessibility) to type.".into();
    }

    #[cfg(target_os = "windows")]
    {
        caps.paste = effects.found("powershell").then(|| "powershell".to_string());
        caps.type_text = caps.paste.clone();
        caps.focused_app = caps.paste.clone();
    }

    caps
}

/// The command that sends the paste keystroke, if any tool can.
pub fn paste_plan(effects: &dyn Effects) -> Option<Command> {
    #[cfg(target_os = "linux")]
    {
        if effects.found("xdotool") {
            return Some(Command::new("xdotool", &["key", "--clearmodifiers", "ctrl+v"], "paste"));
        }
        if effects.found("ydotool") {
            // 29 = KEY_LEFTCTRL, 47 = KEY_V
            return Some(Command::new("ydotool", &["key", "29:1", "47:1", "47:0", "29:0"], "paste"));
        }
        if effects.found("wtype") {
            return Some(Command::new("wtype", &["-M", "ctrl", "-k", "v", "-m", "ctrl"], "paste"));
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        effects.found("osascript").then(|| {
            Command::new(
                "osascript",
                &["-e", "tell application \"System Events\" to keystroke \"v\" using command down"],
                "paste",
            )
        })
    }

    #[cfg(target_os = "windows")]
    {
        effects.found("powershell").then(|| {
            Command::new(
                "powershell",
                &["-NoProfile", "-Command", "$s = New-Object -ComObject wscript.shell; $s.SendKeys('^v')"],
                "paste",
            )
        })
    }
}

/// The command that types `text` character by character, if any tool can.
pub fn type_plan(effects: &dyn Effects, text: &str) -> Option<Command> {
    #[cfg(target_os = "linux")]
    {
        if effects.found("xdotool") {
            return Some(Command::new("xdotool", &["type", "--clearmodifiers", "--delay", "0", "--", text], "type"));
        }
        if effects.found("ydotool") {
            return Some(Command::new("ydotool", &["type", "--key-delay", "0", text], "type"));
        }
        if effects.found("wtype") {
            return Some(Command::new("wtype", &["--", text], "type"));
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
        effects.found("osascript").then(|| {
            Command::new(
                "osascript",
                &["-e", &format!("tell application \"System Events\" to keystroke \"{escaped}\"")],
                "type",
            )
        })
    }

    #[cfg(target_os = "windows")]
    {
        let escaped = text.replace('\'', "''").replace('+', "{+}").replace('^', "{^}").replace('%', "{%}");
        effects.found("powershell").then(|| {
            Command::new(
                "powershell",
                &["-NoProfile", "-Command", &format!("$s = New-Object -ComObject wscript.shell; $s.SendKeys('{escaped}')")],
                "type",
            )
        })
    }
}

/// The command that prints the focused window's title, if any tool can.
pub fn focus_plan(effects: &dyn Effects) -> Option<Command> {
    #[cfg(target_os = "linux")]
    {
        effects
            .found("xdotool")
            .then(|| Command::new("xdotool", &["getactivewindow", "getwindowname"], "focus"))
    }

    #[cfg(target_os = "macos")]
    {
        effects.found("osascript").then(|| {
            Command::new(
                "osascript",
                &["-e", "tell application \"System Events\" to get name of first application process whose frontmost is true"],
                "focus",
            )
        })
    }

    #[cfg(target_os = "windows")]
    {
        effects.found("powershell").then(|| {
            Command::new(
                "powershell",
                &["-NoProfile", "-Command", "$(Get-Process | Where-Object {$_.MainWindowTitle} | Select-Object -First 1).MainWindowTitle"],
                "focus",
            )
        })
    }
}

/// Put `text` on the clipboard.
pub fn copy_with(effects: &dyn Effects, text: &str) -> Result<(), String> {
    effects.clipboard_write(text)
}

/// Send the paste keystroke to the focused app; returns the program that did it.
pub fn paste_with(effects: &dyn Effects) -> Result<String, String> {
    let command = paste_plan(effects).ok_or_else(|| {
        #[cfg(target_os = "linux")]
        {
            "no paste tool found: install xdotool (X11) or ydotool/wtype (Wayland)".to_string()
        }
        #[cfg(target_os = "macos")]
        {
            "osascript not found".to_string()
        }
        #[cfg(target_os = "windows")]
        {
            "powershell not found".to_string()
        }
    })?;
    effects.run(&command)?;
    Ok(command.program.to_string())
}

/// Type text character by character (slower, but works where paste is blocked).
pub fn type_with(effects: &dyn Effects, text: &str) -> Result<Method, String> {
    let command = type_plan(effects, text).ok_or_else(|| {
        #[cfg(target_os = "linux")]
        {
            "no typing tool found: install xdotool (X11) or ydotool/wtype (Wayland)".to_string()
        }
        #[cfg(target_os = "macos")]
        {
            "osascript not found".to_string()
        }
        #[cfg(target_os = "windows")]
        {
            "powershell not found".to_string()
        }
    })?;
    effects.run(&command)?;
    Ok(Method::Typed)
}

/// Insert `text` into the focused application.
///
/// `prefer_typing` skips the clipboard round-trip. Otherwise the previous clipboard text is restored shortly after
/// the paste, so FlowVoice does not eat what the user had copied.
pub fn insert_with(
    effects: &dyn Effects,
    text: &str,
    prefer_typing: bool,
    restore_clipboard: bool,
) -> Result<Method, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("nothing to insert".into());
    }
    if prefer_typing {
        return type_with(effects, text);
    }
    let previous = restore_clipboard.then(|| effects.clipboard_read()).flatten();
    copy_with(effects, text)?;
    effects.sleep(60);
    paste_with(effects)?;
    if let Some(previous) = previous {
        // Long enough for the app to have read the clipboard, short enough to be invisible.
        effects.sleep(220);
        effects.clipboard_write(&previous)?;
    }
    Ok(Method::Paste)
}

/// Title of the focused window, for context biasing (names in the title are usually names in the text).
pub fn focused_with(effects: &dyn Effects) -> Option<String> {
    let command = focus_plan(effects)?;
    let title = effects.output(&command)?.trim().to_string();
    (!title.is_empty()).then_some(title)
}

// The wrappers the apps call: the same logic, on the real machine.

/// What this machine can do right now.
pub fn caps() -> Caps {
    caps_for(&system::System, std::env::var_os("WAYLAND_DISPLAY").is_some())
}

/// Put `text` on the clipboard.
pub fn copy(text: &str) -> Result<(), String> {
    copy_with(&system::System, text)
}

/// Insert `text` into the focused application.
pub fn insert(text: &str, prefer_typing: bool, restore_clipboard: bool) -> Result<Method, String> {
    insert_with(&system::System, text, prefer_typing, restore_clipboard)
}

/// Title of the focused window.
pub fn focused_app() -> Option<String> {
    focused_with(&system::System)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        installed: Vec<&'static str>,
        clipboard: RefCell<Option<String>>,
        runs: RefCell<Vec<Command>>,
        output: Option<String>,
        fail_run: bool,
        fail_clipboard: bool,
        sleeps: RefCell<Vec<u64>>,
    }

    impl Fake {
        fn with(programs: &[&'static str]) -> Fake {
            Fake { installed: programs.to_vec(), ..Fake::default() }
        }
    }

    impl Effects for Fake {
        fn found(&self, program: &str) -> bool {
            self.installed.contains(&program)
        }

        fn clipboard_write(&self, text: &str) -> Result<(), String> {
            if self.fail_clipboard {
                return Err("clipboard unavailable".into());
            }
            *self.clipboard.borrow_mut() = Some(text.to_string());
            Ok(())
        }

        fn clipboard_read(&self) -> Option<String> {
            self.clipboard.borrow().clone()
        }

        fn run(&self, command: &Command) -> Result<(), String> {
            self.runs.borrow_mut().push(command.clone());
            if self.fail_run {
                return Err(format!("{} exited with 1", command.program));
            }
            Ok(())
        }

        fn output(&self, command: &Command) -> Option<String> {
            self.runs.borrow_mut().push(command.clone());
            self.output.clone()
        }

        fn sleep(&self, millis: u64) {
            self.sleeps.borrow_mut().push(millis);
        }
    }

    #[test]
    fn method_names() {
        assert_eq!(Method::Paste.as_str(), "paste");
        assert_eq!(Method::Typed.as_str(), "typed");
        assert_eq!(Method::Clipboard.as_str(), "clipboard");
    }

    #[test]
    fn caps_report_the_first_tool_available() {
        let caps = caps_for(&Fake::with(&["xdotool"]), false);
        assert!(caps.clipboard);
        assert!(caps.paste.is_some());
        assert!(caps.type_text.is_some());
        assert!(caps.focused_app.is_some());

        // ydotool alone: paste and typing yes, window title no (that needs xdotool).
        let caps = caps_for(&Fake::with(&["ydotool"]), true);
        assert_eq!(caps.paste.as_deref(), Some("ydotool"));
        assert!(caps.focused_app.is_none());
        assert!(caps.note.contains("Wayland"), "{}", caps.note);

        let caps = caps_for(&Fake::with(&[]), false);
        assert!(caps.paste.is_none());
        assert!(caps.note.contains("xdotool"));
    }

    #[test]
    fn paste_plan_prefers_xdotool_then_ydotool_then_wtype() {
        assert_eq!(paste_plan(&Fake::with(&["xdotool", "ydotool", "wtype"])).unwrap().program, "xdotool");
        assert_eq!(paste_plan(&Fake::with(&["ydotool", "wtype"])).unwrap().program, "ydotool");
        assert_eq!(paste_plan(&Fake::with(&["wtype"])).unwrap().program, "wtype");
        assert!(paste_plan(&Fake::with(&[])).is_none());
    }

    #[test]
    fn type_plan_carries_the_text() {
        let fake = Fake::with(&["xdotool", "ydotool", "wtype"]);
        assert_eq!(type_plan(&fake, "hello").unwrap().program, "xdotool");
        assert!(type_plan(&fake, "hello").unwrap().args.contains(&"hello".to_string()));
        assert_eq!(type_plan(&Fake::with(&["ydotool"]), "hi").unwrap().program, "ydotool");
        assert_eq!(type_plan(&Fake::with(&["wtype"]), "hi").unwrap().program, "wtype");
        assert!(type_plan(&Fake::with(&[]), "hi").is_none());
    }

    #[test]
    fn focus_plan_needs_a_tool() {
        assert_eq!(focus_plan(&Fake::with(&["xdotool"])).unwrap().args, vec!["getactivewindow", "getwindowname"]);
        assert!(focus_plan(&Fake::with(&[])).is_none());
    }

    #[test]
    fn paste_reports_the_program_and_its_error() {
        let fake = Fake::with(&["xdotool"]);
        assert_eq!(paste_with(&fake).unwrap(), "xdotool");
        assert_eq!(fake.runs.borrow().len(), 1);

        let fake = Fake::with(&[]);
        let error = paste_with(&fake).unwrap_err();
        assert!(error.contains("no paste tool found"), "{error}");

        let failing = Fake { fail_run: true, ..Fake::with(&["xdotool"]) };
        assert!(paste_with(&failing).is_err());
    }

    #[test]
    fn typing_reports_the_method_and_its_error() {
        let fake = Fake::with(&["xdotool"]);
        assert_eq!(type_with(&fake, "hello").unwrap(), Method::Typed);
        let fake = Fake::with(&[]);
        assert!(type_with(&fake, "hello").unwrap_err().contains("no typing tool found"));
        let failing = Fake { fail_run: true, ..Fake::with(&["xdotool"]) };
        assert!(type_with(&failing, "hello").is_err());
    }

    #[test]
    fn insert_pastes_and_restores_the_clipboard() {
        let fake = Fake::with(&["xdotool"]);
        *fake.clipboard.borrow_mut() = Some("previous".into());
        assert_eq!(insert_with(&fake, "  hello  ", false, true).unwrap(), Method::Paste);
        assert_eq!(fake.runs.borrow()[0].label, "paste");
        assert_eq!(fake.clipboard.borrow().as_deref(), Some("previous"));
        assert_eq!(*fake.sleeps.borrow(), vec![60, 220]);
    }

    #[test]
    fn insert_can_leave_the_clipboard_alone() {
        let fake = Fake::with(&["xdotool"]);
        *fake.clipboard.borrow_mut() = Some("previous".into());
        assert_eq!(insert_with(&fake, "hello", false, false).unwrap(), Method::Paste);
        assert_eq!(fake.clipboard.borrow().as_deref(), Some("hello"));
        assert_eq!(*fake.sleeps.borrow(), vec![60]);
    }

    #[test]
    fn insert_types_when_asked() {
        let fake = Fake::with(&["xdotool"]);
        assert_eq!(insert_with(&fake, "hello", true, true).unwrap(), Method::Typed);
        assert_eq!(fake.runs.borrow()[0].label, "type");
        assert!(fake.sleeps.borrow().is_empty());
    }

    #[test]
    fn insert_rejects_empty_text_and_clipboard_failures() {
        let fake = Fake::with(&["xdotool"]);
        assert_eq!(insert_with(&fake, "   ", false, false).unwrap_err(), "nothing to insert");

        let broken = Fake { fail_clipboard: true, ..Fake::with(&["xdotool"]) };
        let error = insert_with(&broken, "hello", false, false).unwrap_err();
        assert_eq!(error, "clipboard unavailable");
    }

    #[test]
    fn insert_reports_a_failing_paste() {
        let fake = Fake { fail_run: true, ..Fake::with(&["xdotool"]) };
        assert!(insert_with(&fake, "hello", false, false).is_err());
    }

    #[test]
    fn focused_window_title_or_nothing() {
        let fake = Fake { output: Some("  Message to Rahim - Slack \n".into()), ..Fake::with(&["xdotool"]) };
        assert_eq!(focused_with(&fake).as_deref(), Some("Message to Rahim - Slack"));

        let blank = Fake { output: Some("   ".into()), ..Fake::with(&["xdotool"]) };
        assert!(focused_with(&blank).is_none());

        assert!(focused_with(&Fake::with(&[])).is_none());
    }

    /// The real machine: these must not panic, whatever is installed.
    #[test]
    fn the_real_machine_answers_without_panicking() {
        let caps = caps();
        assert!(caps.paste.is_none() || !caps.paste.as_deref().unwrap().is_empty());
        let _ = focused_app();
        let _ = insert("", false, false); // empty: rejected before touching the OS
        let _ = copy("flowvoice clipboard test");
    }
}