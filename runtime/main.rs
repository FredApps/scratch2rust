// Núcleo do player: SB2. Blocos ainda não suportados são listados no terminal.
use macroquad::prelude::*;
use serde_json::{json, Value as V};
use std::{collections::{HashMap, HashSet}, io::Read};

struct Sprite { name: String, x: f32, y: f32, size: f32, shown: bool, cost: usize, dir: f32, say: String, looks: Vec<(String, Texture2D, Vec2, f32)>, vars: HashMap<String, V> }
struct Frame { code: Vec<V>, pc: usize, again: Option<V> }
struct Thread { who: usize, stack: Vec<Frame>, wake: f64 }
fn num(v: &V) -> f64 { v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(if v == &V::Bool(true) { 1. } else { 0. }) }
fn text(v: &V) -> String { v.as_str().map(String::from).unwrap_or_else(|| v.to_string()) }
fn truth(v: &V) -> bool { v.as_bool().unwrap_or(false) }

struct World { sprites: Vec<Sprite>, globals: HashMap<String, V>, sent: Vec<String>, missing: HashSet<String>, timer0: f64 }
impl World {
    fn var(&mut self, who: usize, n: &str) -> &mut V {
        if self.sprites[who].vars.contains_key(n) { self.sprites[who].vars.get_mut(n).unwrap() }
        else { self.globals.entry(n.into()).or_insert(json!(0)) }
    }
    fn eval(&mut self, w: usize, e: &V) -> V {
        let Some(a) = e.as_array() else { return e.clone() };
        let op = a[0].as_str().unwrap_or("");
        if op == "readVariable" { return self.var(w, &text(&a[1])).clone(); }
        let p: Vec<V> = a[1..].iter().map(|x| self.eval(w, x)).collect();
        let n = |i: usize| p.get(i).map(num).unwrap_or(0.);
        match op {
            "+" => json!(n(0) + n(1)), "-" => json!(n(0) - n(1)), "*" => json!(n(0) * n(1)), "/" => json!(n(0) / n(1)),
            "<" => json!(n(0) < n(1)), ">" => json!(n(0) > n(1)),
            "=" => json!(text(&p[0]).eq_ignore_ascii_case(&text(&p[1])) || n(0) == n(1) && text(&p[0]).parse::<f64>().is_ok()),
            "&" => json!(truth(&p[0]) && truth(&p[1])), "|" => json!(truth(&p[0]) || truth(&p[1])), "not" => json!(!truth(&p[0])),
            "randomFrom:to:" => json!(rand::gen_range(n(0) as i64, n(1) as i64 + 1)),
            "xpos" => json!(self.sprites[w].x), "ypos" => json!(self.sprites[w].y), "scale" => json!(self.sprites[w].size),
            "mousePressed" => json!(is_mouse_button_down(MouseButton::Left)),
            "keyPressed:" => json!(match text(&p[0]).as_str() {
                "space" => is_key_down(KeyCode::Space), "left arrow" => is_key_down(KeyCode::Left), "right arrow" => is_key_down(KeyCode::Right),
                "up arrow" => is_key_down(KeyCode::Up), "down arrow" => is_key_down(KeyCode::Down), _ => false }),
            "%" => json!(n(0) % n(1)),
            "concatenate:with:" => json!(format!("{}{}", text(&p[0]), text(&p[1]))),
            "letter:of:" => json!(text(&p[1]).chars().nth((n(0) as usize).saturating_sub(1)).map(|c| c.to_string()).unwrap_or_default()),
            "stringLength:" => json!(text(&p[0]).chars().count()),
            "contains:" => json!(text(&p[0]).to_lowercase().contains(&text(&p[1]).to_lowercase())),
            "rounded" => json!(n(0).round()),
            "computeFunction:of:" => json!(match text(&p[0]).as_str() {
                "abs" => n(1).abs(), "floor" => n(1).floor(), "ceiling" => n(1).ceil(),
                "sqrt" => n(1).sqrt(), "sin" => n(1).to_radians().sin(), "cos" => n(1).to_radians().cos(),
                "tan" => n(1).to_radians().tan(), _ => n(1) }),
            "heading" => json!(self.sprites[w].dir),
            "mouseX" => json!(mouse_position().0 - 240.),
            "mouseY" => json!(180. - mouse_position().1),
            "timer" => json!(get_time() - self.timer0),
            _ => { self.missing.insert(op.into()); json!(false) }
        }
    }
    // executa até ceder o quadro; false = script terminou
    fn step(&mut self, t: &mut Thread) -> bool {
        for _ in 0..10000 {
            let Some((pc, len, again)) = t.stack.last().map(|f| (f.pc, f.code.len(), f.again.clone())) else { return false };
            if pc >= len {
                let Some(cond) = again else { t.stack.pop(); continue };
                let done = match cond.as_i64() {
                    Some(k) => { if let Some(f) = t.stack.last_mut() { f.again = Some(json!(k - 1)); f.pc = 0; } k <= 1 }
                    None => { let d = truth(&self.eval(t.who, &cond)); if let Some(f) = t.stack.last_mut() { f.pc = 0; } d }
                };
                if done { t.stack.pop(); continue }
                return true;
            }
            let b = t.stack.last().unwrap().code[pc].clone();
            t.stack.last_mut().unwrap().pc += 1;
            let w = t.who;
            let op = b[0].as_str().unwrap_or("").to_string();
            let body = |i: usize| b[i].as_array().cloned().unwrap_or_default();
            let mut push = |code, again| t.stack.push(Frame { code, pc: 0, again });
            match op.as_str() {
                "doForever" => push(body(1), Some(V::Bool(false))),
                "doRepeat" => { let k = num(&self.eval(w, &b[1])).round() as i64; if k > 0 { push(body(2), Some(json!(k))) } }
                "doUntil" => if !truth(&self.eval(w, &b[1])) { push(body(2), Some(b[1].clone())) },
                "doIf" => if truth(&self.eval(w, &b[1])) { push(body(2), None) },
                "doIfElse" => { let i = if truth(&self.eval(w, &b[1])) { 2 } else { 3 }; push(body(i), None) }
                "doWaitUntil" => if !truth(&self.eval(w, &b[1])) { t.stack.last_mut().unwrap().pc -= 1; return true },
                "wait:elapsed:from:" => { t.wake = get_time() + num(&self.eval(w, &b[1])); return true }
                "stopScripts" => return false,
                "timerReset" => self.timer0 = get_time(),
                _ => {
                    let a = if b[1].is_null() { V::Null } else { self.eval(w, &b[1]) };
                    match op.as_str() {
                        "broadcast:" => self.sent.push(text(&a).to_lowercase()),
                        "setVar:to:" => { let v = self.eval(w, &b[2]); *self.var(w, &text(&a)) = v }
                        "changeVar:by:" => { let d = num(&self.eval(w, &b[2])); let v = self.var(w, &text(&a)); *v = json!(num(v) + d) }
                        "gotoX:y:" => { let y = num(&self.eval(w, &b[2])); let s = &mut self.sprites[w]; s.x = num(&a) as f32; s.y = y as f32 }
                        _ => { let s = &mut self.sprites[w]; let n = num(&a) as f32; match op.as_str() {
                            "show" => s.shown = true, "hide" => s.shown = false,
                            "xpos:" => s.x = n, "ypos:" => s.y = n, "changeXposBy:" => s.x += n, "changeYposBy:" => s.y += n,
                            "setSizeTo:" => s.size = n, "changeSizeBy:" => s.size += n,
                            "lookLike:" => if let Some(i) = s.looks.iter().position(|l| l.0 == text(&a)) { s.cost = i },
                            "nextCostume" => if !s.looks.is_empty() { s.cost = (s.cost + 1) % s.looks.len() },
                            "forward:" => { let r = (90. - s.dir).to_radians(); s.x += n * r.cos(); s.y += n * r.sin() },
                            "turnRight:" => s.dir += n,
                            "turnLeft:" => s.dir -= n,
                            "heading:" => s.dir = n,
                            "bounceOffEdge" => { if s.x.abs() > 240. { s.dir = -s.dir; s.x = s.x.clamp(-240., 240.) } },
                            "say:" | "think:" | "say:duration:elapsed:from:" => s.say = text(&a),
                            "timerReset" => {}
                            _ => { self.missing.insert(op.clone()); }
                        } }
                    }
                }
            }
        }
        true
    }
}
fn window() -> Conf { Conf { window_title: "Scratch2Rust".into(), window_width: 480, window_height: 360, ..Default::default() } }
#[macroquad::main(window)]
async fn main() {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(include_bytes!("../project.sb"))).unwrap();
    let mut read = |n: &str| { let mut d = vec![]; if let Ok(mut f) = z.by_name(n) { f.read_to_end(&mut d).unwrap(); } d };
    let raw: V = serde_json::from_slice(&read("project.json")).unwrap_or_default();
    let p: V = if raw.get("targets").is_some() { sb3_to_internal(&raw) } else { raw };
    let mut world = World { sprites: vec![], globals: HashMap::new(), sent: vec![], missing: HashSet::new(), timer0: get_time() };
    let mut scripts: Vec<(usize, Vec<V>)> = vec![];
    let mut targets = vec![p.clone()];
    targets.extend(p["children"].as_array().cloned().unwrap_or_default().iter().filter(|c| c.get("objName").is_some()).cloned());
    for (i, t) in targets.iter().enumerate() {
        let mut looks = vec![];
        for c in t["costumes"].as_array().cloned().unwrap_or_default().iter() {
            let md5 = text(&c["baseLayerMD5"]);
            let ext = md5.rsplit('.').next().unwrap();
            let data = { let d = read(&md5); if d.is_empty() { read(&format!("{}.{ext}", c["baseLayerID"])) } else { d } };
            let center = vec2(num(&c["rotationCenterX"]) as f32, num(&c["rotationCenterY"]) as f32);
            let res = num(&c["bitmapResolution"]).max(1.) as f32;
            let tex = if ext == "svg" {
                use resvg::{tiny_skia, usvg};
                let mut o = usvg::Options::default();
                o.fontdb_mut().load_system_fonts();
                let tree = usvg::Tree::from_data(&data, &o).unwrap();
                let s = tree.size();
                let mut px = tiny_skia::Pixmap::new(s.width().ceil() as u32, s.height().ceil() as u32).unwrap();
                resvg::render(&tree, tiny_skia::Transform::identity(), &mut px.as_mut());
                Texture2D::from_rgba8(px.width() as u16, px.height() as u16, &px.data().to_vec())
            } else { Texture2D::from_file_with_format(&data, None) };
            looks.push((text(&c["costumeName"]), tex, center, res));
        }
        let mut vars = HashMap::new();
        for v in t["variables"].as_array().into_iter().flatten() { vars.insert(text(&v["name"]), v["value"].clone()); }
        if i == 0 { world.globals.extend(vars.drain()); }
        for s in t["scripts"].as_array().into_iter().flatten() { scripts.push((i, s[2].as_array().unwrap().clone())); }
        world.sprites.push(Sprite { name: text(&t["objName"]), x: num(&t["scratchX"]) as f32, y: num(&t["scratchY"]) as f32,
            size: t["scale"].as_f64().unwrap_or(1.) as f32 * 100., shown: t["visible"].as_bool().unwrap_or(true),
            cost: num(&t["currentCostumeIndex"]) as usize, looks, vars, dir: t["direction"].as_f64().unwrap_or(90.) as f32, say: String::new() });
    }
    let start = |k: &str, msg: Option<&str>, threads: &mut Vec<Thread>| for (who, s) in &scripts {
        if s[0][0] == k && msg.map_or(true, |m| text(&s[0][1]).to_lowercase() == m) {
            threads.push(Thread { who: *who, stack: vec![Frame { code: s[1..].to_vec(), pc: 0, again: None }], wake: 0. });
        }
    };
    let mut threads = vec![];
    start("whenGreenFlag", None, &mut threads);
    let mut reported = 0;
    loop {
        threads.retain_mut(|t| t.wake > get_time() || world.step(t));
        for m in std::mem::take(&mut world.sent) { start("whenIReceive", Some(&m), &mut threads); }
        for (key, code) in [("space", KeyCode::Space), ("left arrow", KeyCode::Left), ("right arrow", KeyCode::Right), ("up arrow", KeyCode::Up), ("down arrow", KeyCode::Down)] {
            if is_key_pressed(code) { start("whenKeyPressed", Some(key), &mut threads); }
        }
        if world.missing.len() > reported { reported = world.missing.len(); eprintln!("Sem suporte: {:?}", world.missing); }
        clear_background(WHITE);
        for s in world.sprites.iter().filter(|s| s.shown || s.name == "Stage") {
            let Some((_, tex, c, res)) = s.looks.get(s.cost) else { continue };
            let k = s.size / 100. / res;
            draw_texture_ex(tex, 240. + s.x - c.x * k, 180. - s.y - c.y * k, WHITE,
                DrawTextureParams { dest_size: Some(tex.size() * k), ..Default::default() });
            if !s.say.is_empty() { draw_text(&s.say, 245. + s.x, 170. - s.y, 20., BLACK); }
        }
        next_frame().await
    }
}

