use crate::{audio::Audio, compile::*, ext::Ext, stage::{self, Costume, Pen}, value::Val};
use std::{collections::{HashMap, HashSet}, rc::Rc};

pub const MAX_CLONES: usize = 300;

pub struct Hat { pub kind: String, pub arg: String, pub target: usize, pub code: Rc<[Ins]> }
pub struct Target { pub name: String, pub costumes: Vec<Costume>, pub sounds: Vec<(String, usize)>, pub procs: HashMap<String, Proc> }

#[derive(Clone)]
pub struct Inst {
    pub target: usize, pub x: f64, pub y: f64, pub dir: f64, pub size: f64, pub visible: bool, pub costume: usize,
    pub style: u8, // 0 girar, 1 esquerda-direita, 2 não girar
    pub fx: [f64; 7], pub vars: Vec<(String, Val)>, pub lists: Vec<(String, Vec<Val>)>,
    pub say: Option<(String, bool, u64)>, pub pen: Pen, pub volume: f64, pub instrument: usize, pub pitch: f64, pub pan: f64,
    pub alive: bool, pub clone: bool,
}
pub const FX: [&str; 7] = ["color", "fisheye", "whirl", "pixelate", "mosaic", "brightness", "ghost"];

struct Call { ret_pc: usize, code: Rc<[Ins]>, params: Vec<Val>, warp: bool, loops: usize }
enum Wait { None, Until(f64), Threads(Vec<u64>), Sound(u64), Answer, Glide { start: f64, dur: f64, from: (f64, f64), to: (f64, f64) } }
pub struct Thread { id: u64, hat: usize, pub inst: usize, code: Rc<[Ins]>, pc: usize, loops: Vec<f64>, calls: Vec<Call>, wait: Wait, warp: bool, dead: bool, note: Option<u64> }

impl Thread {
    fn stub(&self) -> Thread { Thread { id: self.id, hat: self.hat, inst: self.inst, code: self.code.clone(), pc: 0, loops: vec![], calls: vec![], wait: Wait::None, warp: false, dead: false, note: self.note } }
}

#[derive(Default)]
pub struct Input { pub mouse: (f64, f64), pub mouse_down: bool, pub keys: HashSet<String>, pub clicked: bool, pub tapped: Vec<String> }

/// mode: 1 normal, 2 grande, 3 controle deslizante. `list` indica monitor de lista.
pub struct Monitor { pub inst: usize, pub idx: usize, pub list: bool, pub label: String, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub mode: u8, pub min: f64, pub max: f64, pub visible: bool }

pub struct World {
    pub targets: Vec<Target>, pub insts: Vec<Inst>, pub order: Vec<usize>, pub hats: Vec<Hat>, pub threads: Vec<Thread>,
    pub input: Input, pub audio: Audio, pub ext: Ext, pub monitors: Vec<Monitor>, pub pen_layer: stage::PenLayer,
    pub answer: String, pub asking: Option<(usize, String)>, pub typed: String,
    pub sb3: bool, pub music: crate::music::Music, edges: HashSet<usize>, pub missing: HashSet<String>, pub now: f64, pub timer0: f64, pub redraw: bool, pub tempo: f64,
    next_id: u64, seed: u64, turbo_stop: bool,
}

