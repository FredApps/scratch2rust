// Embute no executável apenas os arquivos presentes em fonts/ e ext/.
use std::{env, fs, path::Path, process::Command};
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
    for name in ["ICON", "CURSOR"] {
        let file = format!("{}.png", name.to_ascii_lowercase());
        let path = Path::new(&root).join(&file);
        println!("cargo:rerun-if-changed={}", path.display());
        if path.is_file() {
            out += &format!("pub static {name}: Option<&[u8]> = Some(include_bytes!({:?}));\n", path);
        } else {
            out += &format!("pub static {name}: Option<&[u8]> = None;\n");
        }
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("embed.rs"), out).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let resource = Path::new(&root).join("version.rc");
        println!("cargo:rerun-if-changed={}", Path::new(&root).join("icon.ico").display());
        println!("cargo:rerun-if-changed={}", resource.display());
        if resource.is_file() {
            let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
            let output = Path::new(&env::var("OUT_DIR").unwrap()).join(if target_env == "msvc" { "app-info.res" } else { "app-info.o" });
            let (tool, args): (&str, Vec<String>) = if target_env == "msvc" {
                ("rc", vec!["/nologo".into(), format!("/fo{}", output.display()), resource.display().to_string()])
            } else {
                ("windres", vec!["-i".into(), resource.display().to_string(), "-o".into(), output.display().to_string()])
            };
            match Command::new(tool).current_dir(&root).args(&args).status() {
                Ok(status) if status.success() => println!("cargo:rustc-link-arg={}", output.display()),
                Ok(_) => panic!("{tool} falhou ao compilar version.rc"),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    println!("cargo:warning={tool} não encontrado; compilando sem metadados do executável. Instale o Windows SDK para incluí-los.");
                }
                Err(error) => panic!("Não foi possível executar {tool} para compilar os metadados do executável: {error}"),
            }
        }
    }
}
