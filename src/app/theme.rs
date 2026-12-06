pub use crate::appearance::{
    BEIGE, CANVAS, INK, LINE, MUTED, OUTLINE, PANEL, PANEL_LINE, PANEL_TEXT, PAPER,
};
use crate::appearance::{SPACE_BOLD, SPACE_MEDIUM, SPACE_REGULAR, SPACE_SEMIBOLD};
use eframe::egui::*;
use std::sync::Arc;

fn weight(name: &'static str) -> FontFamily {
    FontFamily::Name(name.into())
}

pub fn install_theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Space Grotesk Regular".into(),
        Arc::new(FontData::from_static(SPACE_REGULAR)),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Space Grotesk Regular".into());
    for (name, bytes) in [
        ("Space Grotesk Medium", SPACE_MEDIUM),
        ("Space Grotesk Semibold", SPACE_SEMIBOLD),
        ("Space Grotesk Bold", SPACE_BOLD),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut family = vec![name.to_owned()];
        family.extend(fonts.families[&FontFamily::Proportional].clone());
        fonts.families.insert(weight(name), family);
    }
    ctx.set_fonts(fonts);

    let mut style = Style {
        visuals: Visuals::light(),
        animation_time: 0.0,
        ..Default::default()
    };
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.interact_size = vec2(42.0, 34.0);
    style.spacing.button_padding = vec2(12.0, 5.0);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, weight("Space Grotesk Medium")),
    );

    let visual = &mut style.visuals;
    visual.override_text_color = Some(INK);
    visual.panel_fill = CANVAS;
    visual.window_fill = CANVAS;
    visual.extreme_bg_color = PANEL;
    visual.text_edit_bg_color = Some(PAPER);
    visual.faint_bg_color = PANEL;
    visual.window_stroke = Stroke::new(1.0, LINE);
    visual.selection.bg_fill = BEIGE;
    visual.selection.stroke = Stroke::new(1.0, INK);
    visual.hyperlink_color = INK;
    visual.warn_fg_color = INK;
    visual.error_fg_color = INK;

    let widgets = &mut visual.widgets;
    for (widget, fill, border) in [
        (&mut widgets.noninteractive, CANVAS, LINE),
        (&mut widgets.inactive, PAPER, OUTLINE),
        (&mut widgets.hovered, PANEL, OUTLINE),
        (&mut widgets.active, BEIGE, INK),
        (&mut widgets.open, BEIGE, INK),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, border);
        widget.fg_stroke = Stroke::new(1.0, INK);
        widget.corner_radius = 7.into();
        widget.expansion = 0.0;
    }
    ctx.set_theme(ThemePreference::Light);
    ctx.set_style_of(Theme::Light, style);
}

pub fn display(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, weight("Space Grotesk Semibold")))
        .color(INK)
}

pub fn medium(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, weight("Space Grotesk Medium")))
        .color(INK)
}

pub fn quiet(text: impl Into<String>) -> RichText {
    RichText::new(text).size(13.0).color(MUTED)
}

pub fn heading(ui: &mut Ui, title: &str, description: &str) {
    ui.label(display(title, 25.0));
    ui.label(quiet(description));
    ui.add_space(9.0);
}

pub fn brand_mark(ui: &mut Ui, texture: &TextureHandle) {
    ui.add(Image::new((texture.id(), vec2(32.0, 32.0))));
    ui.label(RichText::new("Clicko").font(FontId::new(19.0, weight("Space Grotesk Bold"))));
}

pub fn window_icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../assets/logo.png"))
        .expect("decode the bundled Clicko mark")
}

pub fn brand_texture(ctx: &Context) -> TextureHandle {
    let IconData {
        rgba,
        width,
        height,
    } = window_icon();
    ctx.load_texture(
        "Clicko",
        ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba),
        TextureOptions::LINEAR,
    )
}

pub fn tab(ui: &mut Ui, label: &str, selected: bool) -> Response {
    segment(ui, label, selected, 0.0, Role::Tab)
}