// ---------- SB3 -> formato interno (mesmo formato de arrays do SB2) ----------
// Converte targets/blocks do SB3 para o formato que o player já executa,
// para SB2 e SB3 compartilharem o mesmo interpretador.
fn sb3_field(b: &V, name: &str) -> String {
    b["fields"][name][0].as_str().unwrap_or_default().to_string()
}
fn sb3_input(blocks: &V, b: &V, name: &str) -> V {
    let inp = &b["inputs"][name];
    let Some(arr) = inp.as_array() else { return V::Null };
    // [tipo, valor] ou [tipo, bloco, sombra]
    match arr.get(1) {
        Some(V::String(id)) => sb3_expr(blocks, id),
        Some(V::Array(p)) => {
            // primitiva: [4,"10"] número, [10,"texto"], [11,nome,id] broadcast, [12,nome,id] variável
            match p[0].as_i64().unwrap_or(0) {
                12 => json!(["readVariable", p[1].clone()]),
                _ => p[1].clone(),
            }
        }
        _ => V::Null,
    }
}
fn sb3_substack(blocks: &V, b: &V, name: &str) -> V {
    let inp = &b["inputs"][name];
    match inp[1].as_str() {
        Some(id) => json!(sb3_chain(blocks, id)),
        None => json!([]),
    }
}
fn sb3_expr(blocks: &V, id: &str) -> V {
    let b = &blocks[id];
    let op = b["opcode"].as_str().unwrap_or("");
    let i = |n: &str| sb3_input(blocks, b, n);
    match op {
        "operator_add" => json!(["+", i("NUM1"), i("NUM2")]),
        "operator_subtract" => json!(["-", i("NUM1"), i("NUM2")]),
        "operator_multiply" => json!(["*", i("NUM1"), i("NUM2")]),
        "operator_divide" => json!(["/", i("NUM1"), i("NUM2")]),
        "operator_mod" => json!(["%", i("NUM1"), i("NUM2")]),
        "operator_lt" => json!(["<", i("OPERAND1"), i("OPERAND2")]),
        "operator_gt" => json!([">", i("OPERAND1"), i("OPERAND2")]),
        "operator_equals" => json!(["=", i("OPERAND1"), i("OPERAND2")]),
        "operator_and" => json!(["&", i("OPERAND1"), i("OPERAND2")]),
        "operator_or" => json!(["|", i("OPERAND1"), i("OPERAND2")]),
        "operator_not" => json!(["not", i("OPERAND")]),
        "operator_random" => json!(["randomFrom:to:", i("FROM"), i("TO")]),
        "operator_join" => json!(["concatenate:with:", i("STRING1"), i("STRING2")]),
        "operator_letter_of" => json!(["letter:of:", i("LETTER"), i("STRING")]),
        "operator_length" => json!(["stringLength:", i("STRING")]),
        "operator_contains" => json!(["contains:", i("STRING1"), i("STRING2")]),
        "operator_round" => json!(["rounded", i("NUM")]),
        "operator_mathop" => json!(["computeFunction:of:", sb3_field(b, "OPERATOR"), i("NUM")]),
        "data_variable" => json!(["readVariable", sb3_field(b, "VARIABLE")]),
        "motion_xposition" => json!(["xpos"]),
        "motion_yposition" => json!(["ypos"]),
        "motion_direction" => json!(["heading"]),
        "looks_size" => json!(["scale"]),
        "sensing_mousedown" => json!(["mousePressed"]),
        "sensing_mousex" => json!(["mouseX"]),
        "sensing_mousey" => json!(["mouseY"]),
        "sensing_timer" => json!(["timer"]),
        "sensing_keypressed" => {
            // KEY_OPTION é um bloco-menu sombra; o valor vem do campo dele
            let menu_id = b["inputs"]["KEY_OPTION"][1].as_str().unwrap_or("");
            json!(["keyPressed:", sb3_field(&blocks[menu_id], "KEY_OPTION")])
        }
        "sensing_touchingobject" => json!(["touching:", "edge"]),
        _ => json!(["__unsupported_expr", op]),
    }
}
fn sb3_stmt(blocks: &V, id: &str) -> V {
    let b = &blocks[id];
    let op = b["opcode"].as_str().unwrap_or("");
    let i = |n: &str| sb3_input(blocks, b, n);
    let sub = |n: &str| sb3_substack(blocks, b, n);
    match op {
        "control_forever" => json!(["doForever", sub("SUBSTACK")]),
        "control_repeat" => json!(["doRepeat", i("TIMES"), sub("SUBSTACK")]),
        "control_if" => json!(["doIf", i("CONDITION"), sub("SUBSTACK")]),
        "control_if_else" => json!(["doIfElse", i("CONDITION"), sub("SUBSTACK"), sub("SUBSTACK2")]),
        "control_repeat_until" => json!(["doUntil", i("CONDITION"), sub("SUBSTACK")]),
        "control_wait" => json!(["wait:elapsed:from:", i("DURATION")]),
        "control_wait_until" => json!(["doWaitUntil", i("CONDITION")]),
        "control_stop" => json!(["stopScripts", sb3_field(b, "STOP_OPTION")]),
        "event_broadcast" => json!(["broadcast:", i("BROADCAST_INPUT")]),
        "event_broadcastandwait" => json!(["broadcast:", i("BROADCAST_INPUT")]),
        "data_setvariableto" => json!(["setVar:to:", sb3_field(b, "VARIABLE"), i("VALUE")]),
        "data_changevariableby" => json!(["changeVar:by:", sb3_field(b, "VARIABLE"), i("VALUE")]),
        "motion_movesteps" => json!(["forward:", i("STEPS")]),
        "motion_turnright" => json!(["turnRight:", i("DEGREES")]),
        "motion_turnleft" => json!(["turnLeft:", i("DEGREES")]),
        "motion_pointindirection" => json!(["heading:", i("DIRECTION")]),
        "motion_gotoxy" => json!(["gotoX:y:", i("X"), i("Y")]),
        "motion_changexby" => json!(["changeXposBy:", i("DX")]),
        "motion_setx" => json!(["xpos:", i("X")]),
        "motion_changeyby" => json!(["changeYposBy:", i("DY")]),
        "motion_sety" => json!(["ypos:", i("Y")]),
        "motion_ifonedgebounce" => json!(["bounceOffEdge"]),
        "looks_show" => json!(["show"]),
        "looks_hide" => json!(["hide"]),
        "looks_switchcostumeto" => {
            let menu_id = b["inputs"]["COSTUME"][1].as_str().unwrap_or("");
            json!(["lookLike:", sb3_field(&blocks[menu_id], "COSTUME")])
        }
        "looks_nextcostume" => json!(["nextCostume"]),
        "looks_changesizeby" => json!(["changeSizeBy:", i("CHANGE")]),
        "looks_setsizeto" => json!(["setSizeTo:", i("SIZE")]),
        "looks_say" => json!(["say:", i("MESSAGE")]),
        "looks_sayforsecs" => json!(["say:duration:elapsed:from:", i("MESSAGE"), i("SECS")]),
        "looks_think" => json!(["think:", i("MESSAGE")]),
        "sensing_resettimer" => json!(["timerReset"]),
        _ => json!(["__unsupported", op]),
    }
}
fn sb3_chain(blocks: &V, start: &str) -> Vec<V> {
    let mut out = vec![];
    let mut cur = Some(start.to_string());
    let mut guard = 0;
    while let Some(id) = cur {
        guard += 1;
        if guard > 100_000 { break; }
        let b = &blocks[&id];
        if b.is_null() { break; }
        out.push(sb3_stmt(blocks, &id));
        cur = b["next"].as_str().map(String::from);
    }
    out
}
fn sb3_to_internal(p: &V) -> V {
    let mut children = vec![];
    let mut stage = json!({});
    for t in p["targets"].as_array().cloned().unwrap_or_default() {
        let blocks = &t["blocks"];
        let mut scripts = vec![];
        if let Some(map) = blocks.as_object() {
            for (_id, b) in map {
                if b["topLevel"].as_bool() != Some(true) { continue; }
                let head = match b["opcode"].as_str().unwrap_or("") {
                    "event_whenflagclicked" => json!(["whenGreenFlag"]),
                    "event_whenbroadcastreceived" => json!(["whenIReceive", sb3_field(b, "BROADCAST_OPTION")]),
                    "event_whenkeypressed" => json!(["whenKeyPressed", sb3_field(b, "KEY_OPTION")]),
                    "event_whenthisspriteclicked" | "event_whenstageclicked" => json!(["whenClicked"]),
                    _ => continue,
                };
                let mut script = vec![head];
                if let Some(next) = b["next"].as_str() { script.extend(sb3_chain(blocks, next)); }
                scripts.push(json!([0, 0, script]));
            }
        }
        let costumes: Vec<V> = t["costumes"].as_array().cloned().unwrap_or_default().iter().map(|c| json!({
            "costumeName": c["name"], "baseLayerMD5": c["md5ext"],
            "baseLayerID": c["md5ext"].as_str().unwrap_or("").rsplit_once('.').map(|(a, _)| a).unwrap_or(""),
            "rotationCenterX": c["rotationCenterX"], "rotationCenterY": c["rotationCenterY"],
            "bitmapResolution": c["bitmapResolution"],
        })).collect();
        let variables: Vec<V> = t["variables"].as_object().map(|m| m.values()
            .map(|v| json!({"name": v[0], "value": v[1]})).collect()).unwrap_or_default();
        let obj = json!({
            "objName": if t["isStage"].as_bool() == Some(true) { json!("Stage") } else { t["name"].clone() },
            "scratchX": t["x"], "scratchY": t["y"],
            "scale": t["size"].as_f64().unwrap_or(100.) / 100.,
            "visible": t["visible"], "currentCostumeIndex": t["currentCostume"],
            "costumes": costumes, "variables": variables, "scripts": scripts,
            "direction": t["direction"],
        });
        if t["isStage"].as_bool() == Some(true) { stage = obj; } else { children.push(obj); }
    }
    stage["children"] = json!(children);
    stage
}

