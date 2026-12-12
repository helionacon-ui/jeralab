//! Web (WASM) entry point: the same JeraMath app running in the browser,
//! so it opens in Safari on an iPhone or iPad (and any other browser) with no store.
//! On every other target this is an empty program; the real app is built by `trunk`.

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    // Panics show up in the browser console instead of a silent stop.
    console_error_panic_hook::set_once();

    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().expect("no window").document().expect("no document");
        let canvas = document
            .get_element_by_id("jeramath_canvas")
            .expect("no <canvas id=\"jeramath_canvas\">")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the element is not a canvas");
        eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(jeralab::App::new(cc, Box::new(WebPlatform), std::path::PathBuf::from("jeralab"))))),
            )
            .await
            .expect("failed to start JeraMath on the web");
    });
}

/// In the browser there is no device chrome, soft-keyboard control or shared
/// Downloads folder, so every platform hook keeps its default (no-op) behaviour.
#[cfg(target_arch = "wasm32")]
struct WebPlatform;

#[cfg(target_arch = "wasm32")]
impl jeralab::Platform for WebPlatform {}
