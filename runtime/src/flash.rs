//! Ajustes para desenhar SVG do Scratch 2 como o Flash (scratch-flash/svgutils).

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[at..].split('"').next()
}
fn without(tag: &str, name: &str) -> String {
    match (tag.find(&format!(" {name}=\"")), attr(tag, name)) {
        (Some(a), Some(v)) => format!("{}{}", &tag[..a], &tag[a + name.len() + 4 + v.len()..]),
        _ => tag.to_string(),
    }
}
fn with(tag: &str, extra: &str) -> String {
    let cut = if tag.ends_with("/>") { tag.len() - 2 } else { tag.len() - 1 };
    format!("{}{extra}{}", &tag[..cut], &tag[cut..])
}

/// (nome, ascendente, descendente) das fontes embutidas no Flash do Scratch 2.
const FONT_METRICS: [(&str, f64, f64); 6] = [("Donegal", 0.977, 0.263), ("Gloria", 1.405, 0.577), ("Helvetica", 0.914, 0.218),
    ("Marker", 1.109, 0.317), ("Mystery", 0.992, 0.399), ("Scratch", 0.690, 0.197)];

/// Posiciona o texto como o TextField do Flash (SVGElement.renderTextOn). Quando há
/// `transform`, a matriz substitui x/y: o texto começa no topo, com margem de 2 px.
fn text_layout(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("<text") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let parts = rest.find('>').and_then(|open| rest.find("</text>").map(|end| (open, end)));
        // <textPath>, <text/> e texto já dividido em <tspan> ficam como estão
        let Some((open, end)) = parts.filter(|&(open, end)| open < end && rest[5..].starts_with(char::is_whitespace) && !rest[open + 1..end].contains('<')) else {
            out.push_str("<text");
            rest = &rest[5..];
            continue;
        };
        let mut tag = rest[..open + 1].to_string();
        let content = rest[open + 1..end].replace("\r\n", "\n").replace("&#xD;", "").replace("&#13;", "").replace("&#xA;", "\n").replace("&#10;", "\n").replace('\r', "\n");
        rest = &rest[end + 7..];

        let family = attr(&tag, "font-family").map(|f| f.trim_matches('\'').to_string()).unwrap_or_default();
        let known = FONT_METRICS.iter().find(|m| family.contains(m.0));
        let &(name, ascent, descent) = known.unwrap_or(&FONT_METRICS[2]);
        let size = attr(&tag, "font-size").and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(18.);
        for a in ["font-family", "font-size", "font-kerning", "xml:space"] { tag = without(&tag, a); }
        // o TextField não aplica kerning por padrão
        tag = with(&tag, &format!(" font-family=\"{name}\" font-size=\"{size}\" font-kerning=\"none\" xml:space=\"preserve\""));
        let (x, y) = if attr(&tag, "transform").is_some() {
            for a in ["x", "y", "dx", "dy", "text-anchor"] { tag = without(&tag, a); }
            (2., 2. + ascent * size)
        } else {
            let num = |n: &str| attr(&tag, n).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.);
            let at = (num("x") + num("dx"), num("y") + num("dy"));
            for a in ["x", "y", "dx", "dy"] { tag = without(&tag, a); }
            at
        };
        out.push_str(&tag);
        for (n, line) in content.split('\n').enumerate() {
            if line.is_empty() { continue; }
            let line_y = y + n as f64 * (ascent + descent) * size;
            out.push_str(&format!("<tspan x=\"{x}\" y=\"{line_y:.3}\">{line}</tspan>"));
        }
        out.push_str("</text>");
    }
    out.push_str(rest);
    out
}