impl World {
    pub fn new(audio: Audio, ext: Ext) -> World {
        World { targets: vec![], insts: vec![], order: vec![], hats: vec![], threads: vec![], input: Input::default(), audio, ext,
            monitors: vec![], pen_layer: stage::PenLayer::new(), answer: String::new(), asking: None, typed: String::new(),
            sb3: false, music: Default::default(), edges: HashSet::new(), missing: HashSet::new(), now: 0., timer0: 0., redraw: false, tempo: 60., next_id: 1, seed: 0x9E3779B97F4A7C15, turbo_stop: false }
    }
    fn rand(&mut self) -> f64 {
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Inicia os scripts de um evento; retorna os ids (usado por "transmitir e esperar").
    pub fn start(&mut self, kind: &str, arg: Option<&str>, only: Option<usize>, restart: bool) -> Vec<u64> {
        let mut ids = vec![];
        for h in 0..self.hats.len() {
            let hat = &self.hats[h];
            if hat.kind != kind || arg.is_some_and(|a| !hat.arg.eq_ignore_ascii_case(a)) { continue; }
            let (target, code) = (hat.target, hat.code.clone());
            for i in self.order.clone().into_iter().rev().chain([0]) {
                if self.insts[i].target != target || only.is_some_and(|o| o != i) { continue; }
                let old = self.threads.iter().position(|t| t.hat == h && t.inst == i && !t.dead);
                if old.is_some() && !restart { continue; }
                self.next_id += 1;
                let t = Thread { id: self.next_id, hat: h, inst: i, code: code.clone(), pc: 0, loops: vec![], calls: vec![], wait: Wait::None, warp: false, dead: false, note: None };
                ids.push(t.id);
                match old { Some(p) => self.threads[p] = t, None => self.threads.push(t) }
            }
        }
        ids
    }

    /// O script em execução foi substituído por uma nova cópia?
    fn restarted(&self, t: &Thread) -> bool { self.threads.iter().any(|o| o.hat == t.hat && o.inst == t.inst && o.id != t.id && !o.dead) }

    pub fn green_flag(&mut self) {
        self.stop_all();
        self.timer0 = self.now;
        self.start("whenGreenFlag", None, None, true);
    }
    pub fn stop_all(&mut self) {
        self.threads.iter_mut().for_each(|t| t.dead = true);
        for i in 0..self.insts.len() {
            let s = &mut self.insts[i];
            s.say = None; s.fx = [0.; 7]; s.pitch = 0.; s.pan = 0.;
            if s.clone { self.remove(i); }
        }
        self.edges.clear();
        self.audio.stop_all();
        self.asking = None;
    }
    fn remove(&mut self, i: usize) {
        self.insts[i].alive = false;
        self.order.retain(|&o| o != i);
        self.threads.iter_mut().filter(|t| t.inst == i).for_each(|t| t.dead = true);
        // The slot is reused by a later clone (possibly of another sprite):
        // monitors and sounds keyed by this slot must not carry over, or the
        // new clone inherits the old clone's monitor (indexing its own,
        // possibly shorter, variable list) and its still-playing sounds.
        self.monitors.retain(|m| m.inst != i);
        self.audio.stop_owner(i);
    }

    /// Um passo lógico (30 por segundo, como no Scratch).
    pub fn tick(&mut self, clock: &dyn Fn() -> f64) {
        self.redraw = false;
        self.turbo_stop = false;
        let begin = clock();
        // "quando cronômetro > N": dispara ao passar do valor
        for h in 0..self.hats.len() {
            if self.hats[h].kind != "whenSensorGreaterThan" { continue; }
            let Some(("timer", limit)) = self.hats[h].arg.split_once(':') else { continue };
            let above = self.now - self.timer0 > limit.parse().unwrap_or(f64::MAX);
            if !above { self.edges.remove(&h); }
            else if self.edges.insert(h) { let arg = self.hats[h].arg.clone(); self.start("whenSensorGreaterThan", Some(&arg), None, false); }
        }
        loop {
            let mut ran = false;
            let mut i = 0;
            while i < self.threads.len() {
                if !self.threads[i].dead {
                    let stub = self.threads[i].stub();
                    let mut t = std::mem::replace(&mut self.threads[i], stub);
                    let (progress, alive) = self.run(&mut t, clock);
                    ran |= progress;
                    if self.threads[i].id == t.id && !self.threads[i].dead { t.dead = !alive; self.threads[i] = t; }
                }
                i += 1;
            }
            self.threads.retain(|t| !t.dead);
            if !ran || self.redraw || self.turbo_stop || clock() - begin > 0.025 { break; }
        }
    }

    /// Executa até ceder. Retorna (avançou, continua vivo).
    fn run(&mut self, t: &mut Thread, clock: &dyn Fn() -> f64) -> (bool, bool) {
        match &t.wait {
            Wait::None => {}
            Wait::Until(at) => { if self.now < *at { return (false, true); } t.wait = Wait::None; }
            Wait::Threads(ids) => { if self.threads.iter().any(|o| !o.dead && ids.contains(&o.id)) { return (false, true); } t.wait = Wait::None; }
            Wait::Sound(id) => { if self.audio.playing(*id) { return (false, true); } t.wait = Wait::None; }
            Wait::Answer => { if self.asking.is_some() { return (false, true); } t.wait = Wait::None; }
            &Wait::Glide { start, dur, from, to } => {
                let k = ((self.now - start) / dur).min(1.);
                self.move_to(t.inst, from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
                if k < 1. { return (false, true); }
                t.wait = Wait::None;
            }
        }
        let started = clock();
        let mut steps = 0u32;
        loop {
            steps += 1;
            // proteção contra travamento: laço em "sem atualizar tela" cede após 500 ms
            if steps % 4096 == 0 && clock() - started > 0.5 { self.turbo_stop = true; return (true, true); }
            let code = t.code.clone();
            let Some(ins) = code.get(t.pc) else {
                let Some(c) = t.calls.pop() else { return (true, false) };
                t.pc = c.ret_pc; t.code = c.code; t.warp = c.warp; t.loops.truncate(c.loops);
                continue;
            };
            t.pc += 1;
            match ins {
                Ins::Jmp(a) => t.pc = *a,
                Ins::JmpFalse(c, a) => if !self.eval(t, c).truth() { t.pc = *a },
                Ins::Yield => if !t.warp { return (true, true) },
                Ins::Repeat(n, end) => { let n = self.eval(t, n).num().round(); if n >= 1. { t.loops.push(n) } else { t.pc = *end } }
                Ins::Next(a) => if let Some(n) = t.loops.last_mut() { *n -= 1.; if *n >= 1. { t.pc = *a } else { t.loops.pop(); } },
                Ins::WaitUntil(c) => if !self.eval(t, c).truth() { t.pc -= 1; return (false, true) },
                Ins::Call(spec, args) => {
                    let params: Vec<Val> = args.iter().map(|a| self.eval(t, a)).collect();
                    let target = self.insts[t.inst].target;
                    let Some(p) = self.targets[target].procs.get(&**spec).cloned() else { continue };
                    let recursive = t.calls.iter().any(|c| Rc::ptr_eq(&c.code, &p.code)) || Rc::ptr_eq(&t.code, &p.code);
                    if t.calls.len() > 10_000 { return (true, false); }
                    t.calls.push(Call { ret_pc: t.pc, code: std::mem::replace(&mut t.code, p.code), params, warp: t.warp, loops: t.loops.len() });
                    t.pc = 0;
                    t.warp |= p.warp;
                    if recursive && !t.warp { return (true, true); }
                }
                Ins::Cmd(op, args) => {
                    if let Some(alive) = self.command(t, op, args) { return (true, alive); }
                }
            }
        }
    }

    fn mouse_or_sprite(&mut self, name: &str) -> Option<(f64, f64)> {
        match name {
            "_mouse_" => Some(self.input.mouse),
            "_random_" => Some(((self.rand() * 480. - 240.).round(), (self.rand() * 360. - 180.).round())),
            _ => self.original(name).map(|i| (self.insts[i].x, self.insts[i].y)),
        }
    }
    pub fn original(&self, name: &str) -> Option<usize> {
        if name == "_stage_" { return Some(0); }
        self.insts.iter().position(|s| !s.clone && self.targets[s.target].name == name)
    }
    fn move_to(&mut self, i: usize, x: f64, y: f64) {
        if i == 0 { return; }
        let s = &mut self.insts[i];
        let (ox, oy) = (s.x, s.y);
        s.x = x; s.y = y;
        if s.pen.down { let p = s.pen.clone(); self.pen_layer.line(&p, (ox, oy), (x, y)); }
        if s.visible || s.pen.down { self.redraw = true; }
    }
    fn set_costume(&mut self, i: usize, v: &Val) {
        let n = self.targets[self.insts[i].target].costumes.len() as i64;
        if n == 0 { return; }
        let cur = self.insts[i].costume as i64;
        let by_name = |name: &str| self.targets[self.insts[i].target].costumes.iter().position(|c| c.name == name).map(|p| p as i64);
        let idx = match v {
            Val::N(x) => x.round() as i64 - 1,
            v => { let s = v.str(); by_name(&s).unwrap_or_else(|| match &*s {
                "next costume" | "next backdrop" => cur + 1,
                "previous costume" | "previous backdrop" => cur - 1,
                "random backdrop" => {
                    // Advance the RNG (reading the seed directly picked the
                    // same backdrop forever) and never pick the current one,
                    // matching Scratch.
                    if n > 1 { let k = (self.rand() * (n - 1) as f64) as i64; if k >= cur { k + 1 } else { k } }
                    else { cur }
                }
                _ => s.trim().parse::<f64>().map(|x| x.round() as i64 - 1).unwrap_or(cur) }) }
        };
        self.insts[i].costume = idx.rem_euclid(n) as usize;
        self.redraw = true;
    }
    fn backdrop(&mut self, v: &Val) -> Vec<u64> {
        self.set_costume(0, v);
        let name = self.targets[0].costumes.get(self.insts[0].costume).map(|c| c.name.clone()).unwrap_or_default();
        self.start("whenSceneStarts", Some(&name), None, true)
    }
    fn cell<'a>(&'a mut self, t: &Thread, r: Ref) -> &'a mut Val { let i = if r.global { 0 } else { t.inst }; &mut self.insts[i].vars[r.idx].1 }
    fn list<'a>(&'a mut self, t: &Thread, e: &Expr) -> &'a mut Vec<Val> {
        let Expr::List(r) = e else { unreachable!("argumento de lista") };
        let i = if r.global { 0 } else { t.inst };
        &mut self.insts[i].lists[r.idx].1
    }
    /// Índice 1..=len, aceitando "last" e "random".
    fn index(&mut self, v: &Val, len: usize) -> Option<usize> {
        let i = match &*v.str() {
            "last" => len as i64,
            "random" | "any" => (self.rand() * len as f64) as i64 + 1,
            _ => v.num().floor() as i64,
        };
        (i >= 1 && i as usize <= len).then(|| i as usize - 1)
    }
    fn say(&mut self, i: usize, text: &str, think: bool) -> u64 {
        self.next_id += 1;
        self.insts[i].say = (!text.is_empty()).then(|| (text.chars().take(330).collect(), think, self.next_id));
        self.redraw = true;
        self.next_id
    }

    /// None = segue no mesmo quadro; Some(vivo) = cede.
    fn command(&mut self, t: &mut Thread, op: &str, args: &[Expr]) -> Option<bool> {
        let i = t.inst;
        macro_rules! a { ($k:expr) => { match args.get($k) { Some(e) => self.eval(t, e), None => Val::s("") } } }
        macro_rules! n { ($k:expr) => { a!($k).num() } }
        macro_rules! s { ($k:expr) => { a!($k).str() } }
        match op {
            // movimento
            "forward:" => { let d = n!(0); let r = self.insts[i].dir.to_radians(); let s = &self.insts[i]; self.move_to(i, s.x + d * r.sin(), s.y + d * r.cos()) }
            "turnRight:" | "turnLeft:" | "heading:" => {
                let v = n!(0);
                let d = match op { "turnRight:" => self.insts[i].dir + v, "turnLeft:" => self.insts[i].dir - v, _ => v };
                self.insts[i].dir = 180. - (180. - d).rem_euclid(360.); self.redraw = true;
            }
            "pointTowards:" => { let to = s!(0); if let Some((x, y)) = self.mouse_or_sprite(&to) { let s = &self.insts[i]; self.insts[i].dir = (x - s.x).atan2(y - s.y).to_degrees(); self.redraw = true; } }
            "gotoX:y:" => { let (x, y) = (n!(0), n!(1)); self.move_to(i, x, y) }
            "gotoSpriteOrMouse:" => { let to = s!(0); if let Some((x, y)) = self.mouse_or_sprite(&to) { self.move_to(i, x, y) } }
            "xpos:" => { let x = n!(0); let y = self.insts[i].y; self.move_to(i, x, y) }
            "ypos:" => { let y = n!(0); let x = self.insts[i].x; self.move_to(i, x, y) }
            "changeXposBy:" => { let d = n!(0); let s = &self.insts[i]; self.move_to(i, s.x + d, s.y) }
            "changeYposBy:" => { let d = n!(0); let s = &self.insts[i]; self.move_to(i, s.x, s.y + d) }
            "glideSecs:toX:y:elapsed:from:" | "glideTo" => {
                let dur = n!(0);
                let to = if op == "glideTo" { let n = s!(1); self.mouse_or_sprite(&n)? } else { (n!(1), n!(2)) };
                if dur <= 0. { self.move_to(i, to.0, to.1) } else { t.wait = Wait::Glide { start: self.now, dur, from: (self.insts[i].x, self.insts[i].y), to }; return Some(true); }
            }
            "bounceOffEdge" => if let Some((l, b, r, top)) = stage::bounds(self, i) {
                let d = self.insts[i].dir.to_radians();
                let (mut vx, mut vy) = (d.sin(), d.cos());
                let (mut dx, mut dy) = (0., 0.);
                if l < -240. { vx = vx.abs(); dx = -240. - l } if r > 240. { vx = -vx.abs(); dx = 240. - r }
                if b < -180. { vy = vy.abs(); dy = -180. - b } if top > 180. { vy = -vy.abs(); dy = 180. - top }
                if dx != 0. || dy != 0. { self.insts[i].dir = vx.atan2(vy).to_degrees(); let s = &self.insts[i]; self.move_to(i, s.x + dx, s.y + dy) }
            }
            "setRotationStyle" => { let v = s!(0); self.insts[i].style = match &*v { "left-right" => 1, "don't rotate" => 2, _ => 0 }; self.redraw = true }
            // aparência
            "show" | "hide" => { self.insts[i].visible = op == "show"; self.redraw = true }
            "lookLike:" => { let v = a!(0); self.set_costume(i, &v) }
            "nextCostume" => { let v = Val::N(self.insts[i].costume as f64 + 2.); self.set_costume(i, &v) }
            "startScene" => { let v = a!(0); self.backdrop(&v); }
            "startSceneAndWait" => { let v = a!(0); t.wait = Wait::Threads(self.backdrop(&v)); return Some(true) }
            "nextScene" => { let v = Val::N(self.insts[0].costume as f64 + 2.); self.backdrop(&v); }
            "setSizeTo:" => { let v = n!(0); self.insts[i].size = v.clamp(1., 5000.); self.redraw = true }
            "changeSizeBy:" => { let v = n!(0); self.insts[i].size = (self.insts[i].size + v).clamp(1., 5000.); self.redraw = true }
            "setGraphicEffect:to:" | "changeGraphicEffect:by:" => {
                let name = s!(0).to_lowercase(); let v = n!(1);
                if let Some(k) = FX.iter().position(|f| *f == name) {
                    let cur = &mut self.insts[i].fx[k];
                    *cur = if op.starts_with("change") { *cur + v } else { v };
                    if k == 6 { *cur = cur.clamp(0., 100.) } if k == 5 { *cur = cur.clamp(-100., 100.) }
                    self.redraw = true;
                }
            }
            "filterReset" => { self.insts[i].fx = [0.; 7]; self.redraw = true }
            "comeToFront" => self.layer(i, i64::MAX),
            "goBackByLayers:" => { let v = n!(0); self.layer(i, -(v as i64)) }
            "goFrontBack" => { let v = s!(0); self.layer(i, if &*v == "back" { i64::MIN } else { i64::MAX }) }
            "goLayers" => { let dir = s!(0); let v = n!(1) as i64; self.layer(i, if &*dir == "backward" { -v } else { v }) }
            "say:" | "think:" => { let v = s!(0); self.say(i, &v, op == "think:"); }
            "say:duration:elapsed:from:" | "think:duration:elapsed:from:" => {
                let v = s!(0); let d = n!(1); let mine = self.say(i, &v, op.starts_with("think"));
                // apaga o balão ao terminar a espera
                t.wait = Wait::Until(self.now + d);
                let clear: Rc<[Ins]> = vec![Ins::Cmd("endSay".into(), Box::new([Expr::Lit(Val::N(mine as f64))]))].into();
                t.calls.push(Call { ret_pc: t.pc, code: std::mem::replace(&mut t.code, clear), params: vec![], warp: t.warp, loops: t.loops.len() });
                t.pc = 0; return Some(true);
            }
            "endSay" => { let id = n!(0); if self.insts[i].say.as_ref().is_some_and(|x| x.2 as f64 == id) { self.say(i, "", false); } }
            // música
            "noteOn:duration:elapsed:from:" | "playDrum" | "drum:duration:elapsed:from:" => {
                let v = n!(0);
                let secs = n!(1).clamp(0., 100.) * 60. / self.tempo;
                let s = &self.insts[i];
                // A looped SB2 note is generated sample by sample (100 beats at
                // tempo 20 is 300 s); do not generate one the voice cap drops.
                let clip = if self.audio.voices_full() { None }
                    else if op.starts_with("noteOn") { self.music.note(self.sb3, s.instrument, v, secs) }
                    else { self.music.drum(self.sb3, op.starts_with("drum:"), v.round() as i64, secs) };
                if let Some(c) = clip {
                    let id = self.audio.play_note(c, i, s.volume);
                    // Scratch 2 keeps the note player on the thread, so
                    // stopping the thread stops the note; drums are not
                    // kept, and Scratch 3's music extension does not stop
                    // notes when a target's scripts stop.
                    if op.starts_with("noteOn") && !self.sb3 { t.note = Some(id); }
                }
                t.wait = Wait::Until(self.now + secs); return Some(true)
            }
            "instrument:" | "midiInstrument:" => {
                let v = n!(0).round() as i64;
                self.insts[i].instrument = if op == "instrument:" { if self.sb3 { (v - 1).rem_euclid(21) as usize + 1 } else { v.clamp(1, 21) as usize } }
                    else { crate::music_tables::MIDI_MAP[(v - 1).clamp(0, 127) as usize] as usize };
            }
            // som
            "playSound:" | "doPlaySoundAndWait" => {
                let v = a!(0);
                let s = &self.insts[i];
                let sounds = &self.targets[s.target].sounds;
                let found = sounds.iter().position(|x| *x.0 == *v.str()).or_else(|| {
                    let n = v.str().trim().parse::<f64>().ok()?; (!sounds.is_empty()).then(|| (n.round() as i64 - 1).rem_euclid(sounds.len() as i64) as usize) });
                if let Some(k) = found {
                    let id = self.audio.play(sounds[k].1, i, s.volume, s.pitch, s.pan);
                    if op == "doPlaySoundAndWait" { t.wait = Wait::Sound(id); return Some(true); }
                }
            }
            "stopAllSounds" => self.audio.stop_all(),
            "setVolumeTo:" | "changeVolumeBy:" => { let v = n!(0); let s = &mut self.insts[i]; s.volume = (if op == "setVolumeTo:" { v } else { s.volume + v }).clamp(0., 100.); self.audio.volume(i, s.volume) }
            "setSoundEffect" | "changeSoundEffect" => { let e = s!(0).to_uppercase(); let v = n!(1); let s = &mut self.insts[i];
                let slot = if e.starts_with("PAN") { &mut s.pan } else { &mut s.pitch };
                *slot = if op.starts_with("set") { v } else { *slot + v }; }
            "clearSoundEffects" => { self.insts[i].pitch = 0.; self.insts[i].pan = 0. }
            "setTempoTo:" => self.tempo = n!(0).clamp(20., 500.),
            "changeTempoBy:" => self.tempo = (self.tempo + n!(0)).clamp(20., 500.),
            "rest:elapsed:from:" => { t.wait = Wait::Until(self.now + n!(0) * 60. / self.tempo); return Some(true) }
            // eventos e controle
            "broadcast:" => { let m = s!(0); if self.start("whenIReceive", Some(&m), None, true).len() > 0 && self.restarted(t) { return Some(false) } }
            "doBroadcastAndWait" => { let m = s!(0); let ids = self.start("whenIReceive", Some(&m), None, true); if self.restarted(t) { return Some(false) } t.wait = Wait::Threads(ids); return Some(true) }
            "wait:elapsed:from:" => { let d = n!(0); t.wait = Wait::Until(self.now + d.max(0.)); self.redraw = true; return Some(true) }
            "stopScripts" => match &*s!(0) {
                "all" => { self.stop_all(); return Some(false) }
                "this script" => match t.calls.last() { Some(_) => t.pc = t.code.len(), None => return Some(false) },
                _ => {
                    // Scratch stops the sound a stopped script is waiting
                    // on: scratch-flash's stopThreadsFor stops the thread's
                    // sound player, and scratch-vm stops a target's waiting
                    // sounds on STOP_FOR_TARGET. A sound started with the
                    // non-waiting play block is not tied to a script and
                    // keeps playing, as in Scratch. Menu scripts rely on
                    // this: stop other scripts, then play the new track,
                    // with no stop-all-sounds block.
                    let mut sounds = vec![];
                    for o in self.threads.iter_mut().filter(|o| o.inst == i && o.id != t.id) {
                        if let Wait::Sound(id) = o.wait { sounds.push(id); }
                        if let Some(id) = o.note { sounds.push(id); }
                        o.dead = true;
                    }
                    for id in sounds { self.audio.stop(id); }
                }
            },
            "createCloneOf" => {
                let name = s!(0);
                let src = if &*name == "_myself_" { Some(i) } else { self.original(&name) };
                if let Some(src) = src.filter(|&s| s != 0) {
                    if self.insts.iter().filter(|s| s.alive && s.clone).count() < MAX_CLONES {
                        let mut c = self.insts[src].clone(); c.clone = true; c.say = None;
                        // reaproveita posições livres que nenhum script ainda referencia
                        let id = match self.insts.iter().position(|x| !x.alive && x.clone) {
                            Some(k) if self.threads.iter().all(|o| o.inst != k) => { self.insts[k] = c; k }
                            _ => { self.insts.push(c); self.insts.len() - 1 }
                        };
                        let at = self.order.iter().position(|&o| o == src).unwrap_or(0);
                        self.order.insert(at, id);
                        self.start("whenCloned", None, Some(id), true);
                        self.redraw = true;
                    }
                }
            }
            "deleteClone" => if self.insts[i].clone { self.remove(i); self.redraw = true; return Some(false) },
            // sensores
            "doAsk" => {
                if self.asking.is_some() { t.pc -= 1; return Some(true); }
                let q = s!(0); self.asking = Some((i, q.to_string())); self.typed.clear(); t.wait = Wait::Answer; return Some(true)
            }
            "timerReset" => self.timer0 = self.now,
            // dados
            "setVar:to:" => { let v = a!(1); if let Some(Expr::Var(r)) = args.first() { *self.cell(t, *r) = v; } }
            "changeVar:by:" => { let d = n!(1); if let Some(Expr::Var(r)) = args.first() { let c = self.cell(t, *r); *c = Val::N(c.num() + d); } }
            "showVariable:" | "hideVariable:" => if let Some(Expr::Var(r)) = args.first() { self.monitor(if r.global { 0 } else { i }, r.idx, false, op == "showVariable:") },
            "showList:" | "hideList:" => if let Some(Expr::List(r)) = args.first() { self.monitor(if r.global { 0 } else { i }, r.idx, true, op == "showList:") },
            "append:toList:" => { let v = a!(0); let l = self.list(t, &args[1]); if l.len() < 200_000 { l.push(v) } }
            "deleteAll" => self.list(t, &args[0]).clear(),
            "deleteLine:ofList:" => { let v = a!(0); if &*v.str() == "all" { self.list(t, &args[1]).clear() } else { let len = self.list(t, &args[1]).len(); if let Some(k) = self.index(&v, len) { self.list(t, &args[1]).remove(k); } } }
            "insert:at:ofList:" => { let item = a!(0); let v = a!(1); let len = self.list(t, &args[2]).len(); if let Some(k) = self.index(&v, len + 1) { self.list(t, &args[2]).insert(k, item) } }
            "setLine:ofList:to:" => { let v = a!(0); let item = a!(2); let len = self.list(t, &args[1]).len(); if let Some(k) = self.index(&v, len) { self.list(t, &args[1])[k] = item } }
            // caneta
            "clearPenTrails" => { self.pen_layer.clear(); self.redraw = true }
            "stampCostume" => { stage::stamp(self, i); self.redraw = true }
            "putPenDown" => { let s = &mut self.insts[i]; s.pen.down = true; let (p, x, y) = (s.pen.clone(), s.x, s.y); self.pen_layer.line(&p, (x, y), (x, y)); self.redraw = true }
            "putPenUp" => self.insts[i].pen.down = false,
            "penColor:" => { let v = a!(0); self.insts[i].pen.set_color(&v) }
            "penSize:" => self.insts[i].pen.size = n!(0).clamp(1., 1200.),
            "changePenSizeBy:" => { let v = n!(0); let p = &mut self.insts[i].pen; p.size = (p.size + v).clamp(1., 1200.) }
            "setPenParam" | "changePenParam" => { let k = s!(0); let v = n!(1); self.insts[i].pen.param(&k, v, op == "changePenParam") }
            "setPenHueTo:" => { let v = n!(0); self.insts[i].pen.param("color", v / 2., false) }
            "changePenHueBy:" => { let v = n!(0); self.insts[i].pen.param("color", v / 2., true) }
            "setPenShadeTo:" => { let v = n!(0); self.insts[i].pen.param("brightness", v, false) }
            "changePenShadeBy:" => { let v = n!(0); self.insts[i].pen.param("brightness", v, true) }
            "noop" => {}
            "__ext" => { self.extension(t, args); }
            _ => { self.missing.insert(op.into()); }
        }
        None
    }

    fn monitor(&mut self, inst: usize, idx: usize, list: bool, show: bool) {
        self.redraw = true;
        if let Some(m) = self.monitors.iter_mut().find(|m| m.inst == inst && m.idx == idx && m.list == list) { m.visible = show; return; }
        if !show { return; }
        let y = 8. + self.monitors.len() as f32 * 26.;
        let name = if list { &self.insts[inst].lists[idx].0 } else { &self.insts[inst].vars[idx].0 };
        let label = if inst == 0 { name.clone() } else { format!("{}: {name}", self.targets[self.insts[inst].target].name) };
        self.monitors.push(Monitor { inst, idx, list, label, x: 5., y, w: 0., h: 0., mode: 1, min: 0., max: 100., visible: true });
    }

    fn layer(&mut self, i: usize, by: i64) {
        let Some(at) = self.order.iter().position(|&o| o == i) else { return };
        self.order.remove(at);
        let to = (at as i64).saturating_add(by).clamp(0, self.order.len() as i64) as usize;
        self.order.insert(to, i);
        self.redraw = true;
    }

    fn extension(&mut self, t: &mut Thread, args: &[Expr]) -> Val {
        let vals: Vec<Val> = args.iter().map(|a| self.eval(t, a)).collect();
        let op = vals[0].str();
        let pairs: Vec<(String, Val)> = vals[1..].chunks(2).map(|c| (c[0].str().to_string(), c[1].clone())).collect();
        match self.ext.call(&op, &pairs) {
            Some(v) => v,
            None => { self.missing.insert(op.to_string()); Val::s("") }
        }
    }

    fn eval(&mut self, t: &mut Thread, e: &Expr) -> Val {
        match e {
            Expr::Lit(v) => v.clone(),
            Expr::Var(r) => self.cell(t, *r).clone(),
            Expr::Param(k) => t.calls.last().and_then(|c| c.params.get(*k).cloned()).unwrap_or_default(),
            Expr::List(_) => {
                let l = self.list(t, e);
                let single = l.iter().all(|v| v.str().chars().count() == 1);
                Val::s(l.iter().map(|v| v.str()).collect::<Vec<_>>().join(if single { "" } else { " " }))
            }
            Expr::Op(op, args) => self.report(t, op, args),
        }
    }

    fn report(&mut self, t: &mut Thread, op: &str, args: &[Expr]) -> Val {
        let i = t.inst;
        macro_rules! a { ($k:expr) => { match args.get($k) { Some(e) => self.eval(t, e), None => Val::s("") } } }
        macro_rules! n { ($k:expr) => { a!($k).num() } }
        macro_rules! s { ($k:expr) => { a!($k).str() } }
        use std::cmp::Ordering::*;
        match op {
            "+" => Val::N(n!(0) + n!(1)), "-" => Val::N(n!(0) - n!(1)), "*" => Val::N(n!(0) * n!(1)), "/" => Val::N(n!(0) / n!(1)),
            "%" => { let (a, b) = (n!(0), n!(1)); let mut r = a % b; if r / b < 0. { r += b } Val::N(r) }
            "<" => Val::B(a!(0).cmp(&a!(1)) == Less), ">" => Val::B(a!(0).cmp(&a!(1)) == Greater), "=" => Val::B(a!(0).cmp(&a!(1)) == Equal),
            "&" => Val::B(a!(0).truth() && a!(1).truth()), "|" => Val::B(a!(0).truth() || a!(1).truth()), "not" => Val::B(!a!(0).truth()),
            "randomFrom:to:" => {
                let (a, b) = (a!(0), a!(1));
                let (lo, hi) = (a.num().min(b.num()), a.num().max(b.num()));
                let r = self.rand();
                Val::N(if a.str().contains('.') || b.str().contains('.') { lo + r * (hi - lo) } else { (lo + (r * (hi - lo + 1.)).floor()).min(hi) })
            }
            "concatenate:with:" => Val::s(format!("{}{}", s!(0), s!(1))),
            "letter:of:" => Val::s(letter_of(&s!(1), n!(0))),
            "stringLength:" => Val::N(s!(0).encode_utf16().count() as f64),
            "contains:" => Val::B(s!(0).to_lowercase().contains(&s!(1).to_lowercase())),
            "rounded" => Val::N((n!(0) + 0.5).floor()),
            "computeFunction:of:" => { let f = s!(0); let x = n!(1); Val::N(match &*f {
                "abs" => x.abs(), "floor" => x.floor(), "ceiling" => x.ceil(), "sqrt" => x.sqrt(),
                "sin" => (x.to_radians().sin() * 1e10).round() / 1e10, "cos" => (x.to_radians().cos() * 1e10).round() / 1e10,
                "tan" => { let a = x.rem_euclid(360.); if a == 90. { f64::INFINITY } else if a == 270. { f64::NEG_INFINITY } else { (x.to_radians().tan() * 1e10).round() / 1e10 } }, "asin" => x.asin().to_degrees(), "acos" => x.acos().to_degrees(), "atan" => x.atan().to_degrees(),
                "ln" => x.ln(), "log" => x.log10(), "e ^" => x.exp(), "10 ^" => 10f64.powf(x), _ => 0. }) }
            "xpos" => Val::N(self.insts[i].x), "ypos" => Val::N(self.insts[i].y), "heading" => Val::N(self.insts[i].dir),
            "scale" => Val::N(self.insts[i].size.round()), "volume" => Val::N(self.insts[i].volume), "tempo" => Val::N(self.tempo),
            "costumeIndex" => Val::N(self.insts[i].costume as f64 + 1.),
            "backgroundIndex" => Val::N(self.insts[0].costume as f64 + 1.),
            "sceneName" | "costumeInfo" | "backdropInfo" => {
                let k = if op == "costumeInfo" { i } else { 0 };
                let c = self.insts[k].costume;
                if op != "sceneName" && &*s!(0) == "number" { Val::N(c as f64 + 1.) }
                else { Val::s(self.targets[self.insts[k].target].costumes.get(c).map(|c| c.name.as_str()).unwrap_or("")) }
            }
            "mouseX" => Val::N(self.input.mouse.0.round()), "mouseY" => Val::N(self.input.mouse.1.round()),
            "mousePressed" => Val::B(self.input.mouse_down),
            "keyPressed:" => { let k = a!(0); let k = key_name(&k); Val::B(if k == "any" { !self.input.keys.is_empty() } else { self.input.keys.contains(&k) }) }
            "timer" => Val::N(self.now - self.timer0),
            "answer" => Val::s(&self.answer),
            "soundLevel" => Val::N(-1.),
            "getUserName" => Val::s(""),
            "timestamp" => Val::N(unix() / 86400. - 10957.),
            "timeAndDate" => { let p = local_parts(); Val::N(match &*s!(0).to_lowercase() {
                "year" => p[0], "month" => p[1], "date" => p[2], "hour" => p[3], "minute" => p[4], "second" => p[5],
                "day of week" | "dayofweek" => p[6], _ => 0. }) }
            "touching:" => { let name = s!(0); Val::B(stage::touching(self, i, &name)) }
            "touchingColor:" => { let c = stage::color(&a!(0)); Val::B(stage::touching_color(self, i, c, None)) }
            "color:sees:" => { let mine = stage::color(&a!(0)); let c = stage::color(&a!(1)); Val::B(stage::touching_color(self, i, c, Some(mine))) }
            "distanceTo:" => { let to = s!(0); match self.mouse_or_sprite(&to) { Some((x, y)) => Val::N((x - self.insts[i].x).hypot(y - self.insts[i].y)), None => Val::N(10000.) } }
            "getAttribute:of:" => {
                let p = s!(0); let o = s!(1);
                let Some(k) = self.original(&o) else { return Val::N(0.) };
                let s = &self.insts[k];
                match &*p { "x position" => Val::N(s.x), "y position" => Val::N(s.y), "direction" => Val::N(s.dir), "size" => Val::N(s.size.round()),
                    "costume #" | "backdrop #" | "background #" => Val::N(s.costume as f64 + 1.), "volume" => Val::N(s.volume),
                    "costume name" | "backdrop name" => Val::s(self.targets[s.target].costumes.get(s.costume).map(|c| c.name.as_str()).unwrap_or("")),
                    name => s.vars.iter().find(|v| v.0 == name).map(|v| v.1.clone()).unwrap_or_default() }
            }
            "getLine:ofList:" => { let v = a!(0); let len = self.list(t, &args[1]).len(); match self.index(&v, len) { Some(k) => self.list(t, &args[1])[k].clone(), None => Val::s("") } }
            "lineCountOfList:" => Val::N(self.list(t, &args[0]).len() as f64),
            "list:contains:" => { let v = a!(1); Val::B(self.list(t, &args[0]).iter().any(|x| x.cmp(&v) == Equal)) }
            "itemNum" => { let v = a!(0); Val::N(self.list(t, &args[1]).iter().position(|x| x.cmp(&v) == Equal).map_or(0., |p| p as f64 + 1.)) }
            "__ext" => self.extension(t, args),
            _ => { self.missing.insert(op.into()); Val::B(false) }
        }
    }
}

