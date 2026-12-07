use crate::model::{ALT, CTRL, Chord, Hotkeys, Key, MouseButton, Point, SHIFT, WIN, modifier};
use eframe::egui;
use std::cell::RefCell;
use std::io;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, SetLastError};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const INPUT_TAG: usize = 0x4241_4852;
const WM_COMMAND_READY: u32 = WM_APP + 1;

pub fn window_animations_enabled() -> bool {
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0);
    }
    enabled != 0
}

pub fn style_titlebar(window: isize) {
    use crate::appearance::{CANVAS, INK, win32_color};
    for (attribute, color) in [(DWMWA_CAPTION_COLOR, CANVAS), (DWMWA_TEXT_COLOR, INK)] {
        let color = win32_color(color);
        unsafe {
            // Older Windows versions fall back to the system caption colors.
            DwmSetWindowAttribute(
                window as _,
                attribute as u32,
                (&raw const color).cast(),
                size_of::<u32>() as u32,
            );
        }
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn scan_code(key: Key) -> u32 {
    if let Some(scan) = key.scan {
        return u32::from(scan) | if key.extended { 0xE000 } else { 0 };
    }
    unsafe {
        let window = GetForegroundWindow();
        let thread = if window.is_null() {
            0
        } else {
            GetWindowThreadProcessId(window, null_mut())
        };
        MapVirtualKeyExW(key.vk.into(), MAPVK_VK_TO_VSC_EX, GetKeyboardLayout(thread))
    }
}

pub fn key_name(key: Key) -> String {
    match key.vk {
        0x30..=0x39 | 0x41..=0x5A => return char::from(key.vk as u8).to_string(),
        0x60..=0x69 => return format!("Numpad {}", key.vk - 0x60),
        0x70..=0x87 => return format!("F{}", key.vk - 0x6F),
        VK_RETURN if key.extended => return "Numpad Enter".into(),
        VK_SPACE => return "Space".into(),
        VK_ESCAPE => return "Esc".into(),
        VK_LCONTROL => return "Left Ctrl".into(),
        VK_RCONTROL => return "Right Ctrl".into(),
        VK_LMENU => return "Left Alt".into(),
        VK_RMENU => return "Right Alt".into(),
        VK_LSHIFT => return "Left Shift".into(),
        VK_RSHIFT => return "Right Shift".into(),
        VK_LWIN => return "Left Win".into(),
        VK_RWIN => return "Right Win".into(),
        _ => {}
    }
    let code = scan_code(key);
    let parameter = ((code & 0xFF) << 16) | (u32::from(key.extended || code > 0xFF) << 24);
    let mut name = [0; 64];
    let len = unsafe { GetKeyNameTextW(parameter as i32, name.as_mut_ptr(), name.len() as i32) };
    if len > 0 {
        String::from_utf16_lossy(&name[..len as usize])
    } else {
        format!("Key {:02X}", key.vk)
    }
}

fn send(input: &INPUT) -> io::Result<()> {
    unsafe { SetLastError(0) };
    if unsafe { SendInput(1, input, size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(0) {
            Err(io::Error::other("Windows blocked the input"))
        } else {
            Err(error)
        }
    }
}

fn keyboard(key: Key) -> KEYBDINPUT {
    let code = scan_code(key);
    let mapped = code & 0xFF00;
    let use_scan = code != 0
        && mapped != 0xE100
        && !matches!(key.vk, VK_PAUSE | VK_SNAPSHOT | VK_CANCEL | VK_NUMLOCK)
        && key.vk < VK_BROWSER_BACK;
    let extended = key.extended || mapped == 0xE000;
    KEYBDINPUT {
        wVk: if use_scan { 0 } else { key.vk },
        wScan: if use_scan { (code & 0xFF) as u16 } else { 0 },
        dwFlags: (if use_scan { KEYEVENTF_SCANCODE } else { 0 })
            | (if extended { KEYEVENTF_EXTENDEDKEY } else { 0 }),
        time: 0,
        dwExtraInfo: INPUT_TAG,
    }
}

fn key_input(ki: KEYBDINPUT) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

pub struct HeldKeys(Vec<KEYBDINPUT>);

impl HeldKeys {
    pub fn press(chord: Chord) -> io::Result<Self> {
        let mut held = Self(Vec::with_capacity(5));
        for (bit, vk) in [
            (CTRL, VK_LCONTROL),
            (ALT, VK_LMENU),
            (SHIFT, VK_LSHIFT),
            (WIN, VK_LWIN),
        ] {
            let already_down = unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
            if chord.mods & bit != 0 && modifier(chord.key.vk) != bit && !already_down {
                held.down(Key::new(vk))?;
            }
        }
        held.down(chord.key)?;
        Ok(held)
    }

    fn down(&mut self, key: Key) -> io::Result<()> {
        let mut input = keyboard(key);
        send(&key_input(input))?;
        input.dwFlags |= KEYEVENTF_KEYUP;
        self.0.push(input);
        Ok(())
    }

    pub fn release(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        for index in (0..self.0.len()).rev() {
            if let Err(error) = send(&key_input(self.0[index])) {
                result = Err(error);
            } else {
                self.0.remove(index);
            }
        }
        result
    }
}

impl Drop for HeldKeys {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

pub fn cursor() -> io::Result<Point> {
    let mut position = POINT::default();
    if unsafe { GetCursorPos(&mut position) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Point {
        x: position.x,
        y: position.y,
    })
}

pub fn double_click_gap_ms() -> u64 {
    (u64::from(unsafe { GetDoubleClickTime() }) / 3).clamp(1, 65)
}

pub struct HeldMouse(INPUT);

impl HeldMouse {
    pub fn press(button: MouseButton, fixed: Option<Point>) -> io::Result<Self> {
        if let Some(point) = fixed
            && unsafe { SetCursorPos(point.x, point.y) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let (down, up, data) = match button {
            MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
            MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
            MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            MouseButton::Back => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, u32::from(XBUTTON1)),
            MouseButton::Forward => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, u32::from(XBUTTON2)),
        };
        let input = |flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    mouseData: data,
                    dwExtraInfo: INPUT_TAG,
                    ..Default::default()
                },
            },
        };
        send(&input(down))?;
        Ok(Self(input(up)))
    }

    pub fn release(&mut self) -> io::Result<()> {
        if self.0.r#type == INPUT_MOUSE {
            send(&self.0)?;
            self.0.r#type = INPUT_KEYBOARD;
        }
        Ok(())
    }
}

