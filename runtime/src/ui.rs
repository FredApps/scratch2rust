//! Monitores, balões e pergunta, no estilo do editor de origem:
//! SB2 segue watchers/Watcher.as (scratch-flash); SB3/PMP segue monitor.css (scratch-gui).
use crate::{load::FONTS, value::Val, vm::{Monitor, World}};
use macroquad::prelude::*;

pub fn font(sb3: bool) -> Option<Font> {
    let want: &[&str] = if sb3 { &["Noto Sans", "Helvetica"] } else { &["Helvetica"] };
    want.iter().find_map(|w| FONTS.iter().find(|f| f.0.contains(w))).and_then(|f| load_ttf_font_from_bytes(f.1).ok())
}

const fn rgb(c: u32) -> Color { Color::new(((c >> 16) & 255) as f32 / 255., ((c >> 8) & 255) as f32 / 255., (c & 255) as f32 / 255., 1.) }

/// Desenha em unidades do palco (480x360, origem no canto superior esquerdo).
struct Pen<'a> { o: Vec2, z: f32, font: Option<&'a Font>, sb3: bool }
impl Pen<'_> {
    fn params(&self, size: f32, color: Color) -> TextParams<'_> {
        // rasteriza no tamanho final para o texto não borrar
        TextParams { font: self.font, font_size: (size * self.z).round().max(1.) as u16, color, ..Default::default() }
    }
    fn width(&self, s: &str, size: f32) -> f32 { measure_text(s, self.font, (size * self.z).round().max(1.) as u16, 1.).width / self.z }
    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) {
        let p = self.o + vec2(x, y) * self.z;
        draw_text_ex(s, p.x, p.y, self.params(size, color));
        if bold { draw_text_ex(s, p.x + 0.35 * self.z, p.y, self.params(size, color)); }
    }
    fn fill(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
        let (p, z) = (self.o + vec2(x, y) * self.z, self.z);
        let (w, h, r) = (w * z, h * z, (r * z).min(w * z / 2.).min(h * z / 2.));
        let corners = [(w - r, r, -90.), (w - r, h - r, 0.), (r, h - r, 90.), (r, r, 180.)];
        let pts: Vec<Vec2> = corners.iter().flat_map(|&(cx, cy, a0)| (0..=6).map(move |i| { let a = f32::to_radians(a0 + i as f32 * 15.); p + vec2(cx + r * a.cos(), cy + r * a.sin()) })).collect();
        let c = p + vec2(w, h) / 2.;
        for i in 0..pts.len() { draw_triangle(c, pts[i], pts[(i + 1) % pts.len()], color); }
    }
    /// Retângulo com borda de 1 unidade.
    fn frame(&self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color, border: Color) {
        self.fill(x, y, w, h, r, border);
        self.fill(x + 1., y + 1., w - 2., h - 2., (r - 1.).max(0.), fill);
    }
    /// Caixa do valor; no SB2 tem borda branca e relevo interno.
    fn readout(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        if self.sb3 { return self.fill(x, y, w, h, 4., color); }
        self.fill(x, y, w, h, 4., WHITE);
        let shade = Color::new(color.r * 0.6, color.g * 0.6, color.b * 0.6, 1.);
        self.fill(x + 1., y + 1., w - 2., h - 2., 3., shade);
        self.fill(x + 2., y + 2., w - 3., h - 3., 2., color);
    }
}

fn format(v: &Val) -> String {
    match v { Val::N(n) if n.fract() != 0. => { let s = format!("{n:.6}"); s.trim_end_matches('0').trim_end_matches('.').into() } v => v.str().to_string() }
}

const INK: Color = rgb(0x575E75);

