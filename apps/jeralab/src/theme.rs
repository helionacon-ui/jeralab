//! A light desktop look in the way numerical-computing environments usually look: white
//! panels on a pale grey-blue frame, black text, monospaced command window and editor, models
//! drawn in black on white. The accent is the control-engineering blue (#1f4fd1).

use egui::Color32;

pub struct Palette {
    pub accent: Color32,
    /// The frame around panels (toolbar, status bar, headers).
    pub chrome: Color32,
    pub header: Color32,
    pub canvas: Color32,
    pub dots: Color32,
    pub block: Color32,
    pub block_border: Color32,
    pub link: Color32,
    pub error: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub plot_bg: Color32,
    pub grid: Color32,
    pub axis: Color32,
    pub series: [Color32; 7],
    // The script editor's colours.
    pub keyword: Color32,
    pub comment: Color32,
    pub string: Color32,
    pub number: Color32,
    pub prompt: Color32,
    /// The triangle of «run» buttons.
    pub run: Color32,
    /// Icons: their outline and their fills.
    pub icon_line: Color32,
    pub icon_dark: Color32,
    pub icon_yellow: Color32,
    pub icon_yellow_light: Color32,
    pub icon_blue_light: Color32,
    pub icon_green_light: Color32,
}

/// One palette: the app is always light, as such desktops are.
pub fn palette(_dark: bool) -> Palette {
    Palette {
        accent: Color32::from_rgb(0x1f, 0x4f, 0xd1),
        chrome: Color32::from_rgb(0xe9, 0xed, 0xf5),
        header: Color32::from_rgb(0xd9, 0xe1, 0xf0),
        canvas: Color32::WHITE,
        dots: Color32::from_rgb(0xe3, 0xe7, 0xef),
        block: Color32::WHITE,
        block_border: Color32::from_rgb(0x1a, 0x1a, 0x1a),
        link: Color32::from_rgb(0x1a, 0x1a, 0x1a),
        error: Color32::from_rgb(0xc6, 0x28, 0x28),
        text: Color32::from_rgb(0x10, 0x10, 0x10),
        text_dim: Color32::from_rgb(0x55, 0x5b, 0x6a),
        plot_bg: Color32::WHITE,
        grid: Color32::from_rgb(0xe2, 0xe5, 0xec),
        axis: Color32::from_rgb(0x40, 0x40, 0x40),
        // Line colours for successive plots: blue, orange, a darker yellow, purple, green, cyan, red.
        series: [
            Color32::from_rgb(0x1f, 0x5f, 0xc8),
            Color32::from_rgb(0xe0, 0x6c, 0x1a),
            Color32::from_rgb(0xd1, 0xa3, 0x13),
            Color32::from_rgb(0x7d, 0x3c, 0x9e),
            Color32::from_rgb(0x52, 0x9e, 0x2c),
            Color32::from_rgb(0x2f, 0xa7, 0xd6),
            Color32::from_rgb(0xa8, 0x24, 0x3a),
        ],
        keyword: Color32::from_rgb(0x1f, 0x3f, 0xd8),
        comment: Color32::from_rgb(0x2a, 0x82, 0x2e),
        string: Color32::from_rgb(0x9b, 0x2c, 0xb8),
        number: Color32::from_rgb(0x10, 0x10, 0x10),
        prompt: Color32::from_rgb(0x30, 0x30, 0x30),
        run: Color32::from_rgb(0x1e, 0x8e, 0x3e),
        icon_line: Color32::from_rgb(0x2b, 0x33, 0x45),
        icon_dark: Color32::from_rgb(0x24, 0x2c, 0x3d),
        icon_yellow: Color32::from_rgb(0xf2, 0xb5, 0x3a),
        icon_yellow_light: Color32::from_rgb(0xfb, 0xdc, 0x8c),
        icon_blue_light: Color32::from_rgb(0xbf, 0xd2, 0xfa),
        icon_green_light: Color32::from_rgb(0x9b, 0xe0, 0xa8),
    }
}

/// A plot format letter (`'r'`, `'k'`…) as a colour.
pub fn letter_color(c: char, _dark: bool) -> Option<Color32> {
    Some(match c {
        'r' => Color32::from_rgb(0xe0, 0x1b, 0x1b),
        'g' => Color32::from_rgb(0x1c, 0xa3, 0x2a),
        'b' => Color32::from_rgb(0x1b, 0x2f, 0xe0),
        'c' => Color32::from_rgb(0x10, 0xb8, 0xc8),
        'm' => Color32::from_rgb(0xc8, 0x20, 0xc8),
        'y' => Color32::from_rgb(0xd8, 0xc0, 0x00),
        'k' => Color32::from_rgb(0x10, 0x10, 0x10),
        'w' => Color32::from_rgb(0xf0, 0xf0, 0xf0),
        _ => return None,
    })
}

/// Light visuals, the accent, and finger-sized controls on touch screens.
pub fn apply(ctx: &egui::Context, touch: bool) {
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        let pal = palette(false);
        style.visuals = egui::Visuals::light();
        style.visuals.selection.bg_fill = pal.accent.gamma_multiply(0.30);
        style.visuals.selection.stroke.color = pal.accent;
        style.visuals.hyperlink_color = pal.accent;
        style.visuals.widgets.hovered.bg_stroke.color = pal.accent;
        style.visuals.panel_fill = pal.chrome;
        style.visuals.window_fill = Color32::WHITE;
        style.visuals.extreme_bg_color = Color32::WHITE;
        style.visuals.faint_bg_color = Color32::from_rgb(0xf4, 0xf6, 0xfa);
        if touch {
            style.spacing.interact_size.y = 40.0;
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.scroll.bar_width = 10.0;
        }
        for (ts, font) in style.text_styles.iter_mut() {
            font.size = match ts {
                egui::TextStyle::Heading => 19.0,
                egui::TextStyle::Body | egui::TextStyle::Button => {
                    if touch {
                        16.0
                    } else {
                        14.5
                    }
                }
                egui::TextStyle::Monospace => {
                    if touch {
                        15.0
                    } else {
                        14.0
                    }
                }
                egui::TextStyle::Small => 12.0,
                _ => font.size,
            };
        }
    });
}
