use std::{env, fs, path::Path};
fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut out = String::from("static FONTS: &[(&str, &str, &[u8])] = &[\n");
    println!("cargo:rerun-if-changed=assets/fonts");
    for pack in ["sb2", "sb3", "pm"] {
        for f in fs::read_dir(Path::new(&root).join("assets/fonts").join(pack))
            .unwrap()
            .flatten()
        {
            out += &format!(
                "    ({pack:?}, {:?}, include_bytes!({:?})),\n",
                f.file_name().to_string_lossy(),
                f.path()
            );
        }
    }
    out += "];\nstatic MUSIC: &[(&str, &str, &[u8])] = &[\n";
    println!("cargo:rerun-if-changed=assets/music");
    for pack in ["sb2", "sb3"] {
        for f in fs::read_dir(Path::new(&root).join("assets/music").join(pack))
            .unwrap()
            .flatten()
        {
            out += &format!(
                "    ({pack:?}, {:?}, include_bytes!({:?})),\n",
                f.file_name().to_string_lossy(),
                f.path()
            );
        }
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("fonts.rs"),
        out + "];\n",
    )
    .unwrap();
}