fn unix() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.) }

/// "letter of" counts UTF-16 code units in Scratch, so an emoji has length 2.
/// A lone surrogate half cannot be a Rust String; return the whole character
/// for the first half and "" for the second.
fn letter_of(s: &str, k: f64) -> String {
    if k < 1. { return String::new(); }
    let units: Vec<u16> = s.encode_utf16().collect();
    match units.get(k as usize - 1) {
        Some(&u) if (0xD800..0xDC00).contains(&u) => units.get(k as usize)
            .and_then(|&v| char::decode_utf16([u, v]).next()).and_then(Result::ok)
            .map(String::from).unwrap_or_default(),
        Some(&u) => char::decode_utf16([u]).next().and_then(Result::ok).map(String::from).unwrap_or_default(),
        None => String::new(),
    }
}

/// Local calendar parts [year, month, date, hour, minute, second, day of week
/// with Sunday = 1] for the "current ..." block, which Scratch evaluates in
/// local time. std has no local-time API, so this calls the C library's
/// localtime, which every platform's C library provides.
fn local_parts() -> [f64; 7] {
    #[repr(C)]
    struct Tm { sec: i32, min: i32, hour: i32, mday: i32, mon: i32, year: i32, wday: i32, yday: i32, isdst: i32, gmtoff: i64, zone: *const std::ffi::c_char }
    #[cfg(not(windows))]
    extern "C" { fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm; }
    #[cfg(windows)]
    extern "C" { fn _localtime64_s(result: *mut Tm, timep: *const i64) -> i32; }
    let t = unix() as i64;
    let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
    #[cfg(not(windows))]
    let ok = unsafe { !localtime_r(&t, &mut tm).is_null() };
    #[cfg(windows)]
    let ok = unsafe { _localtime64_s(&mut tm, &t) == 0 };
    if ok {
        [(tm.year + 1900) as f64, (tm.mon + 1) as f64, tm.mday as f64, tm.hour as f64,
         tm.min as f64, tm.sec as f64, (tm.wday + 1) as f64]
    } else {
        [0.; 7]
    }
}

