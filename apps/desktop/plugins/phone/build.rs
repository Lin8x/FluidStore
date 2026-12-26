fn main() {
    // The window can't call this plugin. Only the app's own Rust code does.
    tauri_plugin::Builder::new(&[]).android_path("android").build();
}