pub fn segment(ui: &mut Ui, label: &str, selected: bool, width: f32, role: Role) -> Response {
    let font = FontId::new(14.0, weight("Space Grotesk Medium"));
    let color = if selected { INK } else { MUTED };
    let galley = ui.painter().layout_no_wrap(label.into(), font, color);
    let (rect, response) = ui.allocate_exact_size(
        vec2(width.max(galley.size().x + 20.0), 31.0),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(role, ui.is_enabled(), selected, label));
    let activity =
        ui.ctx()
            .animate_bool_with_time(response.id, selected || response.hovered(), 0.11);
    let border = if response.has_focus() {
        Stroke::new(1.5, INK)
    } else if selected {
        Stroke::new(1.0, LINE)
    } else {
        Stroke::NONE
    };
    if activity > 0.0 || response.has_focus() {
        let target = if selected { PAPER } else { CANVAS };
        ui.painter().rect(
            rect,
            6,
            PANEL.lerp_to_gamma(target, activity),
            border,
            StrokeKind::Inside,
        );
    }
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn segment_group<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(PANEL)
        .corner_radius(9)
        .inner_margin(3)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(content).inner
        })
        .inner
}

pub fn overlay_button(ui: &mut Ui, active: bool) -> Response {
    let label = if active { "Overlay on" } else { "Overlay off" };
    let (rect, response) = ui.allocate_exact_size(vec2(105.0, 34.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), active, label));
    let (fill, border) = if !ui.is_enabled() {
        (PANEL, LINE)
    } else if response.has_focus() || response.is_pointer_button_down_on() {
        (BEIGE, INK)
    } else if active {
        (BEIGE, OUTLINE)
    } else if response.hovered() {
        (PANEL, OUTLINE)
    } else {
        (PAPER, OUTLINE)
    };
    let paint = ui.painter();
    paint.rect(rect, 8, fill, Stroke::new(1.0, border), StrokeKind::Inside);
    let indicator = Rect::from_center_size(rect.left_center() + vec2(13.0, 0.0), vec2(7.0, 7.0));
    paint.rect(
        indicator,
        0,
        if active { INK } else { fill },
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    paint.text(
        rect.left_center() + vec2(24.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.0, weight("Space Grotesk Medium")),
        INK,
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn run_status(ui: &mut Ui, text: &str, active: bool) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
        ui.painter().rect(
            rect,
            0,
            if active { BEIGE } else { INK },
            Stroke::new(1.0, PANEL_TEXT),
            StrokeKind::Inside,
        );
        ui.label(medium(text, 13.0).color(PAPER));
    });
}

pub fn run_progress(ui: &mut Ui, progress: f32) {
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
    ui.painter().rect_filled(track, 2, PANEL_LINE);
    ui.painter().rect_filled(
        Rect::from_min_size(track.min, vec2(track.width() * progress, track.height())),
        2,
        BEIGE,
    );
}

pub fn action_button(
    ui: &mut Ui,
    label: &str,
    shortcut: &str,
    stop: bool,
    enabled: bool,
) -> Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 43.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        let (fill, text, border) = if !enabled {
            (PANEL_LINE, PANEL_TEXT, PANEL_LINE)
        } else if stop {
            (if response.hovered() { PAPER } else { BEIGE }, INK, INK)
        } else if response.hovered() {
            (BEIGE, INK, LINE)
        } else {
            (CANVAS, INK, LINE)
        };
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect(rect, 10, fill, Stroke::new(1.0, border), StrokeKind::Inside);
        if response.has_focus() {
            painter.rect_stroke(
                rect.shrink(3.0),
                3,
                Stroke::new(1.0, text),
                StrokeKind::Inside,
            );
        }
        let center = rect.left_center() + vec2(16.0, 0.0);
        if stop {
            painter.rect_filled(Rect::from_center_size(center, vec2(8.0, 8.0)), 0, text);
        } else {
            painter.add(Shape::convex_polygon(
                vec![
                    center + vec2(-3.0, -5.0),
                    center + vec2(5.0, 0.0),
                    center + vec2(-3.0, 5.0),
                ],
                text,
                Stroke::NONE,
            ));
        }
        let name = painter.layout_no_wrap(
            label.into(),
            FontId::new(14.0, weight("Space Grotesk Semibold")),
            text,
        );
        let binding = painter.layout_no_wrap(
            shortcut.into(),
            FontId::new(13.0, weight("Space Grotesk Medium")),
            text,
        );
        let name_pos = rect.left_center() + vec2(29.0, -name.size().y / 2.0);
        if name_pos.x + name.size().x + 12.0 + binding.size().x < rect.right() - 12.0 {
            painter.galley(
                rect.right_center() - vec2(12.0 + binding.size().x, binding.size().y / 2.0),
                binding,
                text,
            );
        }
        painter.galley(name_pos, name, text);
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{label} · {shortcut}"))
    })
    .inner
}
