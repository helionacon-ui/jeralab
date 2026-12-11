//! The Android UI in a desktop window, sized like a device:
//! `cargo run -p jeralab --bin jeralab-preview -- --device a54` (or `tab`, or nothing).

fn main() -> eframe::Result<()> {
    #[cfg(not(target_os = "android"))]
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let device = args.iter().position(|a| a == "--device").and_then(|i| args.get(i + 1)).map(String::as_str);
    // Galaxy A54: 1080×2340 px at 2.625 → about 411×891 dp. Tab S9 FE landscape: 1280×800 dp.
    let size = match device {
        Some("a54") => [411.0, 891.0],
        Some("tab") => [1280.0, 800.0],
        _ => [1200.0, 780.0],
    };
    let data = std::env::var_os("JERALAB_DATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share/jeralab")))
        .unwrap_or_else(|| std::path::PathBuf::from("jeralab-data"));
    let options =
        eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(size).with_title("JeraMath"), ..Default::default() };
    eframe::run_native(
        jeralab::APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(jeralab::App::new(cc, Box::new(Bars { size, ppp: cc.egui_ctx.pixels_per_point() }), data)))),
    )
}

/// Pretends system bars and an on-screen keyboard: `JERALAB_INSETS=top,bottom` in points,
/// and the keyboard (300 points) while a text field has the focus if `JERALAB_KEYBOARD` is set.
struct Bars {
    size: [f32; 2],
    ppp: f32,
}

static KEYBOARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl jeralab::Platform for Bars {
    fn content_rect(&self) -> Option<[i32; 4]> {
        let insets = std::env::var("JERALAB_INSETS").ok()?;
        let mut parts = insets.split(',').filter_map(|p| p.trim().parse::<f32>().ok());
        let (top, mut bottom) = (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0));
        if KEYBOARD.load(std::sync::atomic::Ordering::Relaxed) {
            bottom += 300.0;
        }
        let px = |v: f32| (v * self.ppp) as i32;
        Some([0, px(top), px(self.size[0]), px(self.size[1] - bottom)])
    }
    fn soft_keyboard(&self, show: bool) {
        if std::env::var_os("JERALAB_KEYBOARD").is_some() {
            KEYBOARD.store(show, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
