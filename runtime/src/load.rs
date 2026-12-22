//! Leitura do projeto e decodificação paralela dos assets (fora da thread da janela).
use crate::{audio::Clip, sb2, sb3};
use resvg::{tiny_skia, usvg};
use serde_json::Value as J;
use std::{collections::HashMap, io::{Cursor, Read}, sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex}};

include!(concat!(env!("OUT_DIR"), "/embed.rs"));

pub struct Bitmap { pub rgba: Vec<u8>, pub w: usize, pub h: usize, pub cx: f64, pub cy: f64, pub res: f64, pub smooth: bool, pub vector: Option<(usvg::Tree, f32, f32)> }
pub struct Loaded { pub sb3: bool, pub project: J, pub bitmaps: Vec<Vec<(String, Bitmap)>>, pub sounds: Vec<Vec<(String, usize)>>, pub clips: Vec<Clip> }

/// Sprites do projeto, palco primeiro.
pub fn targets(p: &J) -> Vec<&J> {
    std::iter::once(p).chain(p["children"].as_array().into_iter().flatten().filter(|c| c.get("objName").is_some())).collect()
}

fn fonts(system: bool) -> (Arc<usvg::fontdb::Database>, Vec<(String, String)>) {
    let mut db = usvg::fontdb::Database::new();
    let mut alias = vec![];
    for (file, data) in FONTS {
        let ids = db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(data.to_vec())));
        let Some(family) = ids.first().and_then(|id| db.face(*id)).map(|f| f.families[0].0.clone()) else { continue };
        // nomes usados pelos editores de Scratch 2, Scratch 3 e PenguinMod
        for (key, name) in [("Donegal", "Donegal"), ("Gloria", "Gloria"), ("Helvetica", "Helvetica"), ("Marker", "Marker"), ("Mystery", "Mystery"), ("_Scratch", "Scratch"),
            ("Noto Sans", "Sans Serif"), ("Source Serif", "Serif"), ("Handlee", "Handwriting"), ("Griffy", "Curly"), ("Grand9K", "Pixel")] {
            if file.contains(key) { alias.push((name.to_string(), family.clone())); }
        }
        alias.push((file.to_string(), family));
    }
    // fontes do sistema só quando o texto precisa de caracteres que o pacote não tem (CJK, emoji)
    if system || FONTS.is_empty() { db.load_system_fonts(); }
    (Arc::new(db), alias)
}

/// O Scratch 2 (Flash) desenha diferente do padrão SVG; reproduz SVGImportPath/SVGPath.
fn flash_fixes(text: &mut String) {
    // ignora o viewBox: o centro da fantasia está nas coordenadas do desenho
    if let Some(a) = text.find(" viewBox=\"") {
        if let Some(n) = text[a + 10..].find('"') { text.replace_range(a..a + 11 + n, ""); }
    }
    // em linearGradient, x2 ausente vale 0 (no padrão SVG vale 100%)
    let mut at = 0;
    while let Some(p) = text[at..].find("<linearGradient") {
        let start = at + p;
        let end = text[start..].find('>').map_or(text.len(), |e| start + e);
        if !text[start..end].contains(" x2=") { text.insert_str(start + 15, " x2=\"0\""); }
        at = start + 15;
    }
}

fn svg(data: &[u8], cx: f64, cy: f64, opt: &usvg::Options, alias: &[(String, String)], sb3: bool) -> Option<Bitmap> {
    let mut text = String::from_utf8_lossy(data).into_owned();
    if text.contains("font-family") {
        for (from, to) in alias {
            for q in [format!("font-family=\"{from}\""), format!("font-family=\"'{from}'\"")] { text = text.replace(&q, &format!("font-family=\"{to}\"")); }
        }
    }
    if !sb3 { flash_fixes(&mut text); }
    let tree = usvg::Tree::from_str(&text, opt).ok()?;
    // inclui desenhos que passam da área declarada (comum em SVG do Scratch 2)
    let (size, b) = (tree.size(), tree.root().abs_stroke_bounding_box());
    let (x0, y0) = (b.x().min(0.).floor(), b.y().min(0.).floor());
    let (w, h) = (b.right().max(size.width()).ceil() - x0, b.bottom().max(size.height()).ceil() - y0);
    // em 1x só para colisão; a textura nítida é gerada quando a fantasia aparece
    let res = 1f32.min(2048. / w.max(h).max(1.));
    let (pw, ph) = (((w * res).ceil() as u32).max(1), ((h * res).ceil() as u32).max(1));
    let mut map = tiny_skia::Pixmap::new(pw, ph)?;
    resvg::render(&tree, tiny_skia::Transform::from_translate(-x0, -y0).post_scale(res, res), &mut map.as_mut());
    let rgba = map.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    Some(Bitmap { rgba, w: pw as usize, h: ph as usize, cx: (cx - x0 as f64) * res as f64, cy: (cy - y0 as f64) * res as f64, res: res as f64, smooth: true, vector: Some((tree, x0, y0)) })
}

