//! Gera o projeto Rust: runtime, o projeto original, só as fontes usadas e as extensões.
use serde_json::Value as J;
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::Command,
};

include!(concat!(env!("OUT_DIR"), "/fonts.rs"));

macro_rules! files { ($($f:literal),*) => { &[$(($f, include_str!(concat!("../runtime/", $f)))),*] } }
const RUNTIME: &[(&str, &str)] = files!(
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "src/main.rs",
    "src/value.rs",
    "src/sb2.rs",
    "src/sb3.rs",
    "src/compile.rs",
    "src/vm.rs",
    "src/stage.rs",
    "src/ui.rs",
    "src/audio.rs",
    "src/music.rs",
    "src/music_tables.rs",
    "src/flash.rs",
    "src/ext.rs",
    "src/load.rs"
);

/// Workflow written into exported games. The converter's own workflow cannot be
/// reused here: it packages a `scratch2rust` binary, cargo-deb metadata and
/// packaging/ files that an exported project does not have.
const GAME_WORKFLOW: &str = r#"name: build
on: [push, workflow_dispatch]
permissions:
  contents: read
jobs:
  build:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, windows-latest, macos-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4
      - if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y libasound2-dev libgl1-mesa-dev libx11-dev libxi-dev
      - run: cargo build --release --locked
      - uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02 # v4
        with:
          name: jogo-${{ matrix.os }}
          path: target/release/jogo*
          if-no-files-found: error
"#;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Kind {
    Sb2,
    Sb3,
    Pmp,
}

#[derive(Clone)]
pub struct Info {
    pub kind: Kind,
    pub project: J,
    svg: String,
    music: bool,
}

pub fn inspect(path: &Path) -> Result<Info, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| {
        "Não é SB2/SB3/PMP. HTML empacotado ainda não é suportado: use o projeto original."
            .to_string()
    })?;
    let (mut json, mut svg) = (String::new(), String::new());
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.name() == "project.json" {
            f.read_to_string(&mut json).map_err(|e| e.to_string())?;
        } else if f.name().ends_with(".svg") {
            let mut s = vec![];
            f.read_to_end(&mut s).map_err(|e| e.to_string())?;
            svg.push_str(&String::from_utf8_lossy(&s));
        }
    }
    let project: J =
        serde_json::from_str(&json).map_err(|e| format!("project.json inválido: {e}"))?;
    let penguin = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pmp"))
        || project["meta"]["platform"]["name"] == "PenguinMod";
    let kind = if project.get("targets").is_none() {
        Kind::Sb2
    } else if penguin {
        Kind::Pmp
    } else {
        Kind::Sb3
    };
    let music = [
        "\"playDrum\"",
        "\"noteOn:duration",
        "\"drum:duration",
        "\"music_play",
        "\"music_midiPlay",
    ]
    .iter()
    .any(|k| json.contains(k));
    Ok(Info {
        kind,
        project,
        svg,
        music,
    })
}

/// Fontes do editor de origem: a da interface e as citadas nos SVGs.
fn fonts(info: &Info) -> Vec<(&'static str, &'static [u8])> {
    let packs: &[&str] = match info.kind {
        Kind::Sb2 => &["sb2"],
        Kind::Sb3 => &["sb3"],
        Kind::Pmp => &["sb3", "pm"],
    };
    let used = |file: &str| {
        let stem = file.rsplit_once('.').map_or(file, |f| f.0);
        let alias = [
            ("Donegal", "Donegal"),
            ("Gloria", "Gloria"),
            ("Helvetica", "Helvetica"),
            ("Marker", "Marker"),
            ("Mystery", "Mystery"),
            ("_Scratch", "Scratch"),
            ("Noto Sans", "Sans Serif"),
            ("Source Serif", "Serif"),
            ("Handlee", "Handwriting"),
            ("Griffy", "Curly"),
            ("Grand9K", "Pixel"),
        ];
        let ui = if info.kind == Kind::Sb2 {
            "Helvetica"
        } else {
            "Noto Sans"
        };
        file.contains(ui)
            || info.svg.contains(stem)
            || alias.iter().any(|(k, n)| {
                file.contains(k)
                    && [format!("\"{n}\""), format!("'{n}'")]
                        .iter()
                        .any(|q| info.svg.contains(q.as_str()))
            })
    };
    FONTS
        .iter()
        .filter(|f| packs.contains(&f.0) && used(f.1))
        .map(|f| (f.1, f.2))
        .collect()
}

fn decode_data_url(url: &str) -> Option<Vec<u8>> {
    let (head, body) = url.strip_prefix("data:")?.split_once(',')?;
    if head.ends_with(";base64") {
        let (mut out, mut acc, mut bits) = (vec![], 0u32, 0);
        for c in body.bytes() {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => continue,
            };
            acc = (acc << 6) | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((acc >> bits) as u8);
            }
        }
        return Some(out);
    }
    let b = body.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i] == b'%')
            .then(|| {
                body.get(i + 1..i + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            })
            .flatten()
        {
            Some(v) => {
                out.push(v);
                i += 3
            }
            None => {
                out.push(b[i]);
                i += 1
            }
        }
    }
    Some(out)
}

