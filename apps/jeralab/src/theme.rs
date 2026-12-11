//! A light desktop look in the way numerical-computing environments usually look: white
//! panels on a pale grey-blue frame, black text, monospaced command window and editor, models
//! drawn in black on white. The accent is the control-engineering blue (#1f4fd1).

use egui::Color32;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The index of the chosen theme in THEMES. Read by `palette`, so the whole app follows it.
static THEME: AtomicUsize = AtomicUsize::new(0);

pub fn current() -> usize {
    THEME.load(Ordering::Relaxed).min(THEMES.len() - 1)
}
pub fn set_theme(i: usize) {
    THEME.store(i.min(THEMES.len() - 1), Ordering::Relaxed);
}
pub fn set_theme_key(key: &str) {
    if let Some(i) = THEMES.iter().position(|t| t.key == key) {
        set_theme(i);
    }
}
pub fn current_key() -> &'static str {
    THEMES[current()].key
}
pub fn dark_mode() -> bool {
    THEMES[current()].dark
}
/// For the old light/dark toggle and migration: pick a default theme.
pub fn set_dark(dark: bool) {
    set_theme_key(if dark { "02_noche" } else { "01_estudio" });
}

fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// For the theme picker: how many themes, each one's name, and its (panel, accent, text) colours.
pub fn theme_count() -> usize {
    THEMES.len()
}
pub fn theme_name(i: usize) -> &'static str {
    THEMES[i.min(THEMES.len() - 1)].name
}
pub fn theme_preview(i: usize) -> (Color32, Color32, Color32) {
    let t = &THEMES[i.min(THEMES.len() - 1)];
    (rgb(t.panel), rgb(t.accent), rgb(t.text))
}

/// One theme in short form; `build` fills a full Palette from it.
pub struct ThemeSpec {
    pub key: &'static str,
    pub name: &'static str,
    pub dark: bool,
    accent: u32,
    panel: u32,
    chrome: u32,
    field: u32,
    text: u32,
    dim: u32,
    border: u32,
    kw: u32,
    string: u32,
    comment: u32,
    line: u32,
}

const LIGHT_SERIES: [u32; 7] = [0x1f5fc8, 0xe06c1a, 0xd1a313, 0x7d3c9e, 0x529e2c, 0x2fa7d6, 0xa8243a];
const DARK_SERIES: [u32; 7] = [0x5b8bf0, 0xff9f45, 0xf0cf4a, 0xb077d6, 0x6fc24a, 0x4fc3e8, 0xff7084];

fn build(t: &ThemeSpec) -> Palette {
    let series_src = if t.dark { DARK_SERIES } else { LIGHT_SERIES };
    let mut series = series_src.map(rgb);
    series[1] = rgb(t.line); // the theme's own second line colour
    Palette {
        accent: rgb(t.accent),
        chrome: rgb(t.chrome),
        header: rgb(t.chrome),
        panel: rgb(t.panel),
        canvas: rgb(t.field),
        dots: rgb(t.border),
        block: rgb(t.panel),
        block_border: rgb(t.text),
        link: rgb(t.text),
        error: if t.dark { rgb(0xff6b6b) } else { rgb(0xc62828) },
        text: rgb(t.text),
        text_dim: rgb(t.dim),
        plot_bg: rgb(t.field),
        grid: rgb(t.border),
        axis: rgb(t.dim),
        series,
        keyword: rgb(t.kw),
        comment: rgb(t.comment),
        string: rgb(t.string),
        number: rgb(t.text),
        prompt: rgb(t.dim),
        run: if t.dark { rgb(0x35c15f) } else { rgb(0x1e8e3e) },
        icon_line: rgb(t.dim),
        icon_dark: rgb(t.dim),
        icon_yellow: rgb(0xf2b53a),
        icon_yellow_light: if t.dark { rgb(0xc9a860) } else { rgb(0xfbdc8c) },
        icon_blue_light: if t.dark { rgb(0x3f5582) } else { rgb(0xbfd2fa) },
        icon_green_light: if t.dark { rgb(0x4e8c5e) } else { rgb(0x9be0a8) },
    }
}