fn raster(data: &[u8], cx: f64, cy: f64, res: f64) -> Option<Bitmap> {
    let img = macroquad::prelude::Image::from_file_with_format(data, None).ok()?;
    Some(Bitmap { w: img.width as usize, h: img.height as usize, rgba: img.bytes, cx, cy, res, smooth: false, vector: None })
}

fn parallel<T: Sync, R: Send>(items: &[T], done: &AtomicUsize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new((0..items.len()).map(|_| None).collect::<Vec<Option<R>>>());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                let r = f(item);
                out.lock().unwrap()[i] = Some(r);
                done.fetch_add(1, Ordering::Relaxed);
            });
        }
    });
    out.into_inner().unwrap().into_iter().flatten().collect()
}

pub fn load(data: &[u8], done: &AtomicUsize, total: &AtomicUsize) -> Result<Loaded, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    let mut files = HashMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let mut v = vec![];
        f.read_to_end(&mut v).map_err(|e| e.to_string())?;
        files.insert(f.name().to_string(), v);
    }
    let raw: J = serde_json::from_slice(files.get("project.json").ok_or("sem project.json")?).map_err(|e| e.to_string())?;
    let sb3 = raw.get("targets").is_some();
    let project = if sb3 { sb3::convert(&raw) } else { raw };
    let get = |names: [String; 2]| names.iter().find_map(|n| files.get(n)).map(Vec::as_slice).unwrap_or_default();

    let list = targets(&project);
    let costumes: Vec<(usize, &J)> = list.iter().enumerate().flat_map(|(t, o)| o["costumes"].as_array().into_iter().flatten().map(move |c| (t, c))).collect();
    let sounds: Vec<(usize, &J)> = list.iter().enumerate().flat_map(|(t, o)| o["sounds"].as_array().into_iter().flatten().map(move |c| (t, c))).collect();
    total.store(costumes.len() + sounds.len(), Ordering::Relaxed);
    let wide = files.iter().any(|(n, d)| n.ends_with(".svg") && String::from_utf8_lossy(d).split("<text").skip(1).any(|t| t.split("</text>").next().unwrap_or("").chars().any(|c| c >= '\u{2E80}')));
    let (db, alias) = fonts(wide);
    let mut opt = usvg::Options { fontdb: db, ..Default::default() };
    if let Some(a) = alias.first() { opt.font_family = a.1.clone(); }
    let decoded = parallel(&costumes, done, |(_, c)| {
        let data = get(sb2::asset_names(c, "baseLayerMD5", "baseLayerID"));
        let (cx, cy) = (c["rotationCenterX"].as_f64().unwrap_or(0.), c["rotationCenterY"].as_f64().unwrap_or(0.));
        let res = c["bitmapResolution"].as_f64().unwrap_or(1.).max(1.);
        let mut bmp = if data.starts_with(b"\x89PNG") || data.starts_with(&[0xFF, 0xD8]) { raster(data, cx, cy, res) } else { svg(data, cx, cy, &opt, &alias, sb3) };
        // camada de texto separada do Scratch 2
        if let (Some(b), Some(_)) = (bmp.as_mut(), c["textLayerMD5"].as_str()) {
            if let Some(top) = raster(get(sb2::asset_names(c, "textLayerMD5", "textLayerID")), 0., 0., 1.) {
                if (top.w, top.h) == (b.w, b.h) {
                    for (d, s) in b.rgba.chunks_exact_mut(4).zip(top.rgba.chunks_exact(4)) {
                        let a = s[3] as u32;
                        for k in 0..3 { d[k] = ((s[k] as u32 * a + d[k] as u32 * (255 - a)) / 255) as u8; }
                        d[3] = (a + d[3] as u32 * (255 - a) / 255) as u8;
                    }
                }
            }
        }
        bmp.unwrap_or(Bitmap { rgba: vec![0; 4], w: 1, h: 1, cx: 0., cy: 0., res: 1., smooth: false, vector: None })
    });
    let clips = parallel(&sounds, done, |(_, s)| Clip::decode(get(sb2::asset_names(s, "md5", "soundID")).to_vec()));

    let mut bitmaps: Vec<Vec<_>> = list.iter().map(|_| vec![]).collect();
    for ((t, c), b) in costumes.iter().zip(decoded) { bitmaps[*t].push((c["costumeName"].as_str().unwrap_or("").to_string(), b)); }
    let mut refs: Vec<Vec<_>> = list.iter().map(|_| vec![]).collect();
    for (k, (t, s)) in sounds.iter().enumerate() { refs[*t].push((s["soundName"].as_str().unwrap_or("").to_string(), k)); }
    Ok(Loaded { sb3, project, bitmaps, sounds: refs, clips })
}