fn fetch(url: &str) -> Option<Vec<u8>> {
    if url.starts_with("data:") {
        return decode_data_url(url);
    }
    if !url.starts_with("https://") {
        return None;
    }
    let o = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--max-time", "30", url])
        .output()
        .ok()?;
    o.status.success().then_some(o.stdout)
}

/// Retorna avisos para mostrar ao usuário.
pub fn export(input: &Path, info: &Info, title: &str, out: &Path) -> io::Result<Vec<String>> {
    // Re-exporting from an export's own project.sb would truncate it to 0 bytes:
    // fs::copy opens the destination (the same file) before reading the source.
    if let (Ok(src), Ok(dst)) = (input.canonicalize(), out.join("project.sb").canonicalize()) {
        if src == dst {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A entrada é o project.sb da própria pasta de saída; escolha outra pasta.",
            ));
        }
    }
    // Refuse to overwrite a folder that is not a previous export: export writes
    // Cargo.toml, build.rs, src/*.rs and deletes files under fonts/ext/music.
    let previous = out.join("project.sb").exists() && out.join("title.txt").exists();
    if !previous && out.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "A pasta de saída já existe e não parece uma exportação anterior; escolha outra pasta.",
        ));
    }
    let mut notes = vec![];
    for dir in ["src", "fonts", "ext", "music", ".github/workflows"] {
        fs::create_dir_all(out.join(dir))?;
    }
    // limpa sobras de uma exportação anterior
    for dir in ["fonts", "ext", "music"] {
        for f in fs::read_dir(out.join(dir))?.flatten() {
            if f.path().is_file() {
                fs::remove_file(f.path())?;
            }
        }
    }
    let mut extensions = 0;
    for (n, (id, url)) in info.project["extensionURLs"]
        .as_object()
        .into_iter()
        .flatten()
        .enumerate()
    {
        match url.as_str().and_then(fetch) {
            // An empty/whitespace body (e.g. a 200 with no content) is not an
            // extension; counting it would enable the ext feature for nothing.
            Some(code) if code.iter().all(|b| b.is_ascii_whitespace()) => notes.push(format!(
                "Extensão '{id}' veio vazia; os blocos dela ficarão sem efeito."
            )),
            Some(code) => {
                let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                fs::write(out.join(format!("ext/{n:02}_{safe}.js")), code)?;
                extensions += 1;
            }
            None => notes.push(format!(
                "Extensão '{id}' não pôde ser baixada; os blocos dela ficarão sem efeito."
            )),
        }
    }
    for (name, text) in RUNTIME {
        let mut text = text.to_string();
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
    for (name, data) in fonts(info) {
        fs::write(out.join("fonts").join(name), data)?;
    }
    // amostras de instrumentos só quando o projeto tem blocos de música
    if info.music {
        let pack = if info.kind == Kind::Sb2 { "sb2" } else { "sb3" };
        for (_, name, data) in MUSIC.iter().filter(|m| m.0 == pack) {
            fs::write(out.join("music").join(name), data)?;
        }
    }
    fs::write(out.join("ext/.gitkeep"), "")?;
    fs::write(out.join("title.txt"), title)?;
    fs::write(out.join(".github/workflows/build.yml"), GAME_WORKFLOW)?;
    fs::copy(input, out.join("project.sb"))?;
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn info() -> Info {
        Info {
            kind: Kind::Sb3,
            project: serde_json::json!({}),
            svg: String::new(),
            music: false,
        }
    }
    fn temp(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("scratch2rust-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn refuses_to_overwrite_a_folder_that_is_not_a_previous_export() {
        let out = temp("overwrite");
        fs::write(out.join("Cargo.toml"), "sentinel").unwrap();
        let input = out.join("game.sb3");
        fs::write(&input, "zip").unwrap();
        assert!(export(&input, &info(), "t", &out).is_err());
        assert_eq!(
            fs::read_to_string(out.join("Cargo.toml")).unwrap(),
            "sentinel"
        );
        let _ = fs::remove_dir_all(&out);
    }
    #[test]
    fn refuses_to_reexport_from_its_own_project_sb() {
        let out = temp("same-file");
        fs::write(out.join("project.sb"), "original-bytes").unwrap();
        fs::write(out.join("title.txt"), "t").unwrap();
        assert!(export(&out.join("project.sb"), &info(), "t", &out).is_err());
        assert_eq!(
            fs::read_to_string(out.join("project.sb")).unwrap(),
            "original-bytes"
        );
        let _ = fs::remove_dir_all(&out);
    }
}
