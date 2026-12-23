//! Gera o projeto Rust: runtime, o projeto original, só as fontes usadas e as extensões.
use serde_json::Value as J;
use std::{fs, io::{self, Cursor, Read}, path::Path, process::Command};

include!(concat!(env!("OUT_DIR"), "/fonts.rs"));

macro_rules! files { ($($f:literal),*) => { &[$(($f, include_str!(concat!("../runtime/", $f)))),*] } }
const RUNTIME: &[(&str, &str)] = files!("Cargo.toml", "Cargo.lock", "build.rs", "options.json", "version.rc", "src/main.rs", "src/value.rs", "src/sb2.rs", "src/sb3.rs", "src/compile.rs",
    "src/vm.rs", "src/stage.rs", "src/ui.rs", "src/audio.rs", "src/music.rs", "src/music_tables.rs", "src/flash.rs", "src/ext.rs", "src/load.rs");

/// Workflow written into exported games. The converter's own workflow cannot be
/// reused here: it packages a `scratch2rust` binary, cargo-deb metadata and
/// packaging/ files that an exported project does not have.
const GAME_WORKFLOW: &str = r#"name: build
on:
  push:
  workflow_dispatch:
permissions:
  contents: read
jobs:
  build:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: ubuntu-22.04
          - os: windows-latest
          - os: macos-latest
    runs-on: ${{ matrix.os }}
    defaults:
      run:
        shell: bash
    steps:
      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4
      - uses: dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1 # stable
        with:
          toolchain: stable
      - if: runner.os == 'Windows'
        shell: pwsh
        run: |
          $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
          $rc = Get-ChildItem $kits -Directory | Sort-Object Name -Descending |
            ForEach-Object { Join-Path $_.FullName 'x64\rc.exe' } |
            Where-Object { Test-Path $_ } | Select-Object -First 1
          if (-not $rc) { throw 'Windows SDK resource compiler rc.exe was not found on this runner.' }
          Add-Content -Path $env:GITHUB_ENV -Value "WindowsSdkVerBinPath=$(Split-Path (Split-Path $rc -Parent) -Parent)"
      - if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y libasound2-dev libgl1-mesa-dev libx11-dev libxi-dev libxkbcommon-dev pkg-config librsvg2-bin curl file
      - run: cargo build --release --locked
      - if: runner.os == 'Windows'
        run: test -f target/release/project.exe
      - if: runner.os == 'macOS'
        run: test -f target/release/project
      - if: runner.os == 'Linux'
        continue-on-error: true
        run: |
          test -f target/release/project
          mkdir -p dist
          mkdir -p target/AppDir/usr/bin target/AppDir/usr/share/applications \
            target/AppDir/usr/share/icons/hicolor/256x256/apps
          install -m755 target/release/project target/AppDir/usr/bin/project
          if [ -f icon.png ]; then
            install -m644 icon.png target/AppDir/project.png
          else
            printf '%s\n' '<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256"><rect width="256" height="256" rx="40" fill="rgb(76,151,255)"/><path d="M75 58h106v35h-71v33h61v34h-61v38H75z" fill="white"/></svg>' > target/AppDir/project.svg
            rsvg-convert -w 256 -h 256 target/AppDir/project.svg -o target/AppDir/project.png
          fi
          install -m644 target/AppDir/project.png \
            target/AppDir/usr/share/icons/hicolor/256x256/apps/project.png
          cat > target/AppDir/project.desktop <<'EOF'
          [Desktop Entry]
          Type=Application
          Name=Scratch Project
          Exec=project
          Icon=project
          Categories=Game;
          EOF
          chmod 644 target/AppDir/project.desktop
          install -m644 target/AppDir/project.desktop target/AppDir/usr/share/applications/project.desktop
          ln -sf usr/bin/project target/AppDir/AppRun
          chmod +x target/AppDir/AppRun
          curl -fsSL -o target/appimagetool-x86_64.AppImage \
            https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
          curl -fsSL -o target/runtime-x86_64 \
            https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
          chmod +x target/appimagetool-x86_64.AppImage
          ARCH=x86_64 target/appimagetool-x86_64.AppImage --appimage-extract-and-run --no-appstream \
            --runtime-file target/runtime-x86_64 target/AppDir dist/project-linux-x86_64.AppImage
      - if: runner.os == 'Windows'
        run: mkdir -p dist && cp target/release/project.exe dist/project-windows-x86_64.exe
      - if: runner.os == 'macOS'
        run: mkdir -p dist && tar -C target/release -czf "dist/project-macos-${{ runner.arch }}.tar.gz" project
      - if: runner.os == 'Linux'
        run: mkdir -p dist && tar -C target/release -czf dist/project-linux-x86_64.tar.gz project
      - if: always()
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02 # v4
        with:
          name: project-${{ matrix.os }}
          path: dist/*
          if-no-files-found: error
  release:
    if: always() && startsWith(github.ref, 'refs/tags/v')
    needs: build
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - uses: actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093 # v4
        with:
          path: dist
          merge-multiple: true
      - uses: softprops/action-gh-release@3bb12739c298aeb8a4eeaf626c5b8d85266b0e65 # v2
        with:
          files: dist/*
          generate_release_notes: true
"#;

const EXPORT_README: &str = "# Scratch project (Rust player)\n\nBuild and run locally with `cargo run --release`.\n\n## GitHub Actions\n\nPush the *contents* of this folder to the root of a GitHub repository, including the hidden `.github` folder (dragging the folder into the web upload can drop it, and then no workflow runs). The workflow builds Windows, macOS and Linux files; download them from the **Artifacts** section at the bottom of the finished run page. Artifacts are not attached to the repository itself. For permanent download links, push a version tag such as `v1.0.0` and the workflow creates a GitHub Release with the platform files.\n";

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Kind { Sb2, Sb3, Pmp }

#[derive(Clone)]
pub struct Info { pub kind: Kind, pub project: J, svg: String, music: bool }

#[derive(Clone, PartialEq)]
pub struct Options {
    pub title: String,
    pub version: String,
    pub company: String,
    pub description: String,
    pub width: u32,
    pub height: u32,
    pub auto_start: bool,
    pub fullscreen: bool,
    pub show_controls: bool,
    pub pause_button: bool,
    pub hide_cursor: bool,
    pub hide_console: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            title: "Project".into(),
            version: "1.0.0".into(),
            company: String::new(),
            description: String::new(),
            width: 960,
            height: 752,
            auto_start: true,
            fullscreen: false,
            show_controls: true,
            pause_button: true,
            hide_cursor: false,
            hide_console: true,
        }
    }
}

pub fn inspect(path: &Path) -> Result<Info, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "Não é SB2/SB3/PMP. HTML empacotado ainda não é suportado: use o projeto original.".to_string())?;
    let (mut json, mut svg) = (String::new(), String::new());
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.name() == "project.json" { f.read_to_string(&mut json).map_err(|e| e.to_string())?; }
        else if f.name().ends_with(".svg") { let mut s = vec![]; f.read_to_end(&mut s).map_err(|e| e.to_string())?; svg.push_str(&String::from_utf8_lossy(&s)); }
    }
    let project: J = serde_json::from_str(&json).map_err(|e| format!("project.json inválido: {e}"))?;
    let penguin = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pmp")) || project["meta"]["platform"]["name"] == "PenguinMod";
    let kind = if project.get("targets").is_none() { Kind::Sb2 } else if penguin { Kind::Pmp } else { Kind::Sb3 };
    let music = ["\"playDrum\"", "\"noteOn:duration", "\"drum:duration", "\"music_play", "\"music_midiPlay"].iter().any(|k| json.contains(k));
    Ok(Info { kind, project, svg, music })
}

/// Fontes do editor de origem: a da interface e as citadas nos SVGs.
fn fonts(info: &Info) -> Vec<(&'static str, &'static [u8])> {
    let packs: &[&str] = match info.kind { Kind::Sb2 => &["sb2"], Kind::Sb3 => &["sb3"], Kind::Pmp => &["sb3", "pm"] };
    let used = |file: &str| {
        let stem = file.rsplit_once('.').map_or(file, |f| f.0);
        let alias = [("Donegal", "Donegal"), ("Gloria", "Gloria"), ("Helvetica", "Helvetica"), ("Marker", "Marker"), ("Mystery", "Mystery"), ("_Scratch", "Scratch"),
            ("Noto Sans", "Sans Serif"), ("Source Serif", "Serif"), ("Handlee", "Handwriting"), ("Griffy", "Curly"), ("Grand9K", "Pixel")];
        let ui = if info.kind == Kind::Sb2 { "Helvetica" } else { "Noto Sans" };
        file.contains(ui) || info.svg.contains(stem)
            || alias.iter().any(|(k, n)| file.contains(k) && [format!("\"{n}\""), format!("'{n}'")].iter().any(|q| info.svg.contains(q.as_str())))
    };
    FONTS.iter().filter(|f| packs.contains(&f.0) && used(f.1)).map(|f| (f.1, f.2)).collect()
}

fn decode_data_url(url: &str) -> Option<Vec<u8>> {
    let (head, body) = url.strip_prefix("data:")?.split_once(',')?;
    if head.ends_with(";base64") {
        let (mut out, mut acc, mut bits) = (vec![], 0u32, 0);
        for c in body.bytes() {
            let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
            acc = (acc << 6) | v as u32; bits += 6;
            if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); }
        }
        return Some(out);
    }
    let b = body.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i] == b'%').then(|| body.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten() {
            Some(v) => { out.push(v); i += 3 }
            None => { out.push(b[i]); i += 1 }
        }
    }
    Some(out)
}

fn fetch(url: &str) -> Option<Vec<u8>> {
    if url.starts_with("data:") { return decode_data_url(url); }
    if !url.starts_with("https://") { return None; }
    let o = Command::new("curl").args(["-fsSL", "--proto", "=https", "--max-time", "30", url]).output().ok()?;
    o.status.success().then_some(o.stdout)
}

fn validate_png(data: &[u8], name: &str, max_dimension: u32) -> io::Result<()> {
    if data.get(..8) != Some(b"\x89PNG\r\n\x1a\n") {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{name} não é um PNG válido.")));
    }
    if data.len() < 24 || &data[12..16] != b"IHDR" {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{name} não contém um cabeçalho PNG válido.")));
    }
    let width = u32::from_be_bytes(data[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(data[20..24].try_into().unwrap());
    if width == 0 || height == 0 || width > max_dimension || height > max_dimension {
        return Err(io::Error::new(io::ErrorKind::InvalidInput,
            format!("As dimensões da imagem devem ficar entre 1 e {max_dimension} pixels: {name}.")));
    }
    Ok(())
}

fn decode_ico(data: &[u8], name: &str) -> io::Result<Vec<u8>> {
    let directory = ico::IconDir::read(Cursor::new(data))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{name} não é um ícone ICO válido: {error}")))?;
    let entry = directory.entries().iter()
        .filter(|entry| entry.width() <= 256 && entry.height() <= 256)
        .max_by_key(|entry| entry.width() * entry.height())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("{name} não contém um ícone de até 256 × 256 pixels.")))?;
    let image = entry.decode()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("Não foi possível decodificar o ícone de {name}: {error}")))?;
    let mut png = Vec::new();
    image.write_png(&mut png)?;
    validate_png(&png, name, 256)?;
    Ok(png)
}

fn load_icon(path: &Path) -> io::Result<Vec<u8>> {
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
    let data = fs::read(path)?;
    let name = path.display().to_string();
    let png = match extension.to_ascii_lowercase().as_str() {
        "png" => {
            validate_png(&data, &name, 256)?;
            data
        }
        "ico" => decode_ico(&data, &name)?,
        "exe" => {
            let pe = pelite::PeFile::from_bytes(&data)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{name} não é um executável Windows válido: {error}")))?;
            let resources = pe.resources()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{name} não contém recursos de ícone: {error}")))?;
            let mut icons = resources.icons().filter_map(Result::ok);
            let (_, icon) = icons.next()
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{name} não contém ícones.")))?;
            let mut ico = Vec::new();
            icon.write(&mut ico)?;
            decode_ico(&ico, &name)?
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "O ícone deve ser um arquivo PNG, ICO ou EXE.")),
    };
    Ok(png)
}

fn json_options(options: &Options) -> io::Result<String> {
    let value = serde_json::json!({
        "title": options.title.trim(),
        "version": options.version,
        "company": options.company.trim(),
        "description": options.description.trim(),
        "width": options.width,
        "height": options.height,
        "auto_start": options.auto_start,
        "fullscreen": options.fullscreen,
        "show_controls": options.show_controls,
        "pause_button": options.pause_button,
        "hide_cursor": options.hide_cursor,
        "hide_console": options.hide_console,
    });
    serde_json::to_string_pretty(&value).map_err(io::Error::other)
}

fn toml_string(value: &str) -> io::Result<String> {
    serde_json::to_string(value).map_err(io::Error::other)
}

fn replace_project_lock_version(text: &str, version: &str) -> io::Result<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let new = toml_string(version)?;
    Ok(text.replace(
        "name = \"project\"\nversion = \"1.0.0\"",
        &format!("name = \"project\"\nversion = {new}"),
    ))
}

fn rc_escape(value: &str) -> String {
    value.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>()
        .replace('\\', "\\\\").replace('"', "\\\"")
}

fn version_resource(options: &Options, has_icon: bool) -> io::Result<String> {
    let parts: Vec<u16> = options.version.split('.').map(|part| {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "A versão deve seguir o formato X.Y.Z, por exemplo 1.0.0."));
        }
        part.parse().map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Cada parte da versão deve ser menor que 65536."))
    }).collect::<Result<_, _>>()?;
    if parts.len() != 3 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "A versão deve seguir o formato X.Y.Z, por exemplo 1.0.0."));
    }
    let [major, minor, patch] = [parts[0], parts[1], parts[2]];
    let (title, company, description, version) = (
        rc_escape(options.title.trim()),
        rc_escape(options.company.trim()),
        rc_escape(options.description.trim()),
        rc_escape(&options.version),
    );
    let icon = if has_icon { "1 ICON \"icon.ico\"\n" } else { "" };
    Ok(format!(r#"#pragma code_page(65001)
{icon}1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "{company}\0"
      VALUE "FileDescription", "{description}\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "InternalName", "project\0"
      VALUE "LegalCopyright", "Copyright (c) {company}\0"
      VALUE "LegalTrademarks", "{company}\0"
      VALUE "OriginalFilename", "project.exe\0"
      VALUE "ProductName", "{title}\0"
      VALUE "ProductVersion", "{version}\0"
      VALUE "Debugger", "0\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#))
}

fn png_icon_resource(data: &[u8]) -> Vec<u8> {
    let width = u32::from_be_bytes(data[16..20].try_into().unwrap()) as u8;
    let height = u32::from_be_bytes(data[20..24].try_into().unwrap()) as u8;
    let mut icon = vec![0, 0, 1, 0, 1, 0, if width == 0 { 0 } else { width }, if height == 0 { 0 } else { height }, 0, 0, 1, 0, 32, 0];
    icon.extend_from_slice(&(data.len() as u32).to_le_bytes());
    icon.extend_from_slice(&22u32.to_le_bytes());
    icon.extend_from_slice(data);
    icon
}

/// Retorna avisos para mostrar ao usuário.
pub fn export(input: &Path, info: &Info, options: &Options, icon: Option<&Path>, cursor: Option<&Path>, out: &Path) -> io::Result<Vec<String>> {
    let (title, width, height) = (options.title.trim(), options.width, options.height);
    if title.is_empty() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "Informe o nome do programa.")); }
    if !(320..=7680).contains(&width) || !(240..=4320).contains(&height) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "A resolução deve ficar entre 320×240 e 7680×4320."));
    }
    let icon_bytes = icon.map(load_icon).transpose()?;
    let cursor_bytes = cursor.map(|path| -> io::Result<Vec<u8>> {
        let data = fs::read(path)?;
        validate_png(&data, &path.display().to_string(), 512)?;
        Ok(data)
    }).transpose()?;
    let resource = version_resource(options, icon.is_some())?;
    // Re-exporting from an export's own project file would delete or truncate it:
    // fs::copy opens the destination (the same file) before reading the source.
    if let Ok(src) = input.canonicalize() {
        let source_copy = input.file_name().map(|n| out.join("projects").join(n));
        if out.join("project.sb").canonicalize().is_ok_and(|dst| src == dst)
            || out.join("projects/project.sb").canonicalize().is_ok_and(|dst| src == dst)
            || source_copy.and_then(|p| p.canonicalize().ok()).is_some_and(|dst| src == dst) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput,
                "A entrada já está dentro da pasta de saída; escolha outra pasta."));
        }
    }
    // Refuse to overwrite a folder that is not a previous export: export writes
    // Cargo.toml, build.rs, src/*.rs and deletes files under fonts/ext/music/projects.
    let previous = (out.join("project.sb").exists() || out.join("projects/project.sb").exists())
        && out.join("title.txt").exists();
    if !previous && out.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists,
            "A pasta de saída já existe e não parece uma exportação anterior; escolha outra pasta."));
    }
    let mut notes = vec![];
    for dir in ["src", "fonts", "ext", "music", "projects", ".github/workflows"] { fs::create_dir_all(out.join(dir))?; }
    // limpa sobras de uma exportação anterior
    for dir in ["fonts", "ext", "music", "projects"] {
        for f in fs::read_dir(out.join(dir))?.flatten() {
            if f.path().is_file() { fs::remove_file(f.path())?; }
        }
    }
    if out.join("project.sb").is_file() { fs::remove_file(out.join("project.sb"))?; }
    let mut extensions = 0;
    for (n, (id, url)) in info.project["extensionURLs"].as_object().into_iter().flatten().enumerate() {
        match url.as_str().and_then(fetch) {
            // An empty/whitespace body (e.g. a 200 with no content) is not an
            // extension; counting it would enable the ext feature for nothing.
            Some(code) if code.iter().all(|b| b.is_ascii_whitespace()) =>
                notes.push(format!("Extensão '{id}' veio vazia; os blocos dela ficarão sem efeito.")),
            Some(code) => {
                let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                fs::write(out.join(format!("ext/{n:02}_{safe}.js")), code)?;
                extensions += 1;
            }
            None => notes.push(format!("Extensão '{id}' não pôde ser baixada; os blocos dela ficarão sem efeito.")),
        }
    }
    for (name, text) in RUNTIME {
        let mut text = text.to_string();
        if *name == "Cargo.toml" {
            text = text.replace("version = \"1.0.0\"", &format!("version = {}", toml_string(&options.version)?));
            text = text.replace("description = \"Scratch project\"", &format!("description = {}", toml_string(&options.description)?));
            if !options.company.trim().is_empty() {
                text = text.replace("authors = []", &format!("authors = [{}]", toml_string(&options.company.trim())?));
            }
        }
        if *name == "Cargo.lock" {
            text = replace_project_lock_version(&text, &options.version)?;
        }
        if *name == "Cargo.toml" && extensions > 0 {
            // The template is embedded with include_str!, so a Windows checkout
            // with CRLF line endings contains "[features]\r\n" instead.
            text = text.replace("[features]\r\n", "[features]\r\ndefault = [\"ext\"]\r\n");
            if !text.contains("default = [\"ext\"]") {
                text = text.replace("[features]\n", "[features]\ndefault = [\"ext\"]\n");
            }
            if !text.contains("default = [\"ext\"]") {
                notes.push("Não foi possível ativar as extensões no Cargo.toml gerado.".into());
            }
        }
        fs::write(out.join(name), text)?;
    }
    for (name, data) in fonts(info) { fs::write(out.join("fonts").join(name), data)?; }
    // amostras de instrumentos só quando o projeto tem blocos de música
    if info.music {
        let pack = if info.kind == Kind::Sb2 { "sb2" } else { "sb3" };
        for (_, name, data) in MUSIC.iter().filter(|m| m.0 == pack) { fs::write(out.join("music").join(name), data)?; }
    }
    fs::write(out.join("ext/.gitkeep"), "")?;
    fs::write(out.join("title.txt"), title)?;
    fs::write(out.join("options.json"), json_options(options)?)?;
    fs::write(out.join("version.rc"), resource)?;
    fs::write(out.join(".github/workflows/build.yml"), GAME_WORKFLOW)?;
    fs::write(out.join(".gitignore"), "/target/\n/dist/\n")?;
    fs::write(out.join("README.md"), EXPORT_README)?;
    fs::copy(input, out.join("projects/project.sb"))?;
    for (source, data, name) in [(icon, icon_bytes.as_deref(), "icon.png"), (cursor, cursor_bytes.as_deref(), "cursor.png")] {
        let dest = out.join(name);
        if let (Some(source), Some(data)) = (source, data) {
            if source.canonicalize().ok() != dest.canonicalize().ok() { fs::write(&dest, data)?; }
        } else if dest.exists() {
            fs::remove_file(dest)?;
        }
    }
    let ico = out.join("icon.ico");
    if let Some(data) = icon_bytes.as_deref() {
        fs::write(ico, png_icon_resource(data))?;
    } else if ico.exists() {
        fs::remove_file(ico)?;
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn info() -> Info { Info { kind: Kind::Sb3, project: serde_json::json!({}), svg: String::new(), music: false } }
    #[test]
    fn updates_project_version_with_windows_line_endings() {
        let lock = "[[package]]\r\nname = \"project\"\r\nversion = \"1.0.0\"\r\n";
        let updated = replace_project_lock_version(lock, "2.3.4").unwrap();
        assert!(updated.contains("name = \"project\"\nversion = \"2.3.4\""));
    }
    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("scratch2rust-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn example_sb3_is_a_valid_two_target_project() {
        let out = temp("example-sb3");
        let input = out.join("hello-sprite.sb3");
        fs::write(&input, include_bytes!("../examples/hello-sprite.sb3")).unwrap();
        let info = inspect(&input).unwrap();
        assert_eq!(info.kind, Kind::Sb3);
        assert_eq!(info.project["targets"].as_array().unwrap().len(), 2);
        assert_eq!(info.project["targets"][1]["blocks"]["say"]["opcode"], "looks_say");
        let _ = fs::remove_dir_all(&out);
    }
    #[test]
    fn refuses_to_overwrite_a_folder_that_is_not_a_previous_export() {
        let out = temp("overwrite");
        fs::write(out.join("Cargo.toml"), "sentinel").unwrap();
        let input = out.join("game.sb3");
        fs::write(&input, "zip").unwrap();
        assert!(export(&input, &info(), &Options::default(), None, None, &out).is_err());
        assert_eq!(fs::read_to_string(out.join("Cargo.toml")).unwrap(), "sentinel");
        let _ = fs::remove_dir_all(&out);
    }
    #[test]
    fn exports_original_project_and_options() {
        let out = temp("source-copy");
        let input = out.join("my-project.sb3");
        fs::write(&input, b"original source bytes").unwrap();
        let destination = out.join("generated");
        let options = Options {
            title: "My Project".into(),
            version: "2.3.4".into(),
            company: "Scratch Studio".into(),
            description: "Example player".into(),
            ..Options::default()
        };
        export(&input, &info(), &options, None, None, &destination).unwrap();
        assert_eq!(fs::read(destination.join("projects/project.sb")).unwrap(), b"original source bytes");
        assert!(!destination.join("project.sb").exists());
        assert_eq!(fs::read_dir(destination.join("projects")).unwrap().count(), 1);
        let options: J = serde_json::from_slice(&fs::read(destination.join("options.json")).unwrap()).unwrap();
        assert_eq!(options["width"], 960);
        assert_eq!(options["auto_start"], true);
        let manifest = fs::read_to_string(destination.join("Cargo.toml")).unwrap();
        assert!(manifest.contains("name = \"project\""));
        assert!(manifest.contains("version = \"2.3.4\""));
        assert!(manifest.contains("authors = [\"Scratch Studio\"]"));
        let lock = fs::read_to_string(destination.join("Cargo.lock")).unwrap();
        assert!(lock.contains("name = \"project\"\nversion = \"2.3.4\""));
        let workflow = fs::read_to_string(destination.join(".github/workflows/build.yml")).unwrap();
        assert!(workflow.contains("target/release/project"));
        assert!(workflow.contains("target/release/project.exe"));
        assert!(workflow.contains("project-linux-x86_64.AppImage"));
        assert!(workflow.contains("project-windows-x86_64.exe"));
        assert!(workflow.contains("project-macos-${{ runner.arch }}.tar.gz"));
        assert!(workflow.contains("WindowsSdkVerBinPath"));
        assert!(workflow.contains("dtolnay/rust-toolchain"));
        assert!(workflow.contains("actions/download-artifact"));
        assert!(workflow.contains("softprops/action-gh-release"));
        assert!(workflow.contains("if-no-files-found: error"));
        assert!(workflow.contains("continue-on-error: true"));
        assert!(workflow.contains("if: always()"));
        assert!(destination.join("README.md").exists());
        assert!(fs::read_to_string(destination.join(".gitignore")).unwrap().contains("/target/"));
        let resource = fs::read_to_string(destination.join("version.rc")).unwrap();
        assert!(resource.contains("CompanyName\", \"Scratch Studio"));
        assert!(resource.contains("ProductName\", \"My Project"));
        assert!(resource.contains("OriginalFilename\", \"project.exe"));
        fs::write(destination.join("project.sb"), b"legacy duplicate").unwrap();
        let next_input = out.join("next-project.sb3");
        fs::write(&next_input, b"next source bytes").unwrap();
        export(&next_input, &info(), &Options::default(), None, None, &destination).unwrap();
        assert_eq!(fs::read(destination.join("projects/project.sb")).unwrap(), b"next source bytes");
        assert!(!destination.join("project.sb").exists());
        assert_eq!(fs::read_dir(destination.join("projects")).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&out);
    }
    #[test]
    fn rejects_versions_that_cargo_cannot_build() {
        let out = temp("invalid-version");
        let input = out.join("game.sb3");
        fs::write(&input, b"project").unwrap();
        let mut options = Options::default();
        options.version = "01.2.3".into();
        assert!(export(&input, &info(), &options, None, None, &out.join("generated")).is_err());
        assert!(!out.join("generated").exists());
        let _ = fs::remove_dir_all(&out);
    }
    #[test]
    fn wraps_png_bytes_in_a_windows_icon_resource() {
        let mut png = vec![0; 24];
        png[16..20].copy_from_slice(&256u32.to_be_bytes());
        png[20..24].copy_from_slice(&128u32.to_be_bytes());
        let ico = png_icon_resource(&png);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(&ico[6..8], &[0, 128]);
        assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()), 24);
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 22);
        assert_eq!(&ico[22..], png.as_slice());
    }
    #[test]
    fn decodes_ico_input_as_png() {
        let mut directory = ico::IconDir::new(ico::ResourceType::Icon);
        let image = ico::IconImage::from_rgba_data(16, 16, vec![255; 16 * 16 * 4]);
        directory.add_entry(ico::IconDirEntry::encode(&image).unwrap());
        let mut bytes = Vec::new();
        directory.write(&mut bytes).unwrap();
        let png = decode_ico(&bytes, "test.ico").unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        validate_png(&png, "test.ico", 256).unwrap();
    }
    #[test]
    fn refuses_to_reexport_from_its_own_project_sb() {
        let out = temp("same-file");
        fs::write(out.join("project.sb"), "original-bytes").unwrap();
        fs::write(out.join("title.txt"), "t").unwrap();
        assert!(export(&out.join("project.sb"), &info(), &Options::default(), None, None, &out).is_err());
        assert_eq!(fs::read_to_string(out.join("project.sb")).unwrap(), "original-bytes");
        let _ = fs::remove_dir_all(&out);
    }
}
