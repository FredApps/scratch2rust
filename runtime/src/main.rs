// sem janela de console no Windows quando a opção está ativa (ver build.rs)
#![cfg_attr(all(windows, hide_console), windows_subsystem = "windows")]
mod audio; mod compile; mod ext; mod flash; mod music; mod music_tables; mod load; mod sb2; mod sb3; mod stage; mod ui; mod value; mod vm;
use macroquad::prelude::*;
use serde_json::Value as J;
use std::{collections::HashMap, rc::Rc, sync::{atomic::{AtomicUsize, Ordering}, Arc, OnceLock}};
use value::Val;
use vm::*;

const BAR: f32 = 32.;
static PROJECT: &[u8] = include_bytes!("../projects/project.sb");
static TITLE: &str = include_str!("../title.txt");
static OPTIONS: OnceLock<J> = OnceLock::new();

fn options() -> &'static J {
    OPTIONS.get_or_init(|| serde_json::from_str(include_str!("../options.json")).expect("options.json inválido"))
}

fn option_bool(name: &str, default: bool) -> bool {
    options()[name].as_bool().unwrap_or(default)
}

fn icon_pixels<const N: usize>(image: &Image, size: usize) -> [u8; N] {
    let mut pixels = [0; N];
    let (width, height) = (image.width as usize, image.height as usize);
    let (out_width, out_height) = if width >= height {
        (size, (height * size / width).max(1))
    } else {
        ((width * size / height).max(1), size)
    };
    let (left, top) = ((size - out_width) / 2, (size - out_height) / 2);
    for y in 0..out_height {
        for x in 0..out_width {
            let (sx, sy) = (x * width / out_width, y * height / out_height);
            let src = (sy * width + sx) * 4;
            let dst = ((top + y) * size + left + x) * 4;
            pixels[dst..dst + 4].copy_from_slice(&image.bytes[src..src + 4]);
        }
    }
    pixels
}

fn app_icon() -> Option<macroquad::miniquad::conf::Icon> {
    let data = load::ICON?;
    let image = match Image::from_file_with_format(data, Some(ImageFormat::Png)) {
        Ok(image) => image,
        Err(error) => {
            eprintln!("Não foi possível carregar icon.png: {error}");
            return None;
        }
    };
    Some(macroquad::miniquad::conf::Icon {
        small: icon_pixels::<1024>(&image, 16),
        medium: icon_pixels::<4096>(&image, 32),
        big: icon_pixels::<16384>(&image, 64),
    })
}