/// Normaliza o argumento de "tecla pressionada" (nome ou código ASCII).
pub fn key_name(v: &Val) -> String {
    if let Val::N(n) = v {
        let c = *n as u32;
        return match c { 32 => "space".into(), 37 => "left arrow".into(), 38 => "up arrow".into(), 39 => "right arrow".into(), 40 => "down arrow".into(), 13 => "enter".into(),
            48..=90 => char::from_u32(c).unwrap_or(' ').to_lowercase().to_string(), _ => v.str().to_string() };
    }
    let s = v.str().to_lowercase();
    if s == " " { "space".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Clip;

    fn cmd(op: &str, arg: &str) -> Ins {
        Ins::Cmd(op.into(), Box::new([Expr::Lit(Val::s(arg))]))
    }

    fn inst(target: usize) -> Inst {
        Inst { target, x: 0., y: 0., dir: 90., size: 100., visible: true, costume: 0, style: 0,
            fx: [0.; 7], vars: vec![], lists: vec![], say: None, pen: Default::default(),
            volume: 100., instrument: 1, pitch: 0., pan: 0., alive: true, clone: false }
    }

    /// One sprite with two sounds and two menu scripts: the first plays the
    /// old track until done, the second stops other scripts and plays the
    /// new track, with no stop-all-sounds block.
    fn menu_world(first_op: &str) -> World {
        let clips = vec![Clip::mono(22050, vec![0; 22050]), Clip::mono(22050, vec![0; 22050])];
        let mut w = World::new(Audio::silent(clips), Ext::new(&[]));
        w.targets.push(Target { name: "Stage".into(), costumes: vec![], sounds: vec![], procs: HashMap::new() });
        w.targets.push(Target { name: "Menu".into(), costumes: vec![],
            sounds: vec![("old".into(), 0), ("new".into(), 1)], procs: HashMap::new() });
        w.insts.push(inst(0));
        w.insts.push(inst(1));
        w.order = vec![1];
        w.hats.push(Hat { kind: "whenIReceive".into(), arg: "menu-a".into(), target: 1,
            code: vec![cmd(first_op, "old")].into() });
        w.hats.push(Hat { kind: "whenIReceive".into(), arg: "menu-b".into(), target: 1,
            code: vec![cmd("stopScripts", "other scripts in sprite"), cmd("doPlaySoundAndWait", "new")].into() });
        w
    }

    fn waiting_sound(w: &World) -> u64 {
        w.threads.iter().find_map(|t| if let Wait::Sound(id) = t.wait { Some(id) } else { None })
            .expect("a script is waiting on a sound")
    }

    #[test]
    fn stop_other_scripts_stops_the_track_the_stopped_script_was_waiting_on() {
        let mut w = menu_world("doPlaySoundAndWait");
        w.start("whenIReceive", Some("menu-a"), None, true);
        w.tick(&|| 0.);
        let old = waiting_sound(&w);
        assert!(w.audio.playing(old));
        // Menu transition: stop other scripts, then play the new track.
        w.start("whenIReceive", Some("menu-b"), None, true);
        w.tick(&|| 0.);
        assert!(!w.audio.playing(old), "old menu music must stop, as in Scratch");
        let new = waiting_sound(&w);
        assert_ne!(new, old);
        assert!(w.audio.playing(new));
    }

    #[test]
    fn stop_other_scripts_leaves_a_non_waiting_sound_playing() {
        // Scratch only ties a sound to a script for play-until-done; a sound
        // started with the plain play block is not stopped with the script.
        let mut w = menu_world("playSound:");
        w.start("whenIReceive", Some("menu-a"), None, true);
        w.tick(&|| 0.);
        w.start("whenIReceive", Some("menu-b"), None, true);
        w.tick(&|| 0.);
        let new = waiting_sound(&w);
        assert!(w.audio.playing(1), "non-waiting sound keeps playing, as in Scratch");
        assert!(w.audio.playing(new));
    }
}
