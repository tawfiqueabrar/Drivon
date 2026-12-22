//! Shortcuts as text ("ctrl+space"), as Windows key codes, and the ones that
//! are a bad idea.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Lowercase: `space`, `k`, `f5`.
    pub key: String,
}

const NAMED: [(&str, u16, &str); 17] = [
    ("space", 0x20, "Space"),
    ("enter", 0x0D, "Enter"),
    ("tab", 0x09, "Tab"),
    ("backspace", 0x08, "Backspace"),
    ("escape", 0x1B, "Esc"),
    ("delete", 0x2E, "Del"),
    ("insert", 0x2D, "Insert"),
    ("home", 0x24, "Home"),
    ("end", 0x23, "End"),
    ("pageup", 0x21, "Page Up"),
    ("pagedown", 0x22, "Page Down"),
    ("left", 0x25, "Left"),
    ("up", 0x26, "Up"),
    ("right", 0x27, "Right"),
    ("down", 0x28, "Down"),
    ("pause", 0x13, "Pause"),
    ("scrolllock", 0x91, "Scroll Lock"),
];

impl Hotkey {
    pub fn parse(s: &str) -> Option<Hotkey> {
        let mut h = Hotkey {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key: String::new(),
        };
        for part in s.to_ascii_lowercase().split('+').map(str::trim) {
            match part {
                "ctrl" | "control" => h.ctrl = true,
                "alt" => h.alt = true,
                "shift" => h.shift = true,
                "win" => h.win = true,
                key if h.key.is_empty() && !key.is_empty() => h.key = key.into(),
                _ => return None,
            }
        }
        h.vk().is_some().then_some(h)
    }

    /// The virtual key code.
    pub fn vk(&self) -> Option<u16> {
        if let Some((_, vk, _)) = NAMED.iter().find(|n| n.0 == self.key) {
            return Some(*vk);
        }
        if let Some(n) = self.key.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
            return (1..=24).contains(&n).then_some(0x6F + n);
        }
        let mut c = self.key.chars();
        match (c.next(), c.next()) {
            (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase() as u16),
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        self.join(|m| m.to_ascii_lowercase(), self.key.clone(), "+")
    }

    /// As people read it: `Ctrl + Space`.
    pub fn display(&self) -> String {
        let key = NAMED
            .iter()
            .find(|n| n.0 == self.key)
            .map_or_else(|| self.key.to_uppercase(), |n| n.2.to_string());
        self.join(|m| m.to_string(), key, " + ")
    }

    fn join(&self, m: impl Fn(&str) -> String, key: String, by: &str) -> String {
        let mut out: Vec<String> = [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.win, "Win"),
        ]
        .into_iter()
        .filter(|p| p.0)
        .map(|p| m(p.1))
        .collect();
        out.push(key);
        out.join(by)
    }

    /// Why this shortcut cannot be used, or None.
    pub fn problem(&self) -> Option<String> {
        if self.key == "escape" {
            return Some("Esc is kept for stopping: Esc twice always stops everything.".into());
        }
        let function =
            self.key.starts_with('f') && self.key.len() > 1 || matches!(self.key.as_str(), "pause" | "scrolllock");
        if !(self.ctrl || self.alt || self.win || function) {
            return Some("Add Ctrl, Alt or Win so normal typing never triggers it.".into());
        }
        let used = [
            ("ctrl+c", "Copy"),
            ("ctrl+v", "Paste"),
            ("ctrl+x", "Cut"),
            ("ctrl+z", "Undo"),
            ("ctrl+y", "Redo"),
            ("ctrl+a", "Select all"),
            ("ctrl+s", "Save"),
            ("ctrl+p", "Print"),
            ("ctrl+n", "New"),
            ("ctrl+o", "Open"),
            ("ctrl+f", "Find"),
            ("ctrl+t", "New tab"),
            ("ctrl+w", "Close tab"),
            ("alt+tab", "switching windows"),
            ("alt+f4", "Close window"),
            ("alt+space", "the window menu"),
            ("ctrl+shift+escape", "Task Manager"),
            ("win+l", "locking the PC"),
            ("win+d", "showing the desktop"),
            ("win+e", "File Explorer"),
            ("win+r", "Run"),
            ("win+s", "Search"),
            ("win+v", "the clipboard history"),
            ("win+space", "the keyboard language"),
            ("win+tab", "Task View"),
        ];
        let me = self.text();
        used.iter()
            .find(|(k, _)| *k == me)
            .map(|(_, what)| format!("{} is used for {what}. Pick another one.", self.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_shows_shortcuts() {
        let h = Hotkey::parse("Ctrl+Shift+K").unwrap();
        assert_eq!(
            (h.vk(), h.text().as_str(), h.display().as_str()),
            (Some(0x4B), "ctrl+shift+k", "Ctrl + Shift + K")
        );
        assert_eq!(Hotkey::parse("ctrl+space").unwrap().vk(), Some(0x20));
        assert_eq!(Hotkey::parse("f13").unwrap().vk(), Some(0x7C));
        for bad in ["", "ctrl", "ctrl+", "ctrl+foo", "a+b", "f25"] {
            assert_eq!(Hotkey::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn refuses_shortcuts_that_break_other_things() {
        let p = |s: &str| Hotkey::parse(s).unwrap().problem();
        assert!(p("ctrl+space").is_none() && p("f8").is_none() && p("ctrl+alt+l").is_none());
        for bad in ["k", "shift+k", "escape", "ctrl+c", "win+l"] {
            assert!(p(bad).is_some(), "{bad}");
        }
    }
}
