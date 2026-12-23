//! Geometria, colisão por pixel, caneta e desenho do palco.
use crate::{value::Val, vm::World};
use macroquad::prelude::*;
use resvg::{tiny_skia, usvg};
use std::{cell::OnceCell, sync::Arc};

pub struct Costume { pub name: String, pub rgba: Arc<[u8]>, pub w: usize, pub h: usize, pub cx: f64, pub cy: f64, pub res: f64, pub smooth: bool, pub opaque: [usize; 4], vector: Option<Arc<(usvg::Tree, f32, f32)>>, tex: OnceCell<Texture2D> }
impl Costume {
    pub fn new(name: String, rgba: Arc<[u8]>, w: usize, h: usize, cx: f64, cy: f64, res: f64, smooth: bool, vector: Option<Arc<(usvg::Tree, f32, f32)>>) -> Self {
        let mut o = [w, h, 0, 0];
        for (i, p) in rgba.chunks_exact(4).enumerate() {
            if p[3] > 0 { let (x, y) = (i % w, i / w); o = [o[0].min(x), o[1].min(y), o[2].max(x + 1), o[3].max(y + 1)]; }
        }
        Costume { name, rgba, w, h, cx, cy, res, smooth, opaque: o, vector, tex: OnceCell::new() }
    }
    /// Envia à GPU só na primeira vez que a fantasia aparece.
    pub fn texture(&self) -> &Texture2D {
        self.tex.get_or_init(|| {
            let t = self.sharp().unwrap_or_else(|| Texture2D::from_rgba8(self.w as u16, self.h as u16, &self.rgba));
            t.set_filter(if self.smooth { FilterMode::Linear } else { FilterMode::Nearest });
            t
        })
    }
    /// SVG em até 3x (nítido em tela cheia), limitado a 2048 px.
    fn sharp(&self) -> Option<Texture2D> {
        let (tree, x0, y0) = &**self.vector.as_ref()?;
        let up = 3f32.min(2048. / self.w.max(self.h) as f32).max(1.);
        let mut map = tiny_skia::Pixmap::new((self.w as f32 * up) as u32, (self.h as f32 * up) as u32)?;
        let k = self.res as f32 * up;
        resvg::render(tree, tiny_skia::Transform::from_translate(-*x0, -*y0).post_scale(k, k), &mut map.as_mut());
        let px: Vec<u8> = map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
        Some(Texture2D::from_rgba8(map.width() as u16, map.height() as u16, &px))
    }
}

struct Xf<'a> { c: &'a Costume, x: f64, y: f64, k: f64, sin: f64, cos: f64, flip: f64, ghost: f64 }
fn xf(w: &World, i: usize) -> Option<Xf<'_>> {
    let s = &w.insts[i];
    let c = w.targets[s.target].costumes.get(s.costume)?;
    let a = if s.style == 0 && i != 0 { (s.dir - 90.).to_radians() } else { 0. };
    Some(Xf { c, x: s.x, y: s.y, k: s.size / 100. / c.res, sin: a.sin(), cos: a.cos(), flip: if s.style == 1 && s.dir < 0. { -1. } else { 1. }, ghost: s.fx[6] })
}
impl Xf<'_> {
    fn sample(&self, x: f64, y: f64) -> Option<[u8; 4]> {
        let (sx, sy) = (x - self.x, self.y - y);
        let lx = (sx * self.cos + sy * self.sin) / self.k * self.flip;
        let ly = (-sx * self.sin + sy * self.cos) / self.k;
        let (px, py) = ((self.c.cx + lx).floor(), (self.c.cy + ly).floor());
        if px < 0. || py < 0. || px >= self.c.w as f64 || py >= self.c.h as f64 { return None; }
        let o = (py as usize * self.c.w + px as usize) * 4;
        let p: [u8; 4] = self.c.rgba[o..o + 4].try_into().unwrap();
        (p[3] > 0).then_some(p)
    }
    fn bounds(&self) -> (f64, f64, f64, f64) {
        let o = self.c.opaque;
        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (px, py) in [(o[0], o[1]), (o[2], o[1]), (o[0], o[3]), (o[2], o[3])] {
            let lx = (px as f64 - self.c.cx) * self.k * self.flip;
            let ly = (py as f64 - self.c.cy) * self.k;
            let x = self.x + lx * self.cos - ly * self.sin;
            let y = self.y - (lx * self.sin + ly * self.cos);
            b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
        b
    }
}
pub fn bounds(w: &World, i: usize) -> Option<(f64, f64, f64, f64)> { xf(w, i).map(|t| t.bounds()) }
pub fn hit(w: &World, i: usize, x: f64, y: f64) -> bool { xf(w, i).is_some_and(|t| t.sample(x, y).is_some()) }

