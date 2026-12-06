use super::theme::*;
use super::whole_seconds;
use crate::engine::Countdown;
use crate::model::{
    Action, Chord, KeyAction, KeyMode, MODIFIERS, MouseAction, MouseButton, Point, Repeat, Timing,
    modifier,
};
use eframe::egui::*;
use std::time::Duration;

fn row<R>(ui: &mut Ui, label: &str, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let result = ui
        .horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(105.0, 37.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(105.0);
                    ui.label(medium(label, 14.0));
                },
            );
            ui.vertical(contents).inner
        })
        .inner;
    ui.add_space(3.0);
    ui.separator();
    ui.add_space(3.0);
    result
}

pub fn subtle_button(ui: &mut Ui, label: &str) -> Response {
    ui.add(Button::new(label).min_size(vec2(0.0, 34.0)))
        .on_hover_cursor(CursorIcon::PointingHand)
}

fn choice<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, choices: &[(T, &str)]) {
    segment_group(ui, |ui| {
        for &(candidate, label) in choices {
            if segment(ui, label, *value == candidate, 0.0, Role::Button).clicked() {
                *value = candidate;
            }
        }
    });
}

pub fn capture_button(
    ui: &mut Ui,
    chord: Chord,
    recording: bool,
    available: bool,
    width: f32,
) -> Response {
    let current = chord.label();
    let label = if recording {
        "Press a key…"
    } else {
        &current
    };
    let mut button = Button::new(medium(label, 14.0))
        .truncate()
        .min_size(vec2(width, 35.0));
    if recording {
        button = button.fill(BEIGE).stroke(Stroke::new(1.0, INK));
    }
    ui.add_enabled(available, button)
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if recording {
            "Click again to cancel"
        } else {
            "Click to capture a key or shortcut"
        })
}

pub fn key_fields(ui: &mut Ui, action: &mut KeyAction, recording: bool, available: bool) -> bool {
    let edit = row(ui, "Key or shortcut", |ui| {
        capture_button(ui, action.chord, recording, available, 124.0).clicked()
    });
    row(ui, "Action", |ui| {
        choice(
            ui,
            &mut action.mode,
            &[(KeyMode::Tap, "Tap"), (KeyMode::Hold, "Hold down")],
        );
    });
    row(ui, "Modifiers", |ui| {
        segment_group(ui, |ui| {
            for (bit, label) in MODIFIERS {
                let is_key = modifier(action.chord.key.vk) == bit;
                let selected = action.chord.mods & bit != 0 || is_key;
                if ui
                    .add_enabled_ui(!is_key, |ui| {
                        segment(ui, label, selected, 0.0, Role::Button)
                    })
                    .inner
                    .clicked()
                {
                    action.chord.mods ^= bit;
                }
            }
        });
    });
    if action.mode == KeyMode::Hold {
        row(ui, "Hold duration", |ui| {
            let mut seconds = action.hold_ms as f64 / 1000.0;
            if ui
                .add_sized(
                    [96.0, 35.0],
                    DragValue::new(&mut seconds)
                        .range(0.001..=86_400.0)
                        .speed(0.1)
                        .max_decimals(3)
                        .suffix(" s"),
                )
                .changed()
            {
                action.hold_ms = (seconds * 1000.0).round() as u64;
            }
        });
    }
    edit
}

