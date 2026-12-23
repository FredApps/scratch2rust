// Embute no executável apenas os arquivos presentes em fonts/ e ext/.
use std::{env, fs, path::{Path, PathBuf}, process::Command};

fn windows_sdk_rc() -> Option<PathBuf> {
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86") => "x86",
        Ok("x86_64") => "x64",
        Ok("aarch64") => "arm64",
        Ok("arm") => "arm",
        _ => return None,
    };
    let mut bins = Vec::new();
    if let Some(path) = env::var_os("WindowsSdkVerBinPath") { bins.push(PathBuf::from(path)); }
    if let (Some(root), Some(version)) = (env::var_os("WindowsSdkDir"), env::var_os("WindowsSDKVersion")) {
        bins.push(PathBuf::from(root).join("bin").join(version));
    }
    for root in [
        env::var_os("WindowsSdkDir").map(PathBuf::from).map(|p| p.join("bin")),
        env::var_os("ProgramFiles(x86)").map(PathBuf::from).map(|p| p.join("Windows Kits").join("10").join("bin")),
    ].into_iter().flatten() {
        if let Ok(entries) = fs::read_dir(root) {
            let mut versions: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
            versions.sort();
            versions.reverse();
            bins.extend(versions);
        }
    }
    bins.into_iter().map(|bin| bin.join(arch).join("rc.exe")).find(|path| path.is_file())
}

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-check-cfg=cfg(hide_console)");
    println!("cargo:rerun-if-changed=options.json");
    let options = fs::read_to_string(Path::new(&root).join("options.json")).unwrap_or_default();
    let options: String = options.chars().filter(|c| !c.is_whitespace()).collect();
    if !options.contains("\"hide_console\":false") { println!("cargo:rustc-cfg=hide_console"); }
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
            let (tool, args): (PathBuf, Vec<String>) = if target_env == "msvc" {
                (windows_sdk_rc().unwrap_or_else(|| PathBuf::from("rc")), vec!["/nologo".into(), format!("/fo{}", output.display()), resource.display().to_string()])
            } else {
                (PathBuf::from("windres"), vec!["-i".into(), resource.display().to_string(), "-o".into(), output.display().to_string()])
            };
            match Command::new(&tool).current_dir(&root).args(&args).status() {
                Ok(status) if status.success() => println!("cargo:rustc-link-arg={}", output.display()),
                Ok(_) => panic!("{} falhou ao compilar version.rc", tool.display()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    println!("cargo:warning={} não encontrado; compilando sem metadados do executável. Instale o Windows SDK para incluí-los.", tool.display());
                }
                Err(error) => panic!("Não foi possível executar {} para compilar os metadados do executável: {error}", tool.display()),
            }
        }
    }
}
