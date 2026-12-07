mod controls;
mod theme;

use self::controls::*;
use self::theme::*;
use crate::engine::{Countdown, Engine, Phase, Status};
use crate::model::{Action, Chord, KeyAction, KeyMode, Mode, MouseAction, Settings, modifier};
use crate::overlay::{Hud, Overlay};
use crate::platform::{self, KeyEvent, Keyboard, Shortcut};
use eframe::egui::*;
use std::time::Duration;

pub use theme::window_icon;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Key,
    Mouse,
    Step(usize),
    Hotkey(Shortcut),
}

pub struct Clicko {
    settings: Settings,
    mark: TextureHandle,
    engine: Engine,
    keyboard: Option<Keyboard>,
    overlay: Option<Overlay>,
    hotkey_page: bool,
    selected: Option<usize>,
    focus_step: Option<usize>,
    capture: Option<Target>,
    pick: Option<(Target, Countdown)>,
    notice: Option<String>,
    hwnd: isize,
    reset_window_size: bool,
    animate_tabs: bool,
}

impl Clicko {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_theme(&cc.egui_ctx);
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, "settings"))
            .unwrap_or_default();
        let (keyboard, keyboard_error) = match Keyboard::new(settings.hotkeys, cc.egui_ctx.clone())
        {
            Ok(keyboard) => (Some(keyboard), None),
            Err(err) => (None, Some(format!("Global hotkeys unavailable. {err}"))),
        };
        let (overlay, overlay_error) = match Overlay::new() {
            Ok(overlay) => (Some(overlay), None),
            Err(err) => (None, Some(format!("Game overlay unavailable. {err}"))),
        };
        Self {
            settings,
            mark: brand_texture(&cc.egui_ctx),
            engine: Engine::new(cc.egui_ctx.clone()),
            keyboard,
            overlay,
            hotkey_page: false,
            selected: None,
            focus_step: None,
            capture: None,
            pick: None,
            notice: keyboard_error.or(overlay_error),
            hwnd: 0,
            reset_window_size: cc.storage.is_some_and(|storage| {
                storage.get_string("settings").is_some()
                    && storage.get_string("compact_window").is_none()
            }),
            animate_tabs: platform::window_animations_enabled(),
        }
    }

    fn start(&mut self, delayed: bool) {
        self.cancel_capture();
        self.pick = None;
        self.notice = None;
        if let Some(plan) = self.settings.plan(delayed) {
            if let Err(error) = self.engine.start(plan) {
                self.notice = Some(format!("Could not start. {error}"));
            }
        } else {
            self.notice = Some("Add a step before running the sequence.".into());
        }
    }

    fn shortcut(&mut self, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Toggle if self.engine.active() => self.engine.stop(),
            Shortcut::Toggle => self.start(false),
            Shortcut::Stop => self.engine.stop(),
            Shortcut::Overlay => self.settings.overlay = !self.settings.overlay,
        }
    }

    fn begin_capture(&mut self, target: Target) {
        if self.capture == Some(target) {
            self.cancel_capture();
        } else if let Some(keyboard) = &self.keyboard {
            self.capture = Some(target);
            self.notice = None;
            self.pick = None;
            keyboard.capture(Some(self.hwnd));
        }
    }

    fn can_capture(&self) -> bool {
        self.keyboard.is_some() && !self.engine.active()
    }

    fn cancel_capture(&mut self) {
        if self.capture.take().is_some()
            && let Some(keyboard) = &self.keyboard
        {
            keyboard.capture(None);
        }
    }

    fn captured(&mut self, chord: Chord) {
        match self.capture.take() {
            Some(Target::Key) => self.settings.key.chord = chord,
            Some(Target::Step(index)) => {
                if let Some(Action::Key(key)) = self.settings.steps.get_mut(index) {
                    key.chord = chord;
                }
            }
            Some(Target::Hotkey(target)) => {
                if modifier(chord.key.vk) != 0 {
                    self.notice =
                        Some("Choose a main key for the shortcut, with optional modifiers.".into());
                    return;
                }
                if [Shortcut::Toggle, Shortcut::Stop, Shortcut::Overlay]
                    .into_iter()
                    .any(|other| other != target && same_hotkey(self.hotkey(other), chord))
                {
                    self.notice = Some("That shortcut is already assigned.".into());
                    return;
                }
                let hotkeys = &mut self.settings.hotkeys;
                match target {
                    Shortcut::Toggle => hotkeys.toggle = chord,
                    Shortcut::Stop => hotkeys.stop = chord,
                    Shortcut::Overlay => hotkeys.overlay = chord,
                }
                if let Some(keyboard) = &self.keyboard {
                    keyboard.bind(*hotkeys);
                }
            }
            _ => {}
        }
    }

    fn hotkey(&self, shortcut: Shortcut) -> Chord {
        let hotkeys = self.settings.hotkeys;
        match shortcut {
            Shortcut::Toggle => hotkeys.toggle,
            Shortcut::Stop => hotkeys.stop,
            Shortcut::Overlay => hotkeys.overlay,
        }
    }

    fn refresh(&mut self, ctx: &Context) {
        self.engine.poll();
        let events: Vec<_> = self
            .keyboard
            .as_ref()
            .map(|keyboard| keyboard.events.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                KeyEvent::Shortcut(shortcut) => self.shortcut(shortcut),
                KeyEvent::Captured(chord) => self.captured(chord),
            }
        }
        if self.capture.is_some() && !ctx.input(|input| input.focused) {
            self.cancel_capture();
        }
        if let Some((target, timer)) = self.pick {
            if timer.remaining().is_zero() {
                self.pick = None;
                match platform::cursor() {
                    Ok(point) => match target {
                        Target::Mouse => self.settings.mouse.fixed = Some(point),
                        Target::Step(index) => {
                            if let Some(Action::Mouse(mouse)) = self.settings.steps.get_mut(index) {
                                mouse.fixed = Some(point);
                            }
                        }
                        _ => {}
                    },
                    Err(error) => {
                        self.notice = Some(format!("Could not read the cursor position. {error}"))
                    }
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        let status = self.engine.status();
        if status.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let hud = if self.settings.overlay {
            status.as_ref().and_then(|status| match status.phase {
                Phase::Countdown(timer) => Some(Hud {
                    label: status.label.clone(),
                    status: format!("STARTING IN {} s", whole_seconds(timer)),
                    stop: format!("{}  Stop", self.hotkey(Shortcut::Stop).label()),
                    running: false,
                }),
                Phase::Running => Some(Hud {
                    label: status.label.clone(),
                    status: if self.engine.stopping() {
                        "STOPPING".into()
                    } else if let Some(timer) = status.hold {
                        format!("RUNNING  ·  {} s left", whole_seconds(timer))
                    } else {
                        format!("RUNNING  ·  {}", run_position(status))
                    },
                    stop: format!("{}  Stop", self.hotkey(Shortcut::Stop).label()),
                    running: true,
                }),
                _ => None,
            })
        } else {
            None
        };
        if let Some(overlay) = &mut self.overlay {
            overlay.show(hud);
        }
    }

    fn navigation(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            brand_mark(ui, &self.mark);
            ui.add_space(8.0);
            let modes = [
                Some(Mode::Keyboard),
                Some(Mode::Mouse),
                Some(Mode::Sequence),
                None,
            ];
            let current = (!self.hotkey_page).then_some(self.settings.mode);
            let index = modes.iter().position(|&mode| mode == current).unwrap_or(0);
            if let Some(next) = tab_strip(
                ui,
                ["Keyboard", "Mouse", "Sequence", "Hotkeys"],
                index,
                self.animate_tabs,
            ) {
                self.hotkey_page = modes[next].is_none();
                if let Some(mode) = modes[next] {
                    self.settings.mode = mode;
                }
                self.cancel_capture();
                self.pick = None;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active = self.settings.overlay && self.overlay.is_some();
                ui.add_enabled_ui(self.overlay.is_some(), |ui| {
                    if overlay_button(ui, active)
                        .on_hover_text(format!(
                            "Show the click-through overlay during runs · {}",
                            self.hotkey(Shortcut::Overlay).label()
                        ))
                        .clicked()
                    {
                        self.shortcut(Shortcut::Overlay);
                    }
                });
            });
        });
    }

    fn editor(&mut self, ui: &mut Ui) {
        if self.hotkey_page {
            self.hotkey_editor(ui);
            return;
        }
        match self.settings.mode {
            Mode::Keyboard => {
                let target = Target::Key;
                let can_capture = self.can_capture();
                let edit = key_fields(
                    ui,
                    &mut self.settings.key,
                    self.capture == Some(target),
                    can_capture,
                );
                if edit {
                    self.begin_capture(target);
                }
                interval_field(ui, &mut self.settings.key_timing, false);
                repeat_field(ui, &mut self.settings.key_timing, false);
            }
            Mode::Mouse => {
                interval_field(ui, &mut self.settings.mouse_timing, false);
                let target = Target::Mouse;
                let timer = self
                    .pick
                    .filter(|(value, _)| *value == target)
                    .map(|(_, timer)| timer);
                let pick = mouse_fields(ui, &mut self.settings.mouse, timer);
                if pick {
                    self.toggle_picker(target);
                }
                repeat_field(ui, &mut self.settings.mouse_timing, false);
            }
            Mode::Sequence => self.sequence_editor(ui),
        }
    }

    fn hotkey_editor(&mut self, ui: &mut Ui) {
        heading(
            ui,
            "Global hotkeys",
            "Control Clicko while another window has focus.",
        );
        for (shortcut, title, detail) in [
            (
                Shortcut::Toggle,
                "Start / toggle",
                "Start the selected mode or stop the current run.",
            ),
            (
                Shortcut::Stop,
                "Stop",
                "Cancel the run and release held inputs.",
            ),
            (
                Shortcut::Overlay,
                "Toggle overlay",
                "Show or hide the in-game status during runs.",
            ),
        ] {
            let target = Target::Hotkey(shortcut);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(display(title, 15.0));
                    ui.label(quiet(detail));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if capture_button(
                        ui,
                        self.hotkey(shortcut),
                        self.capture == Some(target),
                        self.can_capture(),
                        126.0,
                    )
                    .clicked()
                    {
                        self.begin_capture(target);
                    }
                });
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
        }
        if subtle_button(ui, "Reset defaults").clicked() {
            self.cancel_capture();
            self.notice = None;
            self.settings.hotkeys = Default::default();
            if let Some(keyboard) = &self.keyboard {
                keyboard.bind(self.settings.hotkeys);
            }
        }
    }

    fn toggle_picker(&mut self, target: Target) {
        self.cancel_capture();
        self.pick = if self.pick.is_some_and(|(current, _)| current == target) {
            None
        } else {
            Some((target, Countdown::new(Duration::from_secs(3))))
        };
    }

    fn select_step(&mut self, index: Option<usize>) {
        self.cancel_capture();
        self.pick = None;
        self.selected = index;
    }

    fn sequence_editor(&mut self, ui: &mut Ui) {
        heading(
            ui,
            "Sequence",
            "Build a list of key presses and clicks, then run it in order.",
        );
        ui.horizontal(|ui| {
            if subtle_button(ui, "+ Add key press").clicked() {
                self.settings.steps.push(Action::Key(KeyAction {
                    mode: KeyMode::Tap,
                    ..Default::default()
                }));
                self.select_step(Some(self.settings.steps.len() - 1));
            }
            if subtle_button(ui, "+ Add mouse click").clicked() {
                self.settings
                    .steps
                    .push(Action::Mouse(MouseAction::default()));
                self.select_step(Some(self.settings.steps.len() - 1));
            }
        });
        ui.add_space(12.0);
        if self.settings.steps.is_empty() {
            Frame::new()
                .fill(PANEL)
                .corner_radius(5)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(medium("No steps yet", 14.0));
                    ui.label(quiet("Add a key press or mouse click to begin."));
                });
        } else {
            ui.label(quiet("Drag a grip or focus it and press Ctrl + Up / Down."));
            let mut command = None;
            let focus_step = self.focus_step.take();
            ScrollArea::vertical()
                .id_salt("step-list")
                .max_height(186.0)
                .show(ui, |ui| {
                    for (index, step) in self.settings.steps.iter().enumerate() {
                        let response = ui
                            .push_id(index, |ui| {
                                step_row(
                                    ui,
                                    index,
                                    step,
                                    self.selected == Some(index),
                                    focus_step == Some(index),
                                    self.settings.steps.len(),
                                    &mut command,
                                )
                            })
                            .inner;
                        if let Some(source) = response.dnd_release_payload::<StepDrag>() {
                            command = Some(StepCommand::Move(source.0, index));
                        }
                        if response.dnd_hover_payload::<StepDrag>().is_some() {
                            ui.painter().rect_stroke(
                                response.rect,
                                5,
                                Stroke::new(1.0, INK),
                                StrokeKind::Inside,
                            );
                        }
                    }
                });
            if let Some(command) = command {
                self.step_command(ui, command);
            }
            if let Some(index) = self.selected
                && index < self.settings.steps.len()
            {
                ui.add_space(10.0);
                ui.label(display(format!("Edit step {}", index + 1), 15.0));
                let target = Target::Step(index);
                let timer = self
                    .pick
                    .filter(|(value, _)| *value == target)
                    .map(|(_, timer)| timer);
                let can_capture = self.can_capture();
                match &mut self.settings.steps[index] {
                    Action::Key(action) => {
                        if key_fields(ui, action, self.capture == Some(target), can_capture) {
                            self.begin_capture(target);
                        }
                    }
                    Action::Mouse(action) => {
                        if mouse_fields(ui, action, timer) {
                            self.toggle_picker(target);
                        }
                    }
                }
            }
        }
        interval_field(ui, &mut self.settings.sequence_timing, true);
        repeat_field(ui, &mut self.settings.sequence_timing, true);
    }

    fn step_command(&mut self, ui: &mut Ui, command: StepCommand) {
        match command {
            StepCommand::Select(index) => self.select_step(Some(index)),
            StepCommand::Remove(index) if index < self.settings.steps.len() => {
                self.settings.steps.remove(index);
                let len = self.settings.steps.len();
                self.select_step((len > 0).then(|| index.min(len - 1)));
            }
            // A drag payload can outlive the step it was made for.
            StepCommand::Move(from, to)
                if from != to && from.max(to) < self.settings.steps.len() =>
            {
                let step = self.settings.steps.remove(from);
                self.settings.steps.insert(to, step);
                self.select_step(Some(to));
                self.focus_step = Some(to);
                ui.ctx().request_repaint();
            }
            StepCommand::Remove(_) | StepCommand::Move(..) => {}
        }
    }

    fn run_panel(&mut self, ui: &mut Ui) {
        let active = self.engine.status();
        let mode = active
            .as_ref()
            .map_or(self.settings.mode, |status| status.mode);
        let last = self
            .engine
            .last
            .as_ref()
            .filter(|status| status.mode == mode);
        let status = active.as_ref().or(last);
        let (label, timing, unit) = match mode {
            Mode::Keyboard => (
                self.settings.key.summary(),
                self.settings.key_timing,
                "key presses",
            ),
            Mode::Mouse => (
                self.settings.mouse.summary(),
                self.settings.mouse_timing,
                "clicks",
            ),
            Mode::Sequence => (
                format!("{} steps", self.settings.steps.len()),
                self.settings.sequence_timing,
                "steps completed",
            ),
        };
        let mut title = active.as_ref().map_or_else(
            || format!("{label} · {}", timing.summary()),
            |run| run.label.clone(),
        );
        let mut tag = "Ready";
        let mut progress = None;
        if let Some(run) = status {
            match &run.phase {
                Phase::Countdown(timer) => {
                    tag = "Starting";
                    title = format!("{} · in {} s", run.label, whole_seconds(*timer));
                    progress = Some(timer.progress());
                }
                Phase::Running => {
                    tag = if self.engine.stopping() {
                        "Stopping"
                    } else {
                        "Running"
                    };
                    if let Some(timer) = run.hold {
                        title = format!("{} · {} s left", run.label, whole_seconds(timer));
                        progress = Some(timer.progress());
                    } else if run.steps > 1 {
                        title = run_position(run);
                    }
                }
                Phase::Complete => tag = "Completed",
                Phase::Stopped => tag = "Stopped",
                Phase::Failed(error) => {
                    tag = "Input error";
                    title = error.clone();
                }
            }
        }
        let can_run = self.settings.mode != Mode::Sequence || !self.settings.steps.is_empty();
        if !can_run && active.is_none() && last.is_none() {
            tag = "Add steps to run";
        }
        let count = status.map_or(0, |item| item.completed).to_string();
        let elapsed = status.map_or(Duration::ZERO, Status::elapsed).as_millis();
        let gap = active.as_ref().map_or(timing.interval(), |item| item.gap);

        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(PAPER);
        visuals.text_edit_bg_color = Some(INK);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, PANEL_LINE);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.bg_fill = PANEL_LINE;
            widget.weak_bg_fill = PANEL_LINE;
            widget.bg_stroke = Stroke::new(1.0, PANEL_LINE);
            widget.fg_stroke = Stroke::new(1.0, PAPER);
        }
        ui.spacing_mut().item_spacing.y = 5.0;
        run_status(ui, tag, active.is_some());
        ui.label(RichText::new(title).size(14.0).color(PANEL_TEXT));
        ui.add_space(2.0);
        ui.label(display(&count, if count.len() > 6 { 31.0 } else { 44.0 }).color(PAPER));
        ui.label(RichText::new(unit).size(13.0).color(PANEL_TEXT));
        if let Some(progress) = progress {
            run_progress(ui, progress);
        }
        ui.add_space(5.0);
        ui.separator();
        ui.add_space(5.0);
        ui.columns(2, |columns| {
            columns[0].label(RichText::new("Elapsed").size(12.0).color(PANEL_TEXT));
            columns[0].label(
                display(
                    format!(
                        "{:02}:{:02}.{}",
                        elapsed / 60_000,
                        elapsed / 1000 % 60,
                        elapsed / 100 % 10
                    ),
                    16.0,
                )
                .color(PAPER),
            );
            columns[1].label(RichText::new("Interval").size(12.0).color(PANEL_TEXT));
            columns[1].label(display(duration_label(gap), 16.0).color(PAPER));
        });
        ui.add_space(10.0);
        let shortcut = self.hotkey(Shortcut::Toggle).label();
        let stop = self.hotkey(Shortcut::Stop).label();
        if active.is_some() {
            if action_button(ui, "Stop run", &stop, true, !self.engine.stopping()).clicked() {
                self.engine.stop();
            }
        } else if action_button(ui, "Start run", &shortcut, false, can_run).clicked() {
            self.start(true);
        }
        if let Some(message) = &self.notice {
            ui.label(RichText::new(message).size(13.0).color(BEIGE));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(medium("Start delay", 13.0).color(PANEL_TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    DragValue::new(&mut self.settings.start_delay)
                        .range(0..=60)
                        .suffix(" s")
                        .speed(0.1),
                );
            });
        });
        let hint = if self.keyboard.is_some() {
            format!("{shortcut} starts now · {stop} stops")
        } else {
            "Global hotkeys are unavailable".into()
        };
        ui.label(RichText::new(hint).size(12.0).color(PANEL_TEXT));
    }
}