#[rustfmt::skip]
pub const THEMES: &[ThemeSpec] = &[
    ThemeSpec{key:"01_estudio",name:"Estudio (claro)",dark:false,accent:0x1f4fd1,panel:0xffffff,chrome:0xeef1f6,field:0xffffff,text:0x141a24,dim:0x6b7686,border:0xe4e8f0,kw:0x1f3fd8,string:0x9b2cb8,comment:0x2a822e,line:0xe0761a},
    ThemeSpec{key:"02_noche",name:"Noche (oscuro)",dark:true,accent:0x4f8bf0,panel:0x161b22,chrome:0x11161d,field:0x0e1217,text:0xe6edf3,dim:0x8b949e,border:0x262d36,kw:0x79a6ff,string:0xd58ae6,comment:0x6fbf72,line:0xf0883e},
    ThemeSpec{key:"03_pizarra",name:"Pizarra (minimal)",dark:false,accent:0x2563eb,panel:0xffffff,chrome:0xf4f4f7,field:0xffffff,text:0x1d1d22,dim:0x8a8a92,border:0xececf0,kw:0x2563eb,string:0xa21caf,comment:0x15803d,line:0xe67e22},
    ThemeSpec{key:"04_material",name:"Material",dark:false,accent:0x1b5fd1,panel:0xffffff,chrome:0xeceff6,field:0xf7f9fc,text:0x1a1c20,dim:0x5f6672,border:0xe3e7f0,kw:0x1b5fd1,string:0x8e24aa,comment:0x2e7d32,line:0xf57c00},
    ThemeSpec{key:"05_cristal",name:"Cristal (azul)",dark:true,accent:0x7aa2ff,panel:0x27467f,chrome:0x1f3a6e,field:0x1a2b54,text:0xeef2fb,dim:0xaebbd8,border:0x3a5699,kw:0x9db8ff,string:0xe0a6f0,comment:0x8fe0a0,line:0xffb66b},
    ThemeSpec{key:"06_carbon",name:"Carbón (negro)",dark:true,accent:0x5b8bf0,panel:0x0d0d10,chrome:0x0a0a0c,field:0x000000,text:0xf0f0f3,dim:0x7d7d85,border:0x1c1c20,kw:0x79a6ff,string:0xd58ae6,comment:0x6fbf72,line:0xff9f45},
    ThemeSpec{key:"07_solar_claro",name:"Solar (claro cálido)",dark:false,accent:0x268bd2,panel:0xfdf6e3,chrome:0xeee8d5,field:0xfdf6e3,text:0x073642,dim:0x93a1a1,border:0xe4ddc8,kw:0x859900,string:0x2aa198,comment:0x93a1a1,line:0xcb4b16},
    ThemeSpec{key:"08_solar_oscuro",name:"Solar (oscuro)",dark:true,accent:0x268bd2,panel:0x073642,chrome:0x001f27,field:0x00222b,text:0xeee8d5,dim:0x839496,border:0x0a3a46,kw:0x859900,string:0x2aa198,comment:0x586e75,line:0xcb4b16},
    ThemeSpec{key:"09_nordico",name:"Nórdico",dark:true,accent:0x88c0d0,panel:0x3b4252,chrome:0x2b303b,field:0x292e39,text:0xeceff4,dim:0xa7b0c0,border:0x434c5e,kw:0x81a1c1,string:0xa3be8c,comment:0x616e88,line:0xd08770},
    ThemeSpec{key:"10_dracula",name:"Drácula",dark:true,accent:0xbd93f9,panel:0x343746,chrome:0x21222c,field:0x21222c,text:0xf8f8f2,dim:0xa6accd,border:0x44475a,kw:0xff79c6,string:0xf1fa8c,comment:0x6272a4,line:0xffb86c},
    ThemeSpec{key:"11_monokai",name:"Monokai",dark:true,accent:0x66d9ef,panel:0x2f302a,chrome:0x1f201b,field:0x1f201b,text:0xf8f8f2,dim:0xa6a692,border:0x3b3c34,kw:0xf92672,string:0xe6db74,comment:0x75715e,line:0xfd971f},
    ThemeSpec{key:"12_papel",name:"Papel (sepia)",dark:false,accent:0xa0522d,panel:0xfffdf8,chrome:0xf1ead9,field:0xfffdf8,text:0x3a342b,dim:0x948b78,border:0xe7dfcd,kw:0x8a6d3b,string:0xa0522d,comment:0x7d8c5a,line:0x6b8e23},
    ThemeSpec{key:"13_bosque",name:"Bosque (verde)",dark:false,accent:0x2e7d4f,panel:0xffffff,chrome:0xf2f6f1,field:0xffffff,text:0x17241a,dim:0x5e7362,border:0xe2ebe2,kw:0x2e7d4f,string:0x9b6fb8,comment:0x7a8c5a,line:0xd98841},
    ThemeSpec{key:"14_oceano",name:"Océano (turquesa)",dark:false,accent:0x0e7490,panel:0xffffff,chrome:0xeef5f8,field:0xffffff,text:0x0f2730,dim:0x567883,border:0xdde9ee,kw:0x0e7490,string:0x9333ea,comment:0x2e8b57,line:0xe07a1a},
    ThemeSpec{key:"16_neon",name:"Neón (cibernético)",dark:true,accent:0x00e5ff,panel:0x0f1626,chrome:0x070a12,field:0x070a12,text:0xd6e4ff,dim:0x6d7fa8,border:0x1a2540,kw:0xff3d81,string:0xc792ea,comment:0x4a6fa5,line:0xff3d81},
    ThemeSpec{key:"17_grafito",name:"Grafito (gris)",dark:false,accent:0x334155,panel:0xffffff,chrome:0xf4f4f6,field:0xffffff,text:0x1f2024,dim:0x6c6f78,border:0xe6e6ea,kw:0x334155,string:0x8e44ad,comment:0x4a7a4a,line:0xe07a1a},
    ThemeSpec{key:"18_menta",name:"Menta (fresco)",dark:false,accent:0x10b981,panel:0xffffff,chrome:0xf0faf5,field:0xffffff,text:0x10241b,dim:0x5a7a6c,border:0xdcefe6,kw:0x0ea5a5,string:0x9333ea,comment:0x2e8b57,line:0xe0761a},
    ThemeSpec{key:"20_indigo",name:"Índigo (violeta)",dark:false,accent:0x4f46e5,panel:0xffffff,chrome:0xf1f1fb,field:0xffffff,text:0x1a1a2e,dim:0x666684,border:0xe4e4f3,kw:0x4f46e5,string:0x9333ea,comment:0x2e7d4f,line:0xe0761a},
];