pub fn mouse_fields(ui: &mut Ui, action: &mut MouseAction, picking: Option<Countdown>) -> bool {
    row(ui, "Mouse button", |ui| {
        ui.horizontal(|ui| {
            choice(
                ui,
                &mut action.button,
                &[
                    (MouseButton::Left, "Left"),
                    (MouseButton::Right, "Right"),
                    (MouseButton::Middle, "Middle"),
                ],
            );
            let extra = match action.button {
                MouseButton::Back | MouseButton::Forward => action.button.name(),
                _ => "Other",
            };
            ComboBox::from_id_salt("side-button")
                .width(58.0)
                .selected_text(extra)
                .show_ui(ui, |ui| {
                    for button in [MouseButton::Back, MouseButton::Forward] {
                        ui.selectable_value(&mut action.button, button, button.name());
                    }
                });
        });
    });
    row(ui, "Click type", |ui| {
        choice(
            ui,
            &mut action.double,
            &[(false, "Single"), (true, "Double")],
        );
    });
    row(ui, "Position", |ui| {
        let mut fixed = action.fixed.is_some();
        choice(
            ui,
            &mut fixed,
            &[(false, "Follow cursor"), (true, "Fixed point")],
        );
        if !fixed {
            action.fixed = None;
            return picking.is_some();
        }
        let point = action
            .fixed
            .get_or_insert_with(|| crate::platform::cursor().unwrap_or_default());
        let pick = ui
            .horizontal_wrapped(|ui| {
                point_field(ui, point);
                let caption = picking.map_or_else(
                    || "Pick point".into(),
                    |timer| format!("Cancel ({} s)", whole_seconds(timer)),
                );
                subtle_button(ui, &caption)
                    .on_hover_text("Move the cursor to the target within three seconds.")
                    .clicked()
            })
            .inner;
        if picking.is_some() {
            ui.label(quiet("Move the cursor to the point you want."));
        }
        pick
    })
}

fn point_field(ui: &mut Ui, point: &mut Point) {
    ui.add_sized(
        [72.0, 34.0],
        DragValue::new(&mut point.x).prefix("X  ").speed(1),
    );
    ui.add_sized(
        [72.0, 34.0],
        DragValue::new(&mut point.y).prefix("Y  ").speed(1),
    );
}

pub fn interval_field(ui: &mut Ui, timing: &mut Timing, sequence: bool) {
    row(
        ui,
        if sequence {
            "Step interval"
        } else {
            "Interval"
        },
        |ui| {
            let ms = timing.interval().as_millis() as u64;
            let mut fields = [ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (index, (unit, limit)) in [("h", 24), ("m", 59), ("s", 59), ("ms", 999)]
                    .into_iter()
                    .enumerate()
                {
                    ui.add_sized(
                        [if index == 3 { 45.0 } else { 38.0 }, 33.0],
                        DragValue::new(&mut fields[index]).range(0..=limit).speed(1),
                    )
                    .on_hover_text(match unit {
                        "h" => "Hours",
                        "m" => "Minutes",
                        "s" => "Seconds",
                        _ => "Milliseconds",
                    });
                    ui.label(quiet(unit));
                    ui.add_space(2.0);
                }
            });
            let [h, m, s, ms] = fields;
            timing.interval_ms = (h * 3_600_000 + m * 60_000 + s * 1000 + ms).clamp(1, 86_400_000);
            ui.label(quiet(format!(
                "{} between {}",
                duration_label(timing.interval()),
                if sequence { "steps" } else { "actions" }
            )));
        },
    );
}

pub fn duration_label(duration: Duration) -> String {
    if duration.as_secs() >= 60 {
        let seconds = duration.as_secs();
        if seconds.is_multiple_of(60) {
            format!("{} min", seconds / 60)
        } else {
            format!("{} min {} s", seconds / 60, seconds % 60)
        }
    } else if duration.as_secs() > 0 {
        format!("{} s", duration.as_secs_f64())
    } else {
        format!("{} ms", duration.as_millis())
    }
}

pub fn repeat_field(ui: &mut Ui, timing: &mut Timing, sequence: bool) {
    row(ui, "Repeat", |ui| {
        choice(
            ui,
            &mut timing.repeat,
            &[
                (Repeat::Fixed, if sequence { "Once" } else { "Fixed count" }),
                (Repeat::Forever, "Until stopped"),
            ],
        );
        if timing.repeat == Repeat::Fixed && !sequence {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [67.0, 34.0],
                    DragValue::new(&mut timing.count)
                        .range(1..=1_000_000)
                        .speed(1),
                );
                ui.label(quiet("times"));
            });
        }
    });
}
pub struct StepDrag(pub usize);