#[cfg(test)]
mod sb3_tests {
    use super::*;
    #[test]
    fn converts_flag_script() {
        let p: V = serde_json::from_str(r#"{"targets":[
          {"isStage":true,"name":"Stage","costumes":[],"variables":{},"blocks":{}},
          {"isStage":false,"name":"Cat","x":10,"y":20,"size":100,"visible":true,"currentCostume":0,
           "costumes":[{"name":"c1","md5ext":"abc.svg","bitmapResolution":1,"rotationCenterX":5,"rotationCenterY":5}],
           "variables":{"v1":["score",0]},
           "blocks":{
             "a":{"opcode":"event_whenflagclicked","next":"b","topLevel":true,"inputs":{},"fields":{}},
             "b":{"opcode":"control_repeat","next":null,"inputs":{"TIMES":[1,[4,"3"]],"SUBSTACK":[2,"c"]},"fields":{}},
             "c":{"opcode":"motion_movesteps","next":"d","inputs":{"STEPS":[1,[4,"10"]]},"fields":{}},
             "d":{"opcode":"data_changevariableby","next":null,"inputs":{"VALUE":[1,[4,"1"]]},"fields":{"VARIABLE":["score","v1"]}}
           }}]}"#).unwrap();
        let out = sb3_to_internal(&p);
        let script = &out["children"][0]["scripts"][0][2];
        assert_eq!(script[0][0], "whenGreenFlag");
        assert_eq!(script[1][0], "doRepeat");
        assert_eq!(script[1][2][0][0], "forward:");
        assert_eq!(script[1][2][1][0], "changeVar:by:");
        assert_eq!(out["children"][0]["variables"][0]["name"], "score");
    }
}