impl eframe::App for Clicko {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if self.hwnd == 0
            && let Ok(handle) = frame.window_handle()
            && let RawWindowHandle::Win32(window) = handle.as_raw()
        {
            self.hwnd = window.hwnd.get();
            platform::style_titlebar(self.hwnd);
        }
        if std::mem::take(&mut self.reset_window_size) {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(crate::WINDOW_SIZE.into()));
        }
        self.refresh(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        Frame::new()
            .fill(CANVAS)
            .inner_margin(Margin::symmetric(18, 12))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                self.navigation(ui);
                ui.separator();
                ui.add_space(10.0);
                let area = ui.available_rect_before_wrap();
                let show_run = !self.hotkey_page || self.engine.active();
                let run_width = (area.width() * 0.31).clamp(206.0, 255.0);
                let run_left = area.right() - run_width;
                let gutter = 18.0;
                let editor_right = if show_run {
                    run_left - gutter
                } else {
                    area.left() + area.width().min(640.0)
                };
                let editor = Rect::from_min_max(area.min, pos2(editor_right, area.bottom()));
                let summary = Rect::from_min_max(pos2(run_left, area.top()), area.max);

                let mut editor_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("settings")
                        .max_rect(editor)
                        .layout(Layout::top_down(Align::Min)),
                );
                editor_ui.set_clip_rect(editor.intersect(ui.clip_rect()));
                ScrollArea::vertical()
                    .id_salt("editor")
                    .max_height(editor.height())
                    .show(&mut editor_ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.editor(ui);
                    });

                if show_run {
                    let mut summary_ui = ui.new_child(
                        UiBuilder::new()
                            .id_salt("run-summary")
                            .max_rect(summary)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    Frame::new()
                        .fill(INK)
                        .corner_radius(12)
                        .inner_margin(14)
                        .show(&mut summary_ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            self.run_panel(ui);
                        });
                }
            });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "settings", &self.settings);
        storage.set_string("compact_window", "true".into());
    }

    /// eframe saves only when something changed, so a short interval is cheap
    /// and keeps edits if Windows ends the process at shutdown.
    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(5)
    }
}

fn same_hotkey(a: Chord, b: Chord) -> bool {
    a.mods == b.mods
        && a.key.vk == b.key.vk
        && (a.key.vk != 0x0D || a.key.extended == b.key.extended)
}

pub fn whole_seconds(timer: Countdown) -> u64 {
    timer.remaining().as_millis().div_ceil(1000) as u64
}

fn run_position(status: &Status) -> String {
    if status.steps > 1 {
        format!(
            "Step {} of {} · Pass {}",
            status.step, status.steps, status.cycle
        )
    } else if let Some(total) = status.total {
        format!("Run {} of {total}", status.cycle)
    } else {
        format!("Run {}", status.cycle)
    }
}
