//! Makes sure `../dist/index.html` exists before `tauri_build` runs.
//!
//! `tauri::generate_context!()` panics at compile time when `frontendDist`
//! (`../dist`) doesn't exist, so a fresh clone with no `npm run build` would
//! not even compile. When the folder has no `index.html`, this writes a
//! placeholder page saying the frontend isn't built; `npm run build`
//! replaces it (Vite empties `dist` first). `dist/` is gitignored.

use std::path::Path;

const PLACEHOLDER: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Hand, Knee &amp; Foot</title></head><body><h1>Frontend not built</h1><p>Run <code>npm ci</code> and <code>npm run build</code> in <code>apps/tauri</code>, then build again.</p></body></html>\n";

fn main() {
    let index = Path::new("../dist/index.html");
    if !index.exists() {
        std::fs::create_dir_all("../dist").expect("create ../dist");
        std::fs::write(index, PLACEHOLDER).expect("write the placeholder ../dist/index.html");
    }
    println!("cargo:rerun-if-changed=../dist/index.html");
    tauri_build::build()
}
