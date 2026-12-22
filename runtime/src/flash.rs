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

pub fn fix(svg: &str) -> String {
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
    fn gradients_and_outlines() {
        let out = fix(r##"<svg viewBox="-1 -1 2 2"><linearGradient id="g" y2="1"><stop stop-color="#000" stop-opacity="0"/><stop stop-color="#F00"/></linearGradient><path stroke="url(#g)" stroke-linecap="butt"/><path stroke="#000"/></svg>"##);
        assert!(!out.contains("viewBox"));
        assert!(out.contains(r#"y2="1" x2="0""#));
        assert!(out.contains(r##"stop-color="#F00" stop-opacity="0""##));
        assert!(out.contains(r##"stroke="url(#g)" stroke-linecap="round" stroke-linejoin="round"/>"##));
        assert!(out.contains(r#"stroke-miterlimit="3""#));
    }
}
