//! The Android UI in a desktop window, sized like a device:
//! `cargo run -p jeralab --bin jeralab-preview -- --device a54` (or `tab`, or nothing).
//! This desktop preview does not exist on the web (WASM) target; there the browser
//! entry point in `web.rs` runs the app instead, so this bin compiles to nothing.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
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
    // `--size 1800x1000`: any other window size, to look at big diagrams.
    let size = args
        .iter()
        .position(|a| a == "--size")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.split_once('x'))
        .and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]))
        .unwrap_or(size);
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
#[cfg(not(target_arch = "wasm32"))]
struct Bars {
    size: [f32; 2],
    ppp: f32,
}

#[cfg(not(target_arch = "wasm32"))]
static KEYBOARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(not(target_arch = "wasm32"))]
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

    // On the desktop, a local folder stands in for the phone's Download/JeraMath so the
    // export/import buttons can be tried out. Set JERALAB_DOWNLOADS to choose it.
    fn has_downloads(&self) -> bool {
        true
    }
    fn export_to_downloads(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let dir = downloads_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let p = dir.join(name);
        std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
        Ok(p.display().to_string())
    }
    fn list_downloads(&self) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(downloads_dir()) else { return Vec::new() };
        rd.filter_map(Result::ok).filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().to_string()).collect()
    }
    fn read_download(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(downloads_dir().join(name)).map_err(|e| e.to_string())
    }
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn downloads_dir() -> std::path::PathBuf {
    std::env::var_os("JERALAB_DOWNLOADS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("jeralab-descargas").join("JeraMath"))
}
