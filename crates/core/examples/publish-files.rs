//! Writes the publishing files for FluidStore itself into a folder, so CI can try them without sending anything.
use fluidstore_core::publish::{files, Project};
use serde_json::json;

fn main() {
    let (dir, version) =
        (std::env::args().nth(1).expect("a folder"), std::env::args().nth(2).expect("a version"));
    let p = json!({ "project": { "repo": "Lin8x/FluidStore", "own": true, "login": "Lin8x", "name": "FluidStore", "summary": "One store for every kind of app", "license": "Apache-2.0", "version": version, "on": ["snap", "aur", "winget", "choco"], "takes": { "linux": "FluidStore-linux-x86_64.AppImage", "windows": "FluidStore-windows-x64-setup.exe" } } });
    for (path, t) in files(&Project::read(&p).expect("a project")) {
        let f = std::path::Path::new(&dir).join(path);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, t).unwrap();
    }
}
