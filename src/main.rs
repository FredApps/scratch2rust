mod export;
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
};

fn compile(dir: &Path) -> String {
    match Command::new("cargo")
        .args(["build", "--release"])
        .current_dir(dir)
        .output()
    {
        Ok(o) if o.status.success() => format!("Pronto: {}", dir.join("target/release").display()),
        Ok(o) => String::from_utf8_lossy(&o.stderr).into(),
        Err(e) => format!("Instale o Rust (https://rustup.rs): {e}"),
    }
}

type ExportJob = mpsc::Receiver<Result<(PathBuf, Vec<String>), String>>;

#[derive(Default)]
struct App {
    input: Option<(PathBuf, export::Info)>,
    title: String,
    out: Option<PathBuf>,
    log: String,
    job: Option<mpsc::Receiver<String>>,
    export_job: Option<ExportJob>,
}

impl eframe::App for App {
    fn update(&mut self, c: &egui::Context, _: &mut eframe::Frame) {
        if let Some(msg) = self.job.as_ref().and_then(|j| j.try_recv().ok()) {
            self.log = msg;
            self.job = None;
        }
        if matches!(
            self.export_job.as_ref().map(|j| j.try_recv()),
            Some(Err(mpsc::TryRecvError::Disconnected))
        ) {
            self.export_job = None;
            self.log = "A exportação falhou.".into();
        }
        if let Some(done) = self.export_job.as_ref().and_then(|j| j.try_recv().ok()) {
            self.export_job = None;
            match done {
                Ok((out, notes)) => {
                    self.log = format!("Fonte em {}\n{}", out.display(), notes.join("\n"));
                    self.out = Some(out);
                }
                Err(e) => self.log = e,
            }
        }
        egui::CentralPanel::default().show(c, |ui| {
            ui.heading("Scratch2Rust");
            if ui.button("1. Importar projeto").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Scratch", &["sb2", "sb3", "pmp"])
                    .pick_file()
                {
                    self.out = None;
                    match export::inspect(&p) {
                        Ok(i) => {
                            self.log = format!("Detectado: {:?}", i.kind);
                            self.title = p.file_stem().unwrap_or_default().to_string_lossy().into();
                            self.input = Some((p, i));
                        }
                        Err(e) => {
                            self.input = None;
                            self.log = e
                        }
                    }
                }
            }
            ui.horizontal(|ui| {
                ui.label("Título da janela:");
                ui.text_edit_singleline(&mut self.title);
            });
            let idle = self.job.is_none() && self.export_job.is_none();
            if ui
                .add_enabled(
                    idle && self.input.is_some(),
                    egui::Button::new("2. Converter e salvar código-fonte"),
                )
                .clicked()
            {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    // Export can block for up to 30 s per extension download, so
                    // it runs on a background thread like compilation does.
                    let out = d.join("jogo-rust");
                    let (path, info) = self.input.clone().unwrap();
                    let title = self.title.clone();
                    let (tx, rx) = mpsc::channel();
                    let ctx = c.clone();
                    std::thread::spawn(move || {
                        let done = export::export(&path, &info, &title, &out)
                            .map(|n| (out, n))
                            .map_err(|e| e.to_string());
                        let _ = tx.send(done);
                        ctx.request_repaint();
                    });
                    self.export_job = Some(rx);
                    self.log = "Exportando...".into();
                }
            }
            if ui
                .add_enabled(
                    idle && self.out.is_some(),
                    egui::Button::new(format!("3. Compilar para {}", std::env::consts::OS)),
                )
                .clicked()
            {
                let (tx, rx) = mpsc::channel();
                let (dir, ctx) = (self.out.clone().unwrap(), c.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(compile(&dir));
                    ctx.request_repaint();
                });
                self.job = Some(rx);
                self.log = "Compilando (a primeira vez demora alguns minutos)...".into();
            }
            if self.job.is_some() || self.export_job.is_some() {
                ui.spinner();
            }
            ui.label("Outros sistemas: envie a pasta ao GitHub (Actions compila).");
            egui::ScrollArea::vertical().show(ui, |ui| ui.label(&self.log));
        });
    }
}

fn main() -> eframe::Result {
    // modo sem janela: scratch2rust projeto.sb2 pasta-de-saida
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() && args.len() != 2 {
        eprintln!("Uso: scratch2rust [projeto.sb2|projeto.sb3|projeto.pmp pasta-de-saida]");
        std::process::exit(2);
    }
    if let [input, out] = &args[..] {
        let input = Path::new(input);
        let result = export::inspect(input).and_then(|i| {
            let title = input.file_stem().unwrap_or_default().to_string_lossy();
            export::export(input, &i, &title, Path::new(out))
                .map(|n| (i.kind, n))
                .map_err(|e| e.to_string())
        });
        match result {
            Ok((kind, notes)) => println!("{kind:?} exportado para {out}\n{}", notes.join("\n")),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return Ok(());
    }
    eframe::run_native(
        "Scratch2Rust",
        Default::default(),
        Box::new(|_| Ok(Box::new(App::default()))),
    )
}
