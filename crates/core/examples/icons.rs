//! Makes the finished web app icons: cargo run -p fluidstore-core --example icons <from> <to>
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for f in std::fs::read_dir(&a[0]).unwrap().flatten().map(|f| f.path()) {
        let to = std::path::Path::new(&a[1]).join(f.file_name().unwrap());
        match fluidstore_core::picture::finish(&std::fs::read(&f).unwrap()) {
            Some(b) => std::fs::write(to, b).unwrap(),
            None => println!("no: {}", f.display()),
        }
    }
}