/// Retorna a trilha do controle deslizante (x, y, largura), se houver.
fn variable(p: &Pen, w: &World, m: &Monitor) -> Option<(f32, f32, f32)> {
    let raw = &w.insts.get(m.inst)?.vars.get(m.idx)?.1;
    let value = format(raw);
    let orange = rgb(if p.sb3 { 0xFF8C1A } else { 0xEE7D16 });
    let (x, y) = (m.x, m.y);
    if m.mode == 2 {
        let (min_w, h, size) = if p.sb3 { (48., 22., 16.) } else { (48., 20., 15.) };
        let bw = (p.width(&value, size) + 12.).max(min_w);
        p.readout(x, y, bw, h, orange);
        p.text(&value, x + (bw - p.width(&value, size)) / 2., y + h / 2. + size * 0.36, size, WHITE, true);
        return None;
    }
    let slider = m.mode == 3;
    let (label_size, value_size) = if p.sb3 { (12., 12.) } else { (11., 10.) };
    let lw = p.width(&m.label, label_size);
    let vw = (p.width(&value, value_size) + if p.sb3 { 10. } else { 5. }).max(40.);
    let (bw, base_h) = if p.sb3 { (lw + vw + 26., 24.) } else { (lw + vw + 20., 21.) };
    let bh = base_h + if slider { if p.sb3 { 14. } else { 10. } } else { 0. };
    if p.sb3 {
        p.frame(x, y, bw, bh, 4., rgb(0xE5F0FF), rgb(0xC3CCD9));
        p.text(&m.label, x + 9., y + 16., label_size, INK, true);
        p.readout(x + lw + 17., y + 5., vw, 15., orange);
    } else {
        p.frame(x, y, bw, bh, 4., rgb(0xC1C4C7), rgb(0x949191));
        p.text(&m.label, x + 6., y + 14., label_size, BLACK, true);
        p.readout(x + lw + 13., y + 3., vw, 14., orange);
    }
    let vx = x + lw + if p.sb3 { 17. } else { 13. };
    p.text(&value, vx + (vw - p.width(&value, value_size)) / 2., y + if p.sb3 { 16.5 } else { 14. }, value_size, WHITE, true);
    if !slider { return None; }
    let (tx, ty, tw) = (x + 6., y + base_h + 1., bw - 12.);
    let k = ((raw.num() - m.min) / (m.max - m.min).max(1e-9)).clamp(0., 1.) as f32;
    p.fill(tx, ty + 1., tw, 5., 2.5, rgb(if p.sb3 { 0xC3CCD9 } else { 0x808080 }));
    p.fill(tx + k * (tw - 10.), ty - 2., 10., 10., 5., if p.sb3 { rgb(0x855CD6) } else { WHITE });
    Some((tx, ty, tw))
}

fn list(p: &Pen, w: &World, m: &Monitor) {
    let Some(items) = w.insts.get(m.inst).and_then(|s| s.lists.get(m.idx)).map(|l| &l.1) else { return };
    let (bw, bh) = (if m.w > 0. { m.w } else { 102. }, if m.h > 0. { m.h } else { 202. });
    let (x, y) = (m.x, m.y);
    let orange = rgb(if p.sb3 { 0xFF661A } else { 0xCC5B22 });
    let (bg, border, ink) = if p.sb3 { (rgb(0xE5F0FF), rgb(0xC3CCD9), INK) } else { (rgb(0xC1C4C7), rgb(0x949191), BLACK) };
    p.frame(x, y, bw, bh, 4., bg, border);
    if p.sb3 { p.fill(x + 1., y + 1., bw - 2., 19., 3., WHITE); p.fill(x + 1., y + bh - 18., bw - 2., 17., 3., WHITE); }
    let center = |s: &str, at: f32, size: f32| p.text(s, x + (bw - p.width(s, size)) / 2., at, size, ink, true);
    center(&m.label, y + 14., 11.);
    let row = 22.;
    let shown = ((bh - 40.) / row).max(0.) as usize;
    for (n, item) in items.iter().take(shown).enumerate() {
        let iy = y + 22. + n as f32 * row;
        let index = (n + 1).to_string();
        p.text(&index, x + 4., iy + 14., 10., ink, true);
        let ix = x + 10. + p.width(&index, 10.);
        let iw = x + bw - 5. - ix;
        p.readout(ix, iy, iw, 20., orange);
        // Cap before measuring: popping one character at a time and
        // re-measuring the whole string is O(n^2) per row per frame, so a
        // long list item (e.g. a save code) froze the window. The cap is
        // sized from the row width so wide monitors still fill.
        let mut s: String = format(item).chars().take(((iw / 2.) as usize).max(64)).collect();
        while !s.is_empty() && p.width(&s, 11.) > iw - 8. { s.pop(); }
        p.text(&s, ix + 4., iy + 14., 11., WHITE, !p.sb3);
    }
    if items.is_empty() { center(if p.sb3 { "(empty)" } else { "(vazio)" }, y + 36., 10.); }
    center(&format!("length: {}", items.len()), y + bh - 6., 10.);
}