fn build(mut l: load::Loaded) -> World {
    let mut w = World::new(audio::Audio::new(std::mem::take(&mut l.clips)), ext::Ext::new(load::EXTS));
    let list = load::targets(&l.project);
    let names = |t: &J| (
        t["variables"].as_array().into_iter().flatten().map(|v| (v["name"].as_str().unwrap_or("").to_string(), Val::from_json(&v["value"]))).collect::<Vec<_>>(),
        t["lists"].as_array().into_iter().flatten().map(|v| (v["listName"].as_str().unwrap_or("").to_string(), v["contents"].as_array().into_iter().flatten().map(Val::from_json).collect::<Vec<_>>())).collect::<Vec<_>>());
    let mut data: Vec<_> = list.iter().map(|t| names(t)).collect();
    let mut bitmaps = std::mem::take(&mut l.bitmaps).into_iter();
    let mut sounds = std::mem::take(&mut l.sounds).into_iter();
    let mut layers = vec![];
    for (i, t) in list.iter().enumerate() {
        let mut procs = HashMap::new();
        for s in t["scripts"].as_array().into_iter().flatten() {
            let Some(script) = s[2].as_array() else { continue };
            let Some(head) = script.first() else { continue };
            let kind = head[0].as_str().unwrap_or("");
            let (first, rest) = data.split_at_mut(1);
            let (vars, lists, gvars, glists) = if i == 0 { (&mut first[0].0, &mut first[0].1, None, None) }
                else { (&mut rest[i - 1].0, &mut rest[i - 1].1, Some(&mut first[0].0), Some(&mut first[0].1)) };
            let params = head[2].as_array().filter(|_| kind == "procDef").into_iter().flatten().enumerate().map(|(k, n)| (n.as_str().unwrap_or("").to_string(), k)).collect();
            let mut code = vec![];
            compile::block(&J::Array(script[1..].to_vec()), &mut compile::Scope { vars, lists, gvars, glists, params }, &mut code);
            let code: Rc<[compile::Ins]> = code.into();
            if kind == "procDef" {
                procs.insert(head[1].as_str().unwrap_or("").to_string(), compile::Proc { code, warp: head[4].as_bool().unwrap_or(false) });
            } else {
                let arg = if kind == "whenSensorGreaterThan" { format!("{}:{}", head[1].as_str().unwrap_or("").to_lowercase(), Val::from_json(&head[2]).num()) }
                    else if kind == "whenKeyPressed" { key_name(&Val::from_json(&head[1])) } else { head[1].as_str().unwrap_or("").to_string() };
                w.hats.push(Hat { kind: kind.into(), arg, target: i, code });
            }
        }
        let costumes = bitmaps.next().unwrap_or_default().into_iter()
            .map(|(n, b)| stage::Costume::new(n, b.rgba, b.w, b.h, b.cx, b.cy, b.res, b.smooth, b.vector)).collect();
        w.targets.push(Target { name: t["objName"].as_str().unwrap_or("Stage").into(), costumes, sounds: sounds.next().unwrap_or_default(), procs });
        let num = |k: &str, d: f64| t[k].as_f64().unwrap_or(d);
        w.insts.push(Inst { target: i, x: num("scratchX", 0.), y: num("scratchY", 0.), dir: num("direction", 90.), size: num("scale", 1.) * 100.,
            visible: i == 0 || t["visible"].as_bool().unwrap_or(true), costume: num("currentCostumeIndex", 0.) as usize,
            style: match t["rotationStyle"].as_str() { Some("leftRight") => 1, Some("none") => 2, _ => 0 },
            fx: [0.; 7], vars: vec![], lists: vec![], say: None, pen: Default::default(), volume: 100., instrument: 1, pitch: 0., pan: 0., alive: true, clone: false });
        if i > 0 { layers.push((t["indexInLibrary"].as_i64().unwrap_or(i as i64), i)); }
    }
    // no SB2 a ordem de desenho é a ordem em children; no SB3 já vem ordenado por layerOrder
    w.order = layers.into_iter().map(|l| l.1).collect();
    for (inst, (vars, lists)) in w.insts.iter_mut().zip(data) { inst.vars = vars; inst.lists = lists; }
    w.sb3 = l.sb3;
    let add = |w: &mut World, inst: usize, name: &str, list: bool, m: &J| {
        let found = if list { w.insts[inst].lists.iter().position(|v| v.0 == name) } else { w.insts[inst].vars.iter().position(|v| v.0 == name) };
        let Some(idx) = found else { return };
        let f = |k: &str, d: f64| m[k].as_f64().unwrap_or(d);
        let owner = &w.targets[w.insts[inst].target].name;
        let label = m["label"].as_str().map(String::from).unwrap_or_else(|| if inst == 0 { name.into() } else { format!("{owner}: {name}") });
        w.monitors.push(Monitor { inst, idx, list, label, x: f("x", 5.) as f32, y: f("y", 5.) as f32, w: f("width", 0.) as f32, h: f("height", 0.) as f32,
            mode: f("mode", 1.) as u8, min: f("sliderMin", 0.), max: f("sliderMax", 100.), visible: m["visible"].as_bool().unwrap_or(false) });
    };
    for m in l.project["children"].as_array().into_iter().flatten().filter(|c| c["cmd"] == "getVar:" || c["cmd"] == "contentsOfList:") {
        let owner = m["target"].as_str().unwrap_or("Stage");
        let inst = if owner == "Stage" { 0 } else { w.original(owner).unwrap_or(0) };
        add(&mut w, inst, m["param"].as_str().unwrap_or(""), m["cmd"] == "contentsOfList:", m);
    }
    // no SB2 a posição das listas fica junto da própria lista
    if !l.sb3 {
        for (i, t) in list.iter().enumerate() {
            for m in t["lists"].as_array().into_iter().flatten() { add(&mut w, i, m["listName"].as_str().unwrap_or(""), true, m); }
        }
    }
    w
}