pub struct Palette {
    pub accent: Color32,
    /// The frame around panels (toolbar, status bar, headers).
    pub chrome: Color32,
    pub header: Color32,
    /// The main background of panels and windows (white in light, near-black in dark).
    pub panel: Color32,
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

/// The colours of the chosen theme.
pub fn palette(_dark: bool) -> Palette {
    build(&THEMES[current()])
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

/// Visuals for the chosen theme, the accent, and finger-sized controls on touch screens.
pub fn apply(ctx: &egui::Context, touch: bool) {
    let dark = dark_mode();
    ctx.set_theme(if dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
    ctx.all_styles_mut(|style| {
        let pal = palette(dark);
        style.visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        style.visuals.override_text_color = Some(pal.text);
        style.visuals.selection.bg_fill = pal.accent.gamma_multiply(0.30);
        style.visuals.selection.stroke.color = pal.accent;
        style.visuals.hyperlink_color = pal.accent;
        style.visuals.widgets.hovered.bg_stroke.color = pal.accent;
        style.visuals.panel_fill = pal.chrome;
        style.visuals.window_fill = pal.panel;
        style.visuals.extreme_bg_color = pal.panel;
        style.visuals.faint_bg_color = if dark { Color32::from_rgb(0x20, 0x26, 0x31) } else { Color32::from_rgb(0xf4, 0xf6, 0xfa) };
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
