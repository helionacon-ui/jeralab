//! Colours and touch-sized spacing. The accent is the control-engineering blue
//! (#1f4fd1 on light, #7ea4ff on dark); backgrounds are tinted with it rather than plain white.

use egui::Color32;

pub struct Palette {
    pub accent: Color32,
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
    pub series: [Color32; 6],
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            accent: Color32::from_rgb(0x7e, 0xa4, 0xff),
            canvas: Color32::from_rgb(0x12, 0x16, 0x22),
            dots: Color32::from_rgb(0x2a, 0x32, 0x48),
            block: Color32::from_rgb(0x1c, 0x23, 0x36),
            block_border: Color32::from_rgb(0x4a, 0x5a, 0x80),
            link: Color32::from_rgb(0xa8, 0xb8, 0xdc),
            error: Color32::from_rgb(0xff, 0x6b, 0x6b),
            text: Color32::from_rgb(0xe8, 0xec, 0xf6),
            text_dim: Color32::from_rgb(0xa6, 0xb0, 0xc8),
            plot_bg: Color32::from_rgb(0x16, 0x1b, 0x2a),
            grid: Color32::from_rgb(0x2a, 0x32, 0x48),
            axis: Color32::from_rgb(0x6a, 0x76, 0x94),
            series: [
                Color32::from_rgb(0x7e, 0xa4, 0xff),
                Color32::from_rgb(0xff, 0xa3, 0x4d),
                Color32::from_rgb(0x5f, 0xd3, 0x8a),
                Color32::from_rgb(0xff, 0x6b, 0x9a),
                Color32::from_rgb(0xc9, 0x9b, 0xff),
                Color32::from_rgb(0x4f, 0xd6, 0xd6),
            ],
        }
    } else {
        Palette {
            accent: Color32::from_rgb(0x1f, 0x4f, 0xd1),
            canvas: Color32::from_rgb(0xee, 0xf2, 0xfc),
            dots: Color32::from_rgb(0xc8, 0xd3, 0xee),
            block: Color32::from_rgb(0xff, 0xff, 0xff),
            block_border: Color32::from_rgb(0x8a, 0x9c, 0xc8),
            link: Color32::from_rgb(0x3a, 0x48, 0x6e),
            error: Color32::from_rgb(0xc6, 0x28, 0x28),
            text: Color32::from_rgb(0x14, 0x1c, 0x30),
            text_dim: Color32::from_rgb(0x4a, 0x55, 0x70),
            plot_bg: Color32::from_rgb(0xfa, 0xfb, 0xff),
            grid: Color32::from_rgb(0xdd, 0xe3, 0xf2),
            axis: Color32::from_rgb(0x7a, 0x86, 0xa4),
            series: [
                Color32::from_rgb(0x1f, 0x4f, 0xd1),
                Color32::from_rgb(0xd9, 0x6a, 0x00),
                Color32::from_rgb(0x1e, 0x8e, 0x4a),
                Color32::from_rgb(0xc2, 0x18, 0x5b),
                Color32::from_rgb(0x7b, 0x3f, 0xc4),
                Color32::from_rgb(0x00, 0x83, 0x8f),
            ],
        }
    }
}

/// A plot format letter (`'r'`, `'k'`…) as a colour.
pub fn letter_color(c: char, dark: bool) -> Option<Color32> {
    Some(match c {
        'r' => Color32::from_rgb(0xd3, 0x2f, 0x2f),
        'g' => Color32::from_rgb(0x2e, 0x9d, 0x48),
        'b' => palette(dark).accent,
        'c' => Color32::from_rgb(0x00, 0xa5, 0xb5),
        'm' => Color32::from_rgb(0xb0, 0x3a, 0xc4),
        'y' => Color32::from_rgb(0xd4, 0xa5, 0x00),
        'k' => {
            if dark {
                Color32::from_rgb(0xdd, 0xdd, 0xdd)
            } else {
                Color32::from_rgb(0x20, 0x20, 0x20)
            }
        }
        'w' => Color32::WHITE,
        _ => return None,
    })
}

/// Applies the accent and finger-sized controls (`touch`: at least 44 points tall).
pub fn apply(ctx: &egui::Context, touch: bool) {
    ctx.all_styles_mut(|style| {
        let dark = style.visuals.dark_mode;
        let pal = palette(dark);
        style.visuals.selection.bg_fill = pal.accent.gamma_multiply(0.45);
        style.visuals.selection.stroke.color = pal.accent;
        style.visuals.hyperlink_color = pal.accent;
        style.visuals.widgets.hovered.bg_stroke.color = pal.accent;
        if !dark {
            style.visuals.panel_fill = Color32::from_rgb(0xf4, 0xf6, 0xfd);
            style.visuals.window_fill = Color32::from_rgb(0xf8, 0xf9, 0xfe);
            style.visuals.extreme_bg_color = Color32::WHITE;
        }
        if touch {
            style.spacing.interact_size.y = 44.0;
            style.spacing.button_padding = egui::vec2(12.0, 8.0);
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            style.spacing.scroll.bar_width = 10.0;
        }
        for (ts, font) in style.text_styles.iter_mut() {
            font.size = match ts {
                egui::TextStyle::Heading => 22.0,
                egui::TextStyle::Body | egui::TextStyle::Button => {
                    if touch {
                        17.0
                    } else {
                        15.0
                    }
                }
                egui::TextStyle::Monospace => {
                    if touch {
                        16.0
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
