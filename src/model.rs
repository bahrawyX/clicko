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
    #[serde(default)]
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
#[serde(default)]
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
#[serde(default)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_load() {
        let saved = "(mode:Keyboard,key:(chord:(key:(vk:87,extended:false,scan:Some(17)),mods:0),\
            mode:Hold,hold_ms:1000),key_timing:(interval_ms:100,repeat:Forever,count:1),\
            mouse:(button:Left,double:false,fixed:None),mouse_timing:(interval_ms:100,\
            repeat:Forever,count:1),steps:[Mouse((button:Right,double:true,fixed:Some((x:-5,y:9))))],\
            sequence_timing:(interval_ms:250,repeat:Fixed,count:1),start_delay:3,overlay:true,\
            hotkeys:(toggle:(key:(vk:119,extended:false,scan:None),mods:0),\
            stop:(key:(vk:120,extended:false,scan:None),mods:0),\
            overlay:(key:(vk:118,extended:false,scan:None),mods:0)))";
        let settings: Settings = ron::from_str(saved).unwrap();
        assert_eq!(settings.key.hold_ms, 1000);
        assert_eq!(settings.key.chord.key.scan, Some(17));
        assert_eq!(settings.steps.len(), 1);
        let round_trip: Settings = ron::from_str(&ron::to_string(&settings).unwrap()).unwrap();
        assert_eq!(round_trip.hotkeys, settings.hotkeys);
    }

    #[test]
    fn a_missing_field_keeps_the_rest_of_the_settings() {
        let saved = "(key_timing:(interval_ms:40),steps:[Key((hold_ms:5))],\
            hotkeys:(stop:(key:(vk:27))))";
        let settings: Settings = ron::from_str(saved).unwrap();
        assert_eq!(settings.key_timing.interval_ms, 40);
        assert_eq!(settings.key_timing.count, 1);
        assert_eq!(settings.steps.len(), 1);
        assert_eq!(settings.hotkeys.stop, Chord::new(27));
        assert_eq!(settings.hotkeys.toggle, Hotkeys::default().toggle);
    }

    #[test]
    fn timing_is_clamped() {
        let timing = Timing {
            interval_ms: 0,
            repeat: Repeat::Fixed,
            count: 0,
        };
        assert_eq!(timing.interval(), Duration::from_millis(1));
        assert_eq!(timing.repetitions(), Some(1));
        assert_eq!(
            Timing {
                repeat: Repeat::Forever,
                ..timing
            }
            .repetitions(),
            None
        );
    }

    #[test]
    fn hold_duration_is_clamped() {
        let mut key = KeyAction {
            hold_ms: 0,
            ..KeyAction::default()
        };
        assert_eq!(key.duration(), Duration::from_millis(1));
        key.mode = KeyMode::Tap;
        assert_eq!(key.duration(), Duration::from_millis(30));
    }

    #[test]
    fn an_empty_sequence_has_no_plan() {
        let settings = Settings {
            mode: Mode::Sequence,
            ..Settings::default()
        };
        assert!(settings.plan(true).is_none());
    }

    #[test]
    fn a_sequence_runs_once_or_until_stopped() {
        let mut settings = Settings {
            mode: Mode::Sequence,
            steps: vec![Action::Mouse(MouseAction::default())],
            ..Settings::default()
        };
        settings.sequence_timing.count = 7;
        assert_eq!(settings.plan(false).unwrap().timing.repetitions(), Some(1));
        settings.sequence_timing.repeat = Repeat::Forever;
        assert_eq!(settings.plan(false).unwrap().timing.repetitions(), None);
    }

    #[test]
    fn start_delay_applies_only_when_asked_and_is_capped() {
        let settings = Settings {
            start_delay: 600,
            ..Settings::default()
        };
        assert_eq!(settings.plan(true).unwrap().delay, Duration::from_secs(60));
        assert_eq!(settings.plan(false).unwrap().delay, Duration::ZERO);
    }
}