pub fn fix(svg: &str) -> String {
    let svg: &str = &text_layout(svg);
    let mut out = String::with_capacity(svg.len() + 256);
    let mut rest = svg;
    // cores das paradas do gradiente atual, para o caso "uma cor + transparente"
    let mut stops: Vec<(usize, usize, String, bool)> = vec![];
    while let Some(a) = rest.find('<') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('>') else { rest = &rest[a..]; break };
        let mut tag = rest[a..a + b + 1].to_string();
        rest = &rest[a + b + 1..];
        // o Flash ignora o viewBox: o centro da fantasia está nas coordenadas do desenho
        if tag.starts_with("<svg") { tag = without(&tag, "viewBox"); }
        // x2 ausente vale 0 (no padrão SVG vale 100%)
        if tag.starts_with("<linearGradient") && attr(&tag, "x2").is_none() { tag = with(&tag, " x2=\"0\""); }
        if tag.starts_with("<stop") {
            if let Some(color) = attr(&tag, "stop-color") {
                let clear = attr(&tag, "stop-opacity").and_then(|v| v.parse::<f64>().ok()) == Some(0.);
                stops.push((out.len(), tag.len(), color.to_string(), clear));
            }
        }
        if (tag.starts_with("</linearGradient") || tag.starts_with("</radialGradient")) && !stops.is_empty() {
            if stops.len() == 2 {
                let clear = if stops[0].3 { Some((0, 1)) } else if stops[1].3 { Some((1, 0)) } else { None };
                if let Some((bad, good)) = clear {
                    let (at, len) = (stops[bad].0, stops[bad].1);
                    let fixed = out[at..at + len].replace(&format!("stop-color=\"{}\"", stops[bad].2), &format!("stop-color=\"{}\"", stops[good].2));
                    out.replace_range(at..at + len, &fixed);
                }
            }
            stops.clear();
        }
        // contorno: gradiente tem pontas e junções redondas; cor sólida usa esquadria com limite 3
        match attr(&tag, "stroke").map(str::to_string) {
            Some(s) if s.starts_with("url(") => {
                tag = with(&without(&without(&tag, "stroke-linecap"), "stroke-linejoin"), " stroke-linecap=\"round\" stroke-linejoin=\"round\"");
            }
            Some(s) if s != "none" => {
                tag = with(&without(&without(&tag, "stroke-linejoin"), "stroke-miterlimit"), " stroke-linejoin=\"miter\" stroke-miterlimit=\"3\"");
            }
            _ => {}
        }
        out.push_str(&tag);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::fix;
    #[test]
    fn text_with_transform_ignores_x_y_like_flash() {
        let out = fix(r#"<svg><text x="65" y="99" font-family="Donegal" font-size="22" transform="matrix(1,0,0,1,0,0)">A&#xA;B</text></svg>"#);
        assert!(!out.contains(r#"x="65""#));
        assert!(out.contains(r#"<tspan x="2" y="23.494">A</tspan><tspan x="2" y="50.774">B</tspan>"#));
    }
    #[test]
    fn text_without_transform_keeps_the_baseline() {
        let out = fix(r#"<svg><text x="5" y="40">Oi</text></svg>"#);
        assert!(out.contains(r#"<tspan x="5" y="40.000">Oi</tspan>"#));
        assert!(out.contains(r#"font-family="Helvetica" font-size="18""#));
    }
    #[test]
    fn gradients_and_outlines() {
        let out = fix(r##"<svg viewBox="-1 -1 2 2"><linearGradient id="g" y2="1"><stop stop-color="#000" stop-opacity="0"/><stop stop-color="#F00"/></linearGradient><path stroke="url(#g)" stroke-linecap="butt"/><path stroke="#000"/></svg>"##);
        assert!(!out.contains("viewBox"));
        assert!(out.contains(r#"y2="1" x2="0""#));
        assert!(out.contains(r##"stop-color="#F00" stop-opacity="0""##));
        assert!(out.contains(r##"stroke="url(#g)" stroke-linecap="round" stroke-linejoin="round"/>"##));
        assert!(out.contains(r#"stroke-miterlimit="3""#));
    }
}