impl Drop for HeldMouse {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Toggle,
    Stop,
    Overlay,
}

#[derive(Debug)]
pub enum KeyEvent {
    Shortcut(Shortcut),
    Captured(Chord),
}

enum Command {
    Bind(Hotkeys),
    Capture(Option<isize>),
    Exit,
}

pub struct Keyboard {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
    commands: Sender<Command>,
    pub events: Receiver<KeyEvent>,
}

impl Keyboard {
    pub fn new(hotkeys: Hotkeys, ctx: egui::Context) -> io::Result<Self> {
        let (commands, rx) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let (ready, initialized) = mpsc::sync_channel(1);
        let thread =
            thread::Builder::new()
                .name("clicko-hotkeys".into())
                .spawn(move || unsafe {
                    let mut msg = MSG::default();
                    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
                    HOOK.with(|state| {
                        state.replace(Some(Hook::new(hotkeys, tx, ctx, physically_down)));
                    });
                    let hook = SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(key_proc),
                        GetModuleHandleW(null()),
                        0,
                    );
                    if hook.is_null() {
                        let _ = ready.send(Err(io::Error::last_os_error()));
                        return;
                    }
                    let _ = ready.send(Ok(GetCurrentThreadId()));
                    'messages: while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                        if msg.message == WM_COMMAND_READY {
                            for command in rx.try_iter() {
                                if matches!(command, Command::Exit) {
                                    break 'messages;
                                }
                                HOOK.with(|state| {
                                    if let Some(hook) = state.borrow_mut().as_mut() {
                                        match command {
                                            Command::Bind(hotkeys) => {
                                                hook.hotkeys = hotkeys;
                                                hook.pending = None;
                                            }
                                            Command::Capture(window) => {
                                                hook.capture = window;
                                                hook.capture_modifier = None;
                                                hook.pending = None;
                                            }
                                            Command::Exit => {}
                                        }
                                    }
                                });
                            }
                        }
                    }
                    UnhookWindowsHookEx(hook);
                })?;
        let thread_id = initialized.recv().map_err(io::Error::other)??;
        Ok(Self {
            thread_id,
            thread: Some(thread),
            commands,
            events,
        })
    }

    fn command(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            unsafe { PostThreadMessageW(self.thread_id, WM_COMMAND_READY, 0, 0) };
        }
    }

    pub fn bind(&self, hotkeys: Hotkeys) {
        self.command(Command::Bind(hotkeys));
    }

    pub fn capture(&self, window: Option<isize>) {
        self.command(Command::Capture(window));
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        self.command(Command::Exit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

struct Hook {
    hotkeys: Hotkeys,
    capture: Option<isize>,
    capture_modifier: Option<Chord>,
    pressed: [bool; 512],
    consumed: [bool; 512],
    pending: Option<(usize, Shortcut)>,
    tx: Sender<KeyEvent>,
    ctx: egui::Context,
    /// Reports whether Windows still sees a key as down. The hook misses key
    /// releases that happen on the secure desktop, such as after Ctrl + Alt +
    /// Del or Win + L, and this lets it drop those stale presses.
    key_down: fn(u16) -> bool,
}

/// Inside the hook this reflects the state before the event being handled.
fn physically_down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
}

impl Hook {
    fn new(
        hotkeys: Hotkeys,
        tx: Sender<KeyEvent>,
        ctx: egui::Context,
        key_down: fn(u16) -> bool,
    ) -> Self {
        Self {
            hotkeys,
            capture: None,
            capture_modifier: None,
            pressed: [false; 512],
            consumed: [false; 512],
            pending: None,
            tx,
            ctx,
            key_down,
        }
    }

    fn held(&self, vk: u16) -> bool {
        self.pressed[usize::from(vk)] && (self.key_down)(vk)
    }

    fn mods(&self) -> u8 {
        [
            (VK_LCONTROL, VK_RCONTROL, CTRL),
            (VK_LMENU, VK_RMENU, ALT),
            (VK_LSHIFT, VK_RSHIFT, SHIFT),
            (VK_LWIN, VK_RWIN, WIN),
        ]
        .into_iter()
        .filter(|(left, right, _)| self.held(*left) || self.held(*right))
        .fold(0, |mods, (_, _, bit)| mods | bit)
    }

    fn emit(&self, event: KeyEvent) {
        if self.tx.send(event).is_ok() {
            self.ctx.request_repaint();
        }
    }

    fn on_key(&mut self, key: Key, released: bool) -> bool {
        let index = usize::from(key.vk)
            + if key.vk == VK_RETURN && key.extended {
                256
            } else {
                0
            };
        // Auto-repeat only if Windows agrees the key was already down. Otherwise
        // the release was missed and this is a new press. Windows never sees a
        // press the hook swallowed, so those are trusted as they are.
        let was_pressed = self.pressed[index] && (self.consumed[index] || (self.key_down)(key.vk));
        self.pressed[index] = !released;
        let bit = modifier(key.vk);
        let mods = self.mods();
        let chord = Chord {
            mods: mods & !bit,
            key,
        };
        let recording = self
            .capture
            .is_some_and(|window| window == unsafe { GetForegroundWindow() } as isize);

        if released {
            if recording && self.capture_modifier.is_some_and(|value| value.key == key) {
                let value = self.capture_modifier.take().unwrap();
                self.capture = None;
                self.emit(KeyEvent::Captured(value));
            }
            if let Some((trigger, shortcut)) = self.pending
                && !self.pressed[trigger]
                && mods == 0
            {
                self.pending = None;
                self.emit(KeyEvent::Shortcut(shortcut));
            }
            return std::mem::take(&mut self.consumed[index]);
        }
        if was_pressed {
            return self.consumed[index];
        }
        if recording {
            if bit == 0 {
                self.capture = None;
                self.capture_modifier = None;
                self.emit(KeyEvent::Captured(chord));
                self.consumed[index] = true;
                return true;
            }
            self.capture_modifier = Some(chord);
            return false;
        }
        // Extended metadata matters to SendInput, but only the two Enter keys
        // share a virtual key and need to be distinguished for shortcuts.
        let matches_chord = |binding: Chord| {
            binding.key.vk == key.vk
                && binding.mods == chord.mods
                && (key.vk != VK_RETURN || binding.key.extended == key.extended)
        };
        for (binding, shortcut) in [
            (self.hotkeys.stop, Shortcut::Stop),
            (self.hotkeys.toggle, Shortcut::Toggle),
            (self.hotkeys.overlay, Shortcut::Overlay),
        ] {
            if matches_chord(binding) {
                if shortcut == Shortcut::Stop {
                    self.pending = None;
                    self.emit(KeyEvent::Shortcut(shortcut));
                } else {
                    self.pending = Some((index, shortcut));
                }
                self.consumed[index] = true;
                return true;
            }
        }
        false
    }
}

unsafe extern "system" fn key_proc(code: i32, message: usize, param: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let data = unsafe { &*(param as *const KBDLLHOOKSTRUCT) };
        if data.dwExtraInfo != INPUT_TAG && (1..=255).contains(&data.vkCode) {
            let key = Key {
                vk: data.vkCode as u16,
                extended: data.flags & LLKHF_EXTENDED != 0,
                scan: (data.scanCode > 0 && data.scanCode <= 0xFF).then_some(data.scanCode as u16),
            };
            let released = matches!(message as u32, WM_KEYUP | WM_SYSKEYUP);
            if HOOK.with(|state| {
                state
                    .borrow_mut()
                    .as_mut()
                    .is_some_and(|hook| hook.on_key(key, released))
            }) {
                return 1;
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, param) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static DOWN: Cell<[bool; 256]> = const { Cell::new([false; 256]) };
    }

    fn stub_down(vk: u16) -> bool {
        DOWN.with(|down| down.get()[usize::from(vk)])
    }

    fn set_down(vk: u16, value: bool) {
        DOWN.with(|down| {
            let mut keys = down.get();
            keys[usize::from(vk)] = value;
            down.set(keys);
        });
    }

    fn hook() -> (Hook, Receiver<KeyEvent>) {
        let (tx, rx) = mpsc::channel();
        let hook = Hook::new(Hotkeys::default(), tx, egui::Context::default(), stub_down);
        (hook, rx)
    }

    fn press(hook: &mut Hook, vk: u16) -> bool {
        let swallowed = hook.on_key(Key::new(vk), false);
        // Windows records the press only if the hook let it through.
        if !swallowed {
            set_down(vk, true);
        }
        swallowed
    }

    fn release(hook: &mut Hook, vk: u16) -> bool {
        let swallowed = hook.on_key(Key::new(vk), true);
        set_down(vk, false);
        swallowed
    }

    fn shortcuts(rx: &Receiver<KeyEvent>) -> Vec<Shortcut> {
        rx.try_iter()
            .filter_map(|event| match event {
                KeyEvent::Shortcut(shortcut) => Some(shortcut),
                KeyEvent::Captured(_) => None,
            })
            .collect()
    }

    const F8: u16 = 0x77;
    const F9: u16 = 0x78;

    #[test]
    fn stop_fires_on_press() {
        let (mut hook, rx) = hook();
        assert!(press(&mut hook, F9));
        assert_eq!(shortcuts(&rx), [Shortcut::Stop]);
        assert!(release(&mut hook, F9));
        assert!(shortcuts(&rx).is_empty());
    }

    #[test]
    fn toggle_fires_on_release() {
        let (mut hook, rx) = hook();
        assert!(press(&mut hook, F8));
        assert!(shortcuts(&rx).is_empty());
        assert!(release(&mut hook, F8));
        assert_eq!(shortcuts(&rx), [Shortcut::Toggle]);
    }

    #[test]
    fn a_held_modifier_changes_the_shortcut() {
        let (mut hook, rx) = hook();
        press(&mut hook, VK_LCONTROL);
        assert!(!press(&mut hook, F9));
        assert!(shortcuts(&rx).is_empty());
    }

    #[test]
    fn a_missed_modifier_release_does_not_block_shortcuts() {
        let (mut hook, rx) = hook();
        press(&mut hook, VK_LCONTROL);
        press(&mut hook, VK_LMENU);
        // Ctrl + Alt + Del: the releases happen on the secure desktop.
        set_down(VK_LCONTROL, false);
        set_down(VK_LMENU, false);
        assert!(press(&mut hook, F9));
        assert_eq!(shortcuts(&rx), [Shortcut::Stop]);
    }

    #[test]
    fn a_missed_key_release_does_not_look_like_auto_repeat() {
        let (mut hook, rx) = hook();
        press(&mut hook, b'A'.into());
        set_down(b'A'.into(), false);
        hook.hotkeys.stop = Chord::new(b'A'.into());
        assert!(press(&mut hook, b'A'.into()));
        assert_eq!(shortcuts(&rx), [Shortcut::Stop]);
    }

    #[test]
    fn auto_repeat_of_a_shortcut_fires_once() {
        let (mut hook, rx) = hook();
        assert!(press(&mut hook, F9));
        assert!(press(&mut hook, F9));
        assert!(press(&mut hook, F9));
        assert_eq!(shortcuts(&rx), [Shortcut::Stop]);
    }
}
