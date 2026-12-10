# OctaveCraft: notes for agents

- Rust only (egui/eframe); Android through NativeActivity, same egui/winit forks as
  storytold/craft-launcher (branch `android`), pinned in the root `Cargo.toml`.
- Clean room: no GPL/LGPL/AGPL source may be read, copied, linked or shipped (GNU Octave
  included). Learn the script language and block behaviour from public documentation and
  textbooks only. Don't use other products' trademarks as feature names in user-facing text.
- Dependencies: permissive licences only (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0…).
- User-facing text is Spanish; engine error messages are English for now.
- Checks: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  The APK builds in `.github/workflows/android.yml`.
- Engine changes need a test in `crates/engine/tests/it/main.rs` that would fail without them.
