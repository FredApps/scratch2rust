use eframe::egui;
use std::{fs, io::Read, path::{Path, PathBuf}, process::Command};

fn detect(p: &Path) -> Result<&'static str, String> {
    let f = fs::File::open(p).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "Não é SB2/SB3/PMP. HTML empacotado ainda não é suportado: use o projeto original.")?;
    let mut s = String::new();
    z.by_name("project.json").map_err(|e| e.to_string())?.read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(if s.contains("\"targets\"") { "SB3/PMP" } else { "SB2" })
}
fn export(p: &Path, out: &Path) -> std::io::Result<()> {
    fs::create_dir_all(out.join("src"))?;
    fs::create_dir_all(out.join(".github/workflows"))?;
    fs::write(out.join("Cargo.toml"), include_str!("../runtime/Cargo.toml"))?;
    fs::write(out.join("src/main.rs"), include_str!("../runtime/main.rs"))?;
    fs::write(out.join(".github/workflows/build.yml"), include_str!("../.github/workflows/build.yml"))?;
    fs::copy(p, out.join("project.sb"))?;
    Ok(())
}
#[derive(Default)]
struct App { input: Option<PathBuf>, out: Option<PathBuf>, log: String }
impl eframe::App for App {
    fn update(&mut self, c: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(c, |ui| {
            ui.heading("Scratch2Rust");
            if ui.button("1. Importar projeto").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Scratch", &["sb2","sb3","pmp","html"]).pick_file() {
                    self.log = match detect(&p) { Ok(k) => { self.input = Some(p); format!("Detectado: {k}") } Err(e) => { self.input = None; e } };
                }
            }
            if ui.add_enabled(self.input.is_some(), egui::Button::new("2. Converter e salvar código-fonte")).clicked() {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    let out = d.join("jogo-rust");
                    self.log = match export(self.input.as_ref().unwrap(), &out) { Ok(_) => { let m = format!("Fonte em {}", out.display()); self.out = Some(out); m } Err(e) => e.to_string() };
                }
            }
            if ui.add_enabled(self.out.is_some(), egui::Button::new(format!("3. Compilar para {}", std::env::consts::OS))).clicked() {
                let d = self.out.as_ref().unwrap();
                self.log = match Command::new("cargo").args(["build","--release"]).current_dir(d).output() {
                    Ok(o) if o.status.success() => format!("Pronto: {}/target/release", d.display()),
                    Ok(o) => String::from_utf8_lossy(&o.stderr).into(),
                    Err(e) => format!("Instale o Rust: {e}"),
                };
            }
            ui.label("Outros sistemas: envie a pasta ao GitHub (Actions compila).");
            egui::ScrollArea::vertical().show(ui, |ui| ui.label(&self.log));
        });
    }
}
fn main() -> eframe::Result { eframe::run_native("Scratch2Rust", Default::default(), Box::new(|_| Ok(Box::new(App::default())))) }