/// Arrastar o controle deslizante altera a variável.
pub fn sliders(w: &mut World, o: Vec2, z: f32, font: Option<&Font>) {
    if !is_mouse_button_down(MouseButton::Left) { return; }
    let (mx, my) = mouse_position();
    let (sx, sy) = ((mx - o.x) / z, (my - o.y) / z);
    for k in 0..w.monitors.len() {
        let m = &w.monitors[k];
        if !m.visible || m.list || m.mode != 3 { continue; }
        // Same geometry as variable() draws, measured with the same font:
        // previously the hit test assumed a fixed width and no font, so the
        // cursor-to-value mapping disagreed with the drawn track.
        let pen = Pen { o, z, font, sb3: w.sb3 };
        let (label_size, value_size) = if w.sb3 { (12., 12.) } else { (11., 10.) };
        let Some(raw) = w.insts.get(m.inst).and_then(|s| s.vars.get(m.idx)).map(|v| &v.1) else { continue };
        let lw = pen.width(&m.label, label_size);
        let vw = (pen.width(&format(raw), value_size) + if w.sb3 { 10. } else { 5. }).max(40.);
        let bw = if w.sb3 { lw + vw + 26. } else { lw + vw + 20. };
        let (tx, ty, tw) = (m.x + 6., m.y + if w.sb3 { 25. } else { 22. }, bw - 12.);
        if sx < tx - 5. || sx > tx + tw + 5. || (sy - ty - 3.).abs() > 7. { continue; }
        let t = (((sx - tx - 5.) / (tw - 10.)).clamp(0., 1.)) as f64;
        let mut v = m.min + t * (m.max - m.min);
        if m.min.fract() == 0. && m.max.fract() == 0. { v = v.round() }
        let (inst, idx) = (m.inst, m.idx);
        if let Some(slot) = w.insts.get_mut(inst).and_then(|s| s.vars.get_mut(idx)) { slot.1 = Val::N(v); }
    }
}

pub fn overlay(w: &World, o: Vec2, z: f32, font: Option<&Font>) {
    let p = Pen { o, z, font, sb3: w.sb3 };
    for s in w.order.iter().map(|&i| &w.insts[i]).filter(|s| s.visible) {
        let Some((say, think, _)) = &s.say else { continue };
        let mut lines = vec![String::new()];
        for word in say.split(' ') {
            let last = lines.last_mut().unwrap();
            if !last.is_empty() && p.width(&format!("{last} {word}"), 14.) > 170. { lines.push(word.into()) } else { if !last.is_empty() { last.push(' ') } last.push_str(word) }
        }
        let bw = lines.iter().map(|l| p.width(l, 14.)).fold(36., f32::max) + 20.;
        let bh = lines.len() as f32 * 17. + 14.;
        let x = (250. + s.x as f32).min(480. - bw).max(0.);
        let y = (180. - s.y as f32 - bh - 30.).min(360. - bh).max(0.);
        let border = rgb(if p.sb3 { 0xCCCCCC } else { 0x9B9B9B });
        let r = if p.sb3 { 14. } else { 9. };
        p.fill(x - 2., y - 2., bw + 4., bh + 4., r + 2., border);
        if *think { p.fill(x + 8., y + bh + 4., 8., 8., 4., border); p.fill(x + 3., y + bh + 13., 5., 5., 2.5, border); }
        else { let q = |a: f32, b: f32| o + vec2(a, b) * z; draw_triangle(q(x + 10., y + bh), q(x + 28., y + bh), q(x + 8., y + bh + 14.), border); }
        p.fill(x, y, bw, bh, r, WHITE);
        for (n, l) in lines.iter().enumerate() { p.text(l, x + 10., y + 19. + n as f32 * 17., 14., if p.sb3 { INK } else { BLACK }, !p.sb3); }
    }
    for m in w.monitors.iter().filter(|m| m.visible) {
        if m.list { list(&p, w, m) } else { variable(&p, w, m); }
    }
    if let Some((_, q)) = &w.asking {
        p.frame(10., 300., 460., 52., 6., WHITE, rgb(if p.sb3 { 0x855CD6 } else { 0x4AB0CE }));
        p.text(q, 18., 318., 13., BLACK, true);
        p.text(&std::format!("{}_", w.typed), 18., 342., 13., INK, false);
    }
}
