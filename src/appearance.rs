use eframe::egui::Color32;

pub const PAPER: Color32 = Color32::WHITE;
pub const CANVAS: Color32 = Color32::from_rgb(248, 246, 241);
pub const INK: Color32 = Color32::from_rgb(25, 25, 25);
pub const PANEL: Color32 = Color32::from_rgb(240, 236, 228);
pub const BEIGE: Color32 = Color32::from_rgb(237, 229, 215);
pub const LINE: Color32 = Color32::from_rgb(218, 208, 193);
pub const OUTLINE: Color32 = Color32::from_rgb(181, 169, 151);
pub const MUTED: Color32 = Color32::from_rgb(86, 79, 69);
pub const PANEL_LINE: Color32 = Color32::from_rgb(64, 60, 54);
pub const PANEL_TEXT: Color32 = Color32::from_rgb(205, 196, 182);

pub fn win32_color(color: Color32) -> u32 {
    let [red, green, blue, _] = color.to_array();
    u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
}

pub const SPACE_REGULAR: &[u8] = include_bytes!("../assets/space-grotesk-400.ttf");
pub const SPACE_MEDIUM: &[u8] = include_bytes!("../assets/space-grotesk-500.ttf");
pub const SPACE_SEMIBOLD: &[u8] = include_bytes!("../assets/space-grotesk-600.ttf");
pub const SPACE_BOLD: &[u8] = include_bytes!("../assets/space-grotesk-700.ttf");