fn handle_input(w: &mut World, o: Vec2, z: f32, bar: f32) {
    let (mx, my) = mouse_position();
    w.input.mouse = ((((mx - o.x) / z) as f64 - 240.).clamp(-240., 240.), (180. - ((my - o.y) / z) as f64).clamp(-180., 180.));
    w.input.mouse_down = is_mouse_button_down(MouseButton::Left) && my >= bar;
    w.input.clicked |= is_mouse_button_pressed(MouseButton::Left) && my >= bar;
    w.input.mouse_down |= w.input.clicked;
    let name = |k: KeyCode| -> Option<String> {
        let d = format!("{k:?}");
        Some(match k { KeyCode::Space => "space".into(), KeyCode::Left => "left arrow".into(), KeyCode::Right => "right arrow".into(), KeyCode::Up => "up arrow".into(), KeyCode::Down => "down arrow".into(), KeyCode::Enter | KeyCode::KpEnter => "enter".into(),
            _ => { let c = d.strip_prefix("Key").filter(|c| c.len() == 1).map(str::to_lowercase).or_else(|| if d.len() == 1 { Some(d.to_lowercase()) } else { d.strip_prefix("Kp").filter(|c| c.len() == 1).map(String::from) }); return c } })
    };
    w.input.tapped.extend(get_keys_pressed().into_iter().filter_map(name));
    w.input.keys = get_keys_down().into_iter().filter_map(name).chain(w.input.tapped.iter().cloned()).collect();
    if w.asking.is_some() {
        while let Some(c) = get_char_pressed() { if !c.is_control() { w.typed.push(c) } }
        if is_key_pressed(KeyCode::Backspace) { w.typed.pop(); }
        if is_key_pressed(KeyCode::Enter) { w.answer = std::mem::take(&mut w.typed); w.asking = None; }
    } else {
        while get_char_pressed().is_some() {}
        for k in get_keys_pressed().into_iter().filter_map(name) {
            w.start("whenKeyPressed", Some(&k), None, false);
            w.start("whenKeyPressed", Some("any"), None, false);
        }
    }
    if is_mouse_button_pressed(MouseButton::Left) && my >= bar {
        let (x, y) = w.input.mouse;
        let top = w.order.iter().rev().copied().find(|&i| w.insts[i].visible && w.insts[i].fx[6] < 100. && stage::hit(w, i, x, y)).unwrap_or(0);
        w.start("whenClicked", None, Some(top), true);
    }
}

fn window() -> Conf {
    let width = options()["width"].as_i64().unwrap_or(960).clamp(320, 7680) as i32;
    let height = options()["height"].as_i64().unwrap_or(752).clamp(240, 4320) as i32;
    Conf {
        window_title: options()["title"].as_str().unwrap_or(TITLE.trim()).to_string(),
        window_width: width,
        window_height: height,
        high_dpi: true,
        fullscreen: option_bool("fullscreen", false),
        sample_count: 4,
        icon: app_icon(),
        ..Default::default()
    }
}

fn draw_controls(paused: bool, show_pause: bool, width: f32) {
    draw_rectangle(0., 0., width, BAR, Color::from_rgba(36, 39, 48, 255));
    draw_circle(20., 16., 11., Color::from_rgba(54, 59, 70, 255));
    draw_triangle(vec2(16., 9.), vec2(16., 23.), vec2(27., 16.), GREEN);
    if show_pause {
        draw_circle(44., 16., 11., Color::from_rgba(54, 59, 70, 255));
        if paused {
            draw_triangle(vec2(41., 10.), vec2(41., 22.), vec2(51., 16.), WHITE);
        } else {
            draw_rectangle(40., 10., 3., 12., WHITE);
            draw_rectangle(46., 10., 3., 12., WHITE);
        }
    }
    draw_circle(68., 16., 11., Color::from_rgba(54, 59, 70, 255));
    draw_rectangle(62., 10., 12., 12., RED);
}