/// Percorre os pontos do palco (1 unidade) dentro de uma caixa; para quando `f` retorna true.
fn scan(b: (f64, f64, f64, f64), mut f: impl FnMut(f64, f64) -> bool) -> bool {
    let (l, bt, r, t) = (b.0.max(-240.).floor(), b.1.max(-180.).floor(), b.2.min(240.).ceil(), b.3.min(180.).ceil());
    let mut y = bt + 0.5;
    while y < t { let mut x = l + 0.5; while x < r { if f(x, y) { return true; } x += 1. } y += 1. }
    false
}

pub fn touching(w: &World, i: usize, name: &str) -> bool {
    if !w.insts[i].visible && name != "_edge_" { return false; }
    let Some(me) = xf(w, i) else { return false };
    let a = me.bounds();
    match name {
        "_edge_" => a.0 < -240. || a.2 > 240. || a.1 < -180. || a.3 > 180.,
        "_mouse_" => me.sample(w.input.mouse.0, w.input.mouse.1).is_some(),
        _ => w.order.iter().filter(|&&o| o != i && w.insts[o].visible && w.targets[w.insts[o].target].name == name).any(|&o| {
            let Some(other) = xf(w, o) else { return false };
            let b = other.bounds();
            let cross = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
            cross.0 < cross.2 && cross.1 < cross.3 && scan(cross, |x, y| me.sample(x, y).is_some() && other.sample(x, y).is_some())
        }),
    }
}

pub fn color(v: &Val) -> [u8; 3] {
    let s = v.str();
    let n = match s.strip_prefix('#') { Some(h) => u32::from_str_radix(h, 16).unwrap_or(0), None => v.num() as i64 as u32 };
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}
fn same(a: &[u8], b: [u8; 3]) -> bool { a[0] & 0xF8 == b[0] & 0xF8 && a[1] & 0xF8 == b[1] & 0xF8 && a[2] & 0xF0 == b[2] & 0xF0 }

pub fn touching_color(w: &World, i: usize, target: [u8; 3], mine: Option<[u8; 3]>) -> bool {
    let Some(me) = xf(w, i) else { return false };
    // de cima para baixo: o primeiro pixel opaco é o que se vê
    // Draw order is backdrop, then pen layer, then sprites: the first opaque
    // pixel from the top is a sprite above the pen trail, then the trail,
    // then the backdrop. Checking the pen first reported trail colours that
    // a sprite was covering.
    let sprites: Vec<Xf> = w.order.iter().rev().filter(|&&o| o != i && w.insts[o].visible).filter_map(|&o| xf(w, o)).filter(|t| t.ghost < 100.).collect();
    let backdrop = xf(w, 0).filter(|t| t.ghost < 100.);
    scan(me.bounds(), |x, y| {
        let Some(p) = me.sample(x, y) else { return false };
        if mine.is_some_and(|m| !same(&p, m)) { return false; }
        if let Some(q) = sprites.iter().find_map(|o| o.sample(x, y).filter(|q| q[3] > 127)) { return same(&q, target); }
        if let Some(q) = w.pen_layer.sample(x, y) { return same(&q, target); }
        let q = backdrop.as_ref().and_then(|o| o.sample(x, y).filter(|q| q[3] > 127)).unwrap_or([255; 4]);
        same(&q, target)
    })
}

#[derive(Clone)]
pub struct Pen { pub down: bool, pub size: f64, hsva: [f64; 4] }
impl Default for Pen { fn default() -> Self { Pen { down: false, size: 1., hsva: [66.66, 100., 100., 0.] } } }
impl Pen {
    pub fn param(&mut self, name: &str, v: f64, change: bool) {
        let k = match name { "color" => 0, "saturation" => 1, "brightness" => 2, "transparency" => 3, _ => return };
        let x = if change { self.hsva[k] + v } else { v };
        self.hsva[k] = if k == 0 { x.rem_euclid(100.) } else { x.clamp(0., 100.) };
    }
    pub fn set_color(&mut self, v: &Val) {
        let [r, g, b] = color(v).map(|c| c as f64 / 255.);
        let max = r.max(g).max(b); let d = max - r.min(g).min(b);
        let h = if d == 0. { 0. } else if max == r { ((g - b) / d).rem_euclid(6.) } else if max == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
        self.hsva = [h / 6. * 100., if max == 0. { 0. } else { d / max * 100. }, max * 100., 0.];
    }
    fn rgba(&self) -> [u8; 4] {
        let [h, s, v, t] = self.hsva.map(|x| x / 100.);
        let f = |n: f64| { let k = (n + h * 6.) % 6.; ((v - v * s * k.min(4. - k).clamp(0., 1.)) * 255.) as u8 };
        [f(5.), f(3.), f(1.), ((1. - t) * 255.) as u8]
    }
}