pub enum StepCommand {
    Select(usize),
    Move(usize, usize),
    Remove(usize),
}

#[derive(Clone, Copy)]
enum StepControl {
    Up,
    Down,
    Remove,
}

fn step_button(ui: &mut Ui, control: StepControl, enabled: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let label = match control {
            StepControl::Up => "Move step up",
            StepControl::Down => "Move step down",
            StepControl::Remove => "Remove step",
        };
        let (rect, response) = ui.allocate_exact_size(vec2(30.0, 36.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        let visuals = ui.style().interact(&response);
        let stroke = if response.has_focus() {
            Stroke::new(1.5, INK)
        } else {
            visuals.bg_stroke
        };
        let painter = ui.painter();
        painter.rect(rect, 5, visuals.bg_fill, stroke, StrokeKind::Inside);
        let center = rect.center();
        let stroke = Stroke::new(1.5, if enabled { INK } else { OUTLINE });
        match control {
            StepControl::Up | StepControl::Down => {
                let direction = if matches!(control, StepControl::Up) {
                    -1.0
                } else {
                    1.0
                };
                painter.add(Shape::line(
                    vec![
                        center + vec2(-4.0, -2.0 * direction),
                        center + vec2(0.0, 2.0 * direction),
                        center + vec2(4.0, -2.0 * direction),
                    ],
                    stroke,
                ));
            }
            StepControl::Remove => {
                painter.line_segment([center + vec2(-3.0, -3.0), center + vec2(3.0, 3.0)], stroke);
                painter.line_segment([center + vec2(-3.0, 3.0), center + vec2(3.0, -3.0)], stroke);
            }
        }
        response
            .on_hover_text(label)
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
    })
    .inner
}

pub fn step_row(
    ui: &mut Ui,
    index: usize,
    step: &Action,
    selected: bool,
    focus: bool,
    len: usize,
    command: &mut Option<StepCommand>,
) -> Response {
    let fill = if selected { PANEL } else { PAPER };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(5)
        .inner_margin(4)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (rect, grip) =
                    ui.allocate_exact_size(vec2(30.0, 36.0), Sense::click_and_drag());
                grip.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("Reorder step {}", index + 1))
                });
                if focus || grip.clicked() || grip.drag_started() {
                    grip.request_focus();
                }
                if grip.has_focus() || grip.hovered() {
                    ui.painter()
                        .rect_stroke(rect, 5, Stroke::new(1.0, INK), StrokeKind::Inside);
                }
                for x in [-2.6, 2.6] {
                    for y in [-5.2, 0.0, 5.2] {
                        ui.painter()
                            .circle_filled(rect.center() + vec2(x, y), 1.15, MUTED);
                    }
                }
                grip.dnd_set_drag_payload(StepDrag(index));
                if grip.has_focus() {
                    if ui.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::ArrowUp))
                        && index > 0
                    {
                        *command = Some(StepCommand::Move(index, index - 1));
                    }
                    if ui.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::ArrowDown))
                        && index + 1 < len
                    {
                        *command = Some(StepCommand::Move(index, index + 1));
                    }
                }
                grip.on_hover_cursor(CursorIcon::Grab)
                    .on_hover_text("Drag to reorder or use Ctrl + Up / Down");
                let caption = format!("{}.  {}", index + 1, step.summary());
                let width = (ui.available_width() - 102.0).max(0.0);
                if ui
                    .add_sized(
                        [width, 36.0],
                        Button::new(caption).selected(selected).truncate(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    *command = Some(StepCommand::Select(index));
                }
                if step_button(ui, StepControl::Up, index > 0) {
                    *command = Some(StepCommand::Move(index, index - 1));
                }
                if step_button(ui, StepControl::Down, index + 1 < len) {
                    *command = Some(StepCommand::Move(index, index + 1));
                }
                if step_button(ui, StepControl::Remove, true) {
                    *command = Some(StepCommand::Remove(index));
                }
            });
        })
        .response
}
