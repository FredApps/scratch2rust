mod export;
use eframe::egui;
use std::{path::{Path, PathBuf}, process::Command, sync::mpsc};

fn compile(dir: &Path) -> String {
    match Command::new("cargo").args(["build", "--release"]).current_dir(dir).output() {
        Ok(o) if o.status.success() => format!("Pronto: {}", dir.join("target/release").join(format!("project{}", std::env::consts::EXE_SUFFIX)).display()),
        Ok(o) => format!("Cargo terminou com {}.\n{}{}", o.status,
            String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        Err(e) => format!("Instale o Rust (https://rustup.rs): {e}"),
    }
}

#[derive(Default)]
struct App {
    input: Option<(PathBuf, export::Info)>,
    options: export::Options,
    icon: Option<PathBuf>,
    cursor: Option<PathBuf>,
    out: Option<PathBuf>,
    exported_settings: Option<(PathBuf, export::Options, Option<PathBuf>, Option<PathBuf>)>,
    log: String,
    job: Option<mpsc::Receiver<String>>,
    export_job: Option<mpsc::Receiver<Result<(PathBuf, Vec<String>, PathBuf, export::Options, Option<PathBuf>, Option<PathBuf>), String>>>,
}

impl eframe::App for App {
    fn update(&mut self, c: &egui::Context, _: &mut eframe::Frame) {
        if let Some(msg) = self.job.as_ref().and_then(|j| j.try_recv().ok()) { self.log = msg; self.job = None; }
        if let Some(result) = self.export_job.as_ref().map(|j| j.try_recv()) {
            match result {
                Ok(Ok((out, notes, source, options, icon, cursor))) => {
                    self.export_job = None;
                    self.log = format!("Fonte exportada em {}\n{}", out.display(), notes.join("\n"));
                    self.out = Some(out);
                    self.exported_settings = Some((source, options, icon, cursor));
                }
                Ok(Err(e)) => { self.export_job = None; self.log = e; }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.export_job = None;
                    self.log = "A exportação foi interrompida antes de terminar.".into();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        c.set_visuals(egui::Visuals::dark());
        egui::CentralPanel::default().show(c, |ui| {
            ui.heading("Scratch2Rust");
            ui.label("Exporte projetos Scratch e personalize o player nativo.");
            ui.separator();
            let idle = self.job.is_none() && self.export_job.is_none();
            ui.columns(2, |columns| {
                columns[0].group(|ui| {
                    ui.heading("Projeto");
                    if ui.button("Importar projeto SB2, SB3 ou PMP").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Scratch", &["sb2", "sb3", "pmp"]).pick_file() {
                            self.out = None;
                            self.exported_settings = None;
                            match export::inspect(&p) {
                                Ok(i) => {
                                    self.log = format!("Projeto detectado: {:?}", i.kind);
                                    self.options.title = p.file_stem().unwrap_or_default().to_string_lossy().into();
                                    self.input = Some((p, i));
                                }
                                Err(e) => { self.input = None; self.log = e }
                            }
                        }
                    }
                    if let Some((path, info)) = &self.input {
                        ui.label(format!("{} · {:?}", path.file_name().unwrap_or_default().to_string_lossy(), info.kind));
                    } else {
                        ui.label("Nenhum projeto selecionado");
                    }
                    ui.add_space(8.);
                    ui.label("Nome do programa");
                    ui.text_edit_singleline(&mut self.options.title);
                    ui.horizontal(|ui| {
                        ui.label("Versão");
                        ui.text_edit_singleline(&mut self.options.version);
                    });
                    ui.label("Empresa / responsável");
                    ui.text_edit_singleline(&mut self.options.company);
                    ui.label("Descrição do programa");
                    ui.text_edit_multiline(&mut self.options.description);
                    ui.horizontal(|ui| {
                        if ui.button("Ícone PNG/ICO/EXE…").clicked() {
                            self.icon = rfd::FileDialog::new().add_filter("PNG, ICO ou EXE", &["png", "ico", "exe"]).pick_file();
                        }
                        if let Some(path) = &self.icon {
                            ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                            if ui.small_button("×").clicked() { self.icon = None; }
                        }
                    });
                });
                columns[1].group(|ui| {
                    ui.heading("Janela e execução");
                    ui.horizontal(|ui| {
                        ui.label("Resolução inicial");
                        ui.add(egui::DragValue::new(&mut self.options.width).range(320..=7680).suffix(" ×"));
                        ui.add(egui::DragValue::new(&mut self.options.height).range(240..=4320).suffix(" px"));
                    });
                    ui.label("Tamanho inicial da janela; a barra ocupa 32 px quando ativa. Não altera o projeto Scratch.");
                    ui.checkbox(&mut self.options.auto_start, "Iniciar o projeto automaticamente");
                    ui.checkbox(&mut self.options.fullscreen, "Começar em tela cheia (F11 alterna)");
                    ui.checkbox(&mut self.options.show_controls, "Mostrar a barra de controles");
                    ui.add_enabled_ui(self.options.show_controls, |ui| {
                        ui.checkbox(&mut self.options.pause_button, "Adicionar botão de pausa entre iniciar e parar");
                    });
                    ui.checkbox(&mut self.options.hide_cursor, "Esconder o cursor do sistema");
                    ui.checkbox(&mut self.options.hide_console, "Ocultar o console do jogo (Windows)");
                    ui.horizontal(|ui| {
                        if ui.button("Cursor personalizado PNG…").clicked() {
                            self.cursor = rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file();
                        }
                        if let Some(path) = &self.cursor {
                            ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                            if ui.small_button("×").clicked() { self.cursor = None; }
                        }
                    });
                    ui.label("O cursor personalizado é exibido em 32 × 32 px.");
                    ui.label("Atalhos: F5 iniciar, F6 pausar, Esc parar, F11 tela cheia.");
                });
            });
            ui.add_space(8.);
            ui.horizontal(|ui| {
                if ui.add_enabled(idle && self.input.is_some(), egui::Button::new("Exportar para project-rust")).clicked() {
                    if let Some(d) = rfd::FileDialog::new().pick_folder() {
                        let out = d.join("project-rust");
                        let (path, info) = self.input.clone().unwrap();
                        let (options, icon, cursor) = (self.options.clone(), self.icon.clone(), self.cursor.clone());
                        self.exported_settings = None;
                        let (tx, rx) = mpsc::channel();
                        let ctx = c.clone();
                        std::thread::spawn(move || {
                            let done = export::export(&path, &info, &options, icon.as_deref(), cursor.as_deref(), &out)
                                .map(|n| (out, n, path, options, icon, cursor)).map_err(|e| e.to_string());
                            let _ = tx.send(done);
                            ctx.request_repaint();
                        });
                        self.export_job = Some(rx);
                        self.log = "Exportando o player e a fonte original…".into();
                    }
                }
                let export_matches = self.exported_settings.as_ref().is_some_and(|(path, options, icon, cursor)| {
                    self.input.as_ref().is_some_and(|(current, _)| current == path)
                        && options == &self.options && icon == &self.icon && cursor == &self.cursor
                });
                if ui.add_enabled(idle && self.out.is_some() && export_matches, egui::Button::new(format!("Compilar executável para {}", std::env::consts::OS))).clicked() {
                    let (tx, rx) = mpsc::channel();
                    let (dir, ctx) = (self.out.clone().unwrap(), c.clone());
                    std::thread::spawn(move || { let _ = tx.send(compile(&dir)); ctx.request_repaint(); });
                    self.job = Some(rx);
                    self.log = "Compilando (a primeira vez pode demorar alguns minutos)…".into();
                }
                if self.job.is_some() || self.export_job.is_some() { ui.spinner(); }
            });
            ui.separator();
            ui.label("O projeto original SB2/SB3/PMP é salvo em projects/. Para outros sistemas, envie a pasta exportada ao GitHub Actions.");
            egui::ScrollArea::vertical().max_height(160.).show(ui, |ui| {
                ui.label(egui::RichText::new(&self.log).monospace());
            });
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
            let mut options = export::Options::default();
            options.title = input.file_stem().unwrap_or_default().to_string_lossy().into();
            export::export(input, &i, &options, None, None, Path::new(out)).map(|n| (i.kind, n)).map_err(|e| e.to_string())
        });
        match result {
            Ok((kind, notes)) => println!("{kind:?} exportado para {out}\n{}", notes.join("\n")),
            Err(e) => { eprintln!("{e}"); std::process::exit(1) }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([980., 740.]).with_min_inner_size([800., 600.]),
        ..Default::default()
    };
    eframe::run_native("Scratch2Rust", options, Box::new(|_| Ok(Box::new(App::default()))))
}