#[macroquad::main(window)]
async fn main() {
    let show_controls = option_bool("show_controls", true);
    let pause_enabled = option_bool("pause_button", true);
    let pause_button = show_controls && pause_enabled;
    let hide_cursor = option_bool("hide_cursor", false);
    let bar = if show_controls { BAR } else { 0. };
    let custom_cursor = match load::CURSOR {
        Some(data) => match Image::from_file_with_format(data, Some(ImageFormat::Png)) {
            Ok(image) => Some(Texture2D::from_image(&image)),
            Err(error) => {
                eprintln!("Não foi possível carregar cursor.png: {error}");
                None
            }
        },
        None => None,
    };
    show_mouse(!hide_cursor && custom_cursor.is_none());
    let (done, total) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let job = { let (d, t) = (done.clone(), total.clone()); std::thread::spawn(move || load::load(PROJECT, &d, &t)) };
    while !job.is_finished() {
        clear_background(BLACK);
        let k = done.load(Ordering::Relaxed) as f32 / total.load(Ordering::Relaxed).max(1) as f32;
        let (x, y) = (screen_width() * 0.2, screen_height() * 0.5);
        draw_rectangle_lines(x, y, screen_width() * 0.6, 16., 2., WHITE);
        draw_rectangle(x, y, screen_width() * 0.6 * k, 16., ORANGE);
        next_frame().await;
    }
    let loaded = match job.join() {
        Ok(Ok(l)) => l,
        e => { let msg = match e { Ok(Err(m)) => m, _ => "falha interna".into() }; loop { clear_background(BLACK); draw_text(&format!("Erro: {msg}"), 20., 40., 24., RED); next_frame().await } }
    };
    println!("assets carregados em {:.1} s", get_time());
    let mut world = build(loaded);
    let font = ui::font(world.sb3);
    let fx = stage::effects_material();
    // modo de teste: SCRATCH2RUST_SHOT=arquivo.png salva a tela após N passos e sai
    let shot = std::env::var("SCRATCH2RUST_SHOT").ok();
    let limit: u32 = std::env::var("SCRATCH2RUST_STEPS").ok().and_then(|v| v.parse().ok()).unwrap_or(90);
    world.now = get_time();
    if option_bool("auto_start", true) { world.green_flag(); }
    let (mut acc, mut ticks, mut reported) = (0f64, 0u32, 0);
    let (mut paused, mut pause_started, mut paused_total, mut fullscreen) =
        (false, None::<f64>, 0f64, option_bool("fullscreen", false));
    loop {
        let (sw, sh) = (screen_width(), screen_height() - bar);
        let z = (sw / 480.).min(sh / 360.).max(0.1);
        let o = vec2((sw - 480. * z) / 2., bar + (sh - 360. * z) / 2.);
        if paused {
            world.input.clicked = false;
            world.input.tapped.clear();
            world.input.mouse_down = false;
        } else {
            handle_input(&mut world, o, z, bar);
            ui::sliders(&mut world, o, z, font.as_ref());
        }
        let (mx, my) = mouse_position();
        let control_click = show_controls && is_mouse_button_pressed(MouseButton::Left) && my < bar;
        let start_requested = is_key_pressed(KeyCode::F5) || (control_click && mx < 32.);
        let pause_requested = is_key_pressed(KeyCode::F6) || (control_click && (32. ..56.).contains(&mx));
        let stop_requested = is_key_pressed(KeyCode::Escape) || (control_click && (56. ..88.).contains(&mx));
        if start_requested {
            if let Some(start) = pause_started.take() { paused_total += get_time() - start; }
            paused = false;
            world.audio.set_paused(false);
            world.now = get_time() - paused_total;
            world.green_flag();
        } else if pause_enabled && pause_requested {
            paused = !paused;
            if paused {
                pause_started = Some(get_time());
                world.audio.set_paused(true);
            } else {
                if let Some(start) = pause_started.take() { paused_total += get_time() - start; }
                world.audio.set_paused(false);
            }
        } else if stop_requested {
            if let Some(start) = pause_started.take() { paused_total += get_time() - start; }
            paused = false;
            world.audio.set_paused(false);
            world.stop_all();
        }
        if is_key_pressed(KeyCode::F11) { fullscreen = !fullscreen; set_fullscreen(fullscreen); }
        // lógica fixa em 30 passos por segundo, independente da taxa do monitor
        if paused {
            acc = 0.;
        } else {
            acc = (acc + get_frame_time() as f64).min(0.1);
            while acc >= 1. / 30. {
                acc -= 1. / 30.;
                world.now = get_time() - paused_total;
                world.tick(&get_time);
                ticks += 1;
                world.input.clicked = false;
                world.input.tapped.clear();
            }
        }
        if world.missing.len() > reported { reported = world.missing.len(); eprintln!("Sem suporte: {:?}", world.missing); }

        clear_background(BLACK);
        stage::draw(&mut world, o, z, fx.as_ref());
        ui::overlay(&world, o, z, font.as_ref());
        // cobre o que passa das bordas do palco
        let black = |x: f32, y: f32, w: f32, h: f32| if w > 0. && h > 0. { draw_rectangle(x, y, w, h, BLACK) };
        black(0., 0., o.x, screen_height()); black(o.x + 480. * z, 0., o.x, screen_height());
        black(0., bar, sw, o.y - bar); black(0., o.y + 360. * z, sw, screen_height());
        if show_controls { draw_controls(paused, pause_button, screen_width()); }
        if let Some(cursor) = &custom_cursor {
            let (mx, my) = mouse_position();
            draw_texture_ex(cursor, mx, my, WHITE, DrawTextureParams { dest_size: Some(vec2(32., 32.)), ..Default::default() });
        }
        if let Some(path) = &shot { if ticks >= limit { get_screen_data().export_png(path); println!("passos={ticks} scripts={} sem_suporte={:?}", world.threads.len(), world.missing); break; } }
        next_frame().await
    }
}