const PS: f32 = 2.;
pub struct PenLayer { map: Option<tiny_skia::Pixmap>, dirty: bool, tex: Option<Texture2D> }
impl PenLayer {
    pub fn new() -> Self { PenLayer { map: None, dirty: false, tex: None } }
    fn map(&mut self) -> &mut tiny_skia::Pixmap { self.dirty = true; self.map.get_or_insert_with(|| tiny_skia::Pixmap::new(960, 720).unwrap()) }
    pub fn clear(&mut self) { if self.map.is_some() { self.map().fill(tiny_skia::Color::TRANSPARENT) } }
    pub fn line(&mut self, pen: &Pen, a: (f64, f64), b: (f64, f64)) {
        let p = |q: (f64, f64)| ((q.0 as f32 + 240.) * PS, (180. - q.1 as f32) * PS);
        let (a, mut b) = (p(a), p(b));
        if a == b { b.0 += 0.01 }
        let mut path = tiny_skia::PathBuilder::new();
        path.move_to(a.0, a.1); path.line_to(b.0, b.1);
        let Some(path) = path.finish() else { return };
        let c = pen.rgba();
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
        let stroke = tiny_skia::Stroke { width: pen.size as f32 * PS, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
        self.map().stroke_path(&path, &paint, &stroke, Default::default(), None);
    }
    fn sample(&self, x: f64, y: f64) -> Option<[u8; 4]> {
        let p = self.map.as_ref()?.pixel(((x + 240.) * 2.) as u32, ((180. - y) * 2.) as u32)?.demultiply();
        (p.alpha() > 127).then(|| [p.red(), p.green(), p.blue(), p.alpha()])
    }
    fn texture(&mut self) -> Option<&Texture2D> {
        let map = self.map.as_ref()?;
        if self.dirty {
            let px: Vec<u8> = map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
            let img = Image { bytes: px, width: 960, height: 720 };
            match &self.tex { Some(t) => t.update(&img), None => self.tex = Some(Texture2D::from_image(&img)) }
            self.dirty = false;
        }
        self.tex.as_ref()
    }
}

pub fn stamp(w: &mut World, i: usize) {
    let mut layer = std::mem::replace(&mut w.pen_layer, PenLayer::new());
    if let Some(t) = xf(w, i) {
        let b = t.bounds();
        let map = layer.map();
        let alpha = 1. - t.ghost / 100.;
        let (x0, x1) = ((((b.0 + 240.) * 2.).floor().max(0.)) as u32, (((b.2 + 240.) * 2.).ceil().clamp(0., 960.)) as u32);
        let (y0, y1) = ((((180. - b.3) * 2.).floor().max(0.)) as u32, (((180. - b.1) * 2.).ceil().clamp(0., 720.)) as u32);
        for y in y0..y1 { for x in x0..x1 {
            if let Some(p) = t.sample(x as f64 / 2. - 240. + 0.25, 180. - y as f64 / 2. - 0.25) {
                let a = p[3] as f64 / 255. * alpha;
                let dst = &mut map.data_mut()[((y * 960 + x) * 4) as usize..][..4];
                for c in 0..4 { let src = if c == 3 { 255. * a } else { p[c] as f64 * a }; dst[c] = (src + dst[c] as f64 * (1. - a)) as u8; }
            }
        } }
    }
    w.pen_layer = layer;
}

const VERT: &str = "#version 100
attribute vec3 position; attribute vec2 texcoord; attribute vec4 color0;
varying lowp vec2 uv; varying lowp vec4 tint; uniform mat4 Model; uniform mat4 Projection;
void main() { gl_Position = Projection * Model * vec4(position, 1); uv = texcoord; tint = color0 / 255.0; }";
const FRAG: &str = "#version 100
precision mediump float; varying lowp vec2 uv; uniform sampler2D Texture;
uniform float color; uniform float fisheye; uniform float whirl; uniform float pixelate; uniform float mosaic; uniform float brightness; uniform float ghost; uniform vec2 size;
void main() {
  vec2 p = uv;
  float m = clamp(floor(abs(mosaic + 10.0) / 10.0 + 0.5), 1.0, 512.0);
  if (m > 1.0) p = fract(p * m);
  float px = abs(pixelate) / 10.0;
  if (px > 0.0) p = (floor(p * size / px) + 0.5) * px / size;
  vec2 v = p - 0.5;
  float r = length(v) * 2.0;
  if (whirl != 0.0 && r < 1.0) { float a = -radians(whirl) * (1.0 - r) * (1.0 - r); v = mat2(cos(a), sin(a), -sin(a), cos(a)) * v; }
  r = length(v) * 2.0;
  if (fisheye != 0.0 && r < 1.0 && r > 0.0) v *= pow(r, max(0.0, (fisheye + 100.0) / 100.0)) / r;
  vec4 c = texture2D(Texture, v + 0.5);
  if (color != 0.0) {
    float hi = max(c.r, max(c.g, c.b)); float lo = min(c.r, min(c.g, c.b)); float d = hi - lo;
    float h = 0.0;
    if (d > 0.0) { if (hi == c.r) h = mod((c.g - c.b) / d, 6.0); else if (hi == c.g) h = (c.b - c.r) / d + 2.0; else h = (c.r - c.g) / d + 4.0; }
    float s = hi > 0.0 ? d / hi : 0.0; float val = max(hi, 0.055); if (hi < 0.055) { h = 0.0; s = 1.0; } else if (s < 0.09) { h = 0.0; s = 0.09; }
    h = mod(h / 6.0 + color / 200.0, 1.0);
    vec3 k = mod(vec3(5.0, 3.0, 1.0) + h * 6.0, 6.0);
    c.rgb = val - val * s * clamp(min(k, 4.0 - k), 0.0, 1.0);
  }
  c.rgb = clamp(c.rgb + brightness / 100.0, 0.0, 1.0);
  c.a *= 1.0 - ghost / 100.0;
  gl_FragColor = c;
}";

pub fn effects_material() -> Option<Material> {
    use macroquad::miniquad::*;
    let mut uniforms: Vec<UniformDesc> = crate::vm::FX.iter().map(|n| UniformDesc::new(n, UniformType::Float1)).collect();
    uniforms.push(UniformDesc::new("size", UniformType::Float2));
    let blend = BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
    load_material(ShaderSource::Glsl { vertex: VERT, fragment: FRAG },
        MaterialParams { uniforms, pipeline_params: PipelineParams { color_blend: Some(blend), ..Default::default() }, ..Default::default() }).ok()
}

/// `o` = canto do palco na janela, `z` = zoom.
pub fn draw(w: &mut World, o: Vec2, z: f32, fx: Option<&Material>) {
    draw_rectangle(o.x, o.y, 480. * z, 360. * z, WHITE);
    for (n, i) in std::iter::once(0).chain(w.order.iter().copied()).enumerate() {
        if n == 1 {
            if let Some(t) = w.pen_layer.texture() {
                draw_texture_ex(t, o.x, o.y, WHITE, DrawTextureParams { dest_size: Some(vec2(480., 360.) * z), ..Default::default() });
            }
        }
        draw_one(w, i, o, z, fx);
    }
    if w.order.is_empty() { if let Some(t) = w.pen_layer.texture() { draw_texture_ex(t, o.x, o.y, WHITE, DrawTextureParams { dest_size: Some(vec2(480., 360.) * z), ..Default::default() }); } }
}
fn draw_one(w: &World, i: usize, o: Vec2, z: f32, fx: Option<&Material>) {
    let s = &w.insts[i];
    if !s.visible && i != 0 { return; }
    let Some(t) = xf(w, i) else { return };
    if s.fx[6] >= 100. { return; }
    let k = t.k as f32 * z;
    let c = vec2(o.x + (240. + t.x as f32) * z, o.y + (180. - t.y as f32) * z);
    let size = vec2(t.c.w as f32, t.c.h as f32) * k;
    let left = if t.flip < 0. { size.x - t.c.cx as f32 * k } else { t.c.cx as f32 * k };
    let material = fx.filter(|_| s.fx.iter().any(|v| *v != 0.));
    if let Some(m) = material {
        for (name, v) in crate::vm::FX.iter().zip(s.fx) { m.set_uniform(name, v as f32); }
        m.set_uniform("size", (t.c.w as f32, t.c.h as f32));
        gl_use_material(m);
    }
    draw_texture_ex(t.c.texture(), c.x - left, c.y - t.c.cy as f32 * k, WHITE, DrawTextureParams {
        dest_size: Some(size), rotation: t.sin.atan2(t.cos) as f32, pivot: Some(c), flip_x: t.flip < 0., ..Default::default() });
    if material.is_some() { gl_use_default_material(); }
}
