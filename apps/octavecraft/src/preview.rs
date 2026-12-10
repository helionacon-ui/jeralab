//! The Android UI in a desktop window, sized like a device:
//! `cargo run -p octavecraft --bin octavecraft-preview -- --device a54` (or `tab`, or nothing).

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
    let data = std::env::var_os("OCTAVECRAFT_DATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share/octavecraft")))
        .unwrap_or_else(|| std::path::PathBuf::from("octavecraft-data"));
    let options =
        eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(size).with_title("OctaveCraft"), ..Default::default() };
    eframe::run_native(
        octavecraft::APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(octavecraft::App::new(cc, Box::new(octavecraft::NoPlatform), data)))),
    )
}
