use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
pub const WIN: u8 = 8;
pub const MODIFIERS: [(u8, &str); 4] =
    [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (WIN, "Win")];

pub fn modifier(vk: u16) -> u8 {
    match vk {
        0x11 | 0xA2 | 0xA3 => CTRL,
        0x12 | 0xA4 | 0xA5 => ALT,
        0x10 | 0xA0 | 0xA1 => SHIFT,
        0x5B | 0x5C => WIN,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub vk: u16,
    #[serde(default)]
    pub extended: bool,
    #[serde(default)]
    pub scan: Option<u16>,
}

impl Key {
    pub const fn new(vk: u16) -> Self {
        Self {
            vk,
            extended: false,
            scan: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub key: Key,
    pub mods: u8,
}

impl Chord {
    pub const fn new(vk: u16) -> Self {
        Self {
            key: Key::new(vk),
            mods: 0,
        }
    }

    pub fn label(self) -> String {
        let mut parts: Vec<String> = MODIFIERS
            .iter()
            .filter(|(bit, _)| self.mods & bit != 0 && modifier(self.key.vk) != *bit)
            .map(|(_, name)| (*name).into())
            .collect();
        parts.push(crate::platform::key_name(self.key));
        parts.join(" + ")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Keyboard,
    Mouse,
    Sequence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyMode {
    Tap,
    Hold,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyAction {
    pub chord: Chord,
    pub mode: KeyMode,
    pub hold_ms: u64,
}

impl Default for KeyAction {
    fn default() -> Self {
        Self {
            chord: Chord::new(b'W'.into()),
            mode: KeyMode::Hold,
            hold_ms: 30_000,
        }
    }
}

impl KeyAction {
    pub fn duration(&self) -> Duration {
        match self.mode {
            KeyMode::Tap => Duration::from_millis(30),
            KeyMode::Hold => Duration::from_millis(self.hold_ms.clamp(1, 86_400_000)),
        }
    }

    pub fn summary(&self) -> String {
        let key = self.chord.label();
        match self.mode {
            KeyMode::Tap => format!("Tap {key}"),
            KeyMode::Hold => format!("Hold {key}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl MouseButton {
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Middle => "Middle",
            Self::Back => "Back",
            Self::Forward => "Forward",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseAction {
    pub button: MouseButton,
    pub double: bool,
    pub fixed: Option<Point>,
}

impl MouseAction {
    pub fn summary(&self) -> String {
        let kind = if self.double { "double-click" } else { "click" };
        format!("{} {kind}", self.button.name())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Key(KeyAction),
    Mouse(MouseAction),
}

impl Action {
    pub fn summary(&self) -> String {
        match self {
            Self::Key(key) => key.summary(),
            Self::Mouse(mouse) => mouse.summary(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Fixed,
    Forever,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Timing {
    pub interval_ms: u64,
    pub repeat: Repeat,
    pub count: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            interval_ms: 100,
            repeat: Repeat::Fixed,
            count: 1,
        }
    }
}

impl Timing {
    pub fn interval(self) -> Duration {
        Duration::from_millis(self.interval_ms.clamp(1, 86_400_000))
    }

    pub fn repetitions(self) -> Option<u32> {
        match self.repeat {
            Repeat::Fixed => Some(self.count.clamp(1, 1_000_000)),
            Repeat::Forever => None,
        }
    }

    pub fn summary(self) -> String {
        match self.repetitions() {
            Some(1) => "Once".into(),
            Some(count) => format!("{count} times"),
            None => "Until stopped".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkeys {
    pub toggle: Chord,
    pub stop: Chord,
    pub overlay: Chord,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle: Chord::new(0x77),
            stop: Chord::new(0x78),
            overlay: Chord::new(0x76),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub key: KeyAction,
    pub key_timing: Timing,
    pub mouse: MouseAction,
    pub mouse_timing: Timing,
    pub steps: Vec<Action>,
    pub sequence_timing: Timing,
    pub start_delay: u64,
    pub overlay: bool,
    pub hotkeys: Hotkeys,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Keyboard,
            key: KeyAction::default(),
            key_timing: Timing::default(),
            mouse: MouseAction::default(),
            mouse_timing: Timing {
                repeat: Repeat::Forever,
                ..Timing::default()
            },
            steps: Vec::new(),
            sequence_timing: Timing {
                interval_ms: 250,
                ..Timing::default()
            },
            start_delay: 3,
            overlay: true,
            hotkeys: Hotkeys::default(),
        }
    }
}

pub struct Plan {
    pub mode: Mode,
    pub actions: Vec<Action>,
    pub timing: Timing,
    pub delay: Duration,
    pub label: String,
}

impl Settings {
    pub fn plan(&self, delayed: bool) -> Option<Plan> {
        let (actions, timing, label) = match self.mode {
            Mode::Keyboard => (
                vec![Action::Key(self.key.clone())],
                self.key_timing,
                self.key.summary(),
            ),
            Mode::Mouse => (
                vec![Action::Mouse(self.mouse.clone())],
                self.mouse_timing,
                self.mouse.summary(),
            ),
            Mode::Sequence => {
                let mut timing = self.sequence_timing;
                timing.count = 1;
                (
                    self.steps.clone(),
                    timing,
                    format!("Sequence · {} steps", self.steps.len()),
                )
            }
        };
        if actions.is_empty() {
            return None;
        }
        let delay = Duration::from_secs(if delayed { self.start_delay.min(60) } else { 0 });
        Some(Plan {
            mode: self.mode,
            actions,
            timing,
            delay,
            label,
        })
    }
}
