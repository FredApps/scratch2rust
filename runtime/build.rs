// Embute no executável apenas os arquivos presentes em fonts/ e ext/.
use std::{env, fs, path::Path};
fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut out = String::new();
    for (name, dir) in [("FONTS", "fonts"), ("EXTS", "ext"), ("MUSIC", "music")] {
        println!("cargo:rerun-if-changed={dir}");
        out += &format!("pub static {name}: &[(&str, &[u8])] = &[\n");
        let mut files: Vec<_> = fs::read_dir(Path::new(&root).join(dir)).into_iter().flatten().flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files.into_iter().filter(|f| !f.file_name().unwrap().to_string_lossy().starts_with('.')) {
            out += &format!("    ({:?}, include_bytes!({:?})),\n", f.file_stem().unwrap().to_string_lossy(), f);
        }
        out += "];\n";
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("embed.rs"), out).unwrap();
}
