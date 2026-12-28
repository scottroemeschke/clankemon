//! Puts a prop into a drawing, for example a pencil into a hand.

use anyhow::{Result, bail};

/// Puts `prop` into the part `slot` of a drawing. All its names get `name.` in front, so that they
/// don't clash with the drawing's own, and so that another prop can hang on `name.part`.
pub fn attach(drawing: &str, slot: &str, name: &str, prop: &str) -> Result<String> {
    let Some(at) = drawing.find(&format!("id=\"{slot}\"")) else {
        bail!("there's no part `{slot}` to attach `{name}` to")
    };
    let Some(end) = drawing[at..].find('>').map(|i| at + i) else { bail!("this isn't a valid SVG") };
    let (Some(open), Some(close)) = (prop.find("<svg"), prop.rfind("</svg>")) else {
        bail!("the prop `{name}` isn't a valid SVG")
    };
    let Some(inside) = prop[open..].find('>').map(|i| open + i + 1) else {
        bail!("the prop `{name}` isn't a valid SVG")
    };
    let prop = rename(&prop[inside..close], name);

    let mut out = String::with_capacity(drawing.len() + prop.len() + 8);
    if let Some(before) = drawing[..end].strip_suffix('/') {
        // `<g id="hand"/>` has to become a pair.
        out.extend([before, ">", &prop, "</g>", &drawing[end + 1..]]);
    } else {
        out.extend([&drawing[..=end], &prop, &drawing[end + 1..]]);
    }
    Ok(out)
}

/// Puts an effect over a whole drawing, as wide as the drawing.
pub fn cover(drawing: &str, name: &str, effect: &str) -> Result<String> {
    let (Some(end), Some(own), Some(width)) = (drawing.rfind("</svg>"), width(drawing), width(effect)) else {
        bail!("the drawing or the effect `{name}` has no `viewBox`")
    };
    let slot = format!("<g id=\"over.{name}\" transform=\"scale({})\"></g>", own / width);
    attach(&[&drawing[..end], &slot, &drawing[end..]].concat(), &format!("over.{name}"), name, effect)
}

fn width(svg: &str) -> Option<f32> {
    let view = svg.split("viewBox=\"").nth(1)?.split('"').next()?;
    view.split([' ', ',']).filter(|n| !n.is_empty()).nth(2)?.parse().ok().filter(|w| *w > 0.0)
}

fn rename(svg: &str, name: &str) -> String {
    let mut out = svg.to_string();
    for id in values(svg, "id=\"") {
        for (before, after) in
            [("id=\"", "\""), ("url(#", ")"), ("href=\"#", "\""), ("#", " "), ("#", "{"), ("#", ",")]
        {
            out = out.replace(&format!("{before}{id}{after}"), &format!("{before}{name}.{id}{after}"));
        }
    }
    let frames: Vec<&str> =
        svg.split("@keyframes").skip(1).filter_map(|s| s.split('{').next()).map(str::trim).collect();
    for frame in frames {
        out = out.replace(&format!("@keyframes {frame}"), &format!("@keyframes {name}.{frame}"));
        out = out.replace(&format!("animation: {frame} "), &format!("animation: {name}.{frame} "));
    }
    out
}

fn values<'a>(text: &'a str, before: &str) -> Vec<&'a str> {
    // Without the space, `data-id="…"` would count too.
    let before = format!(" {before}");
    text.split(before.as_str()).skip(1).filter_map(|s| s.split('"').next()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Drawing;

    const BODY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><style>#leaf { animation: sway 2s linear infinite; } @keyframes sway { 0% { transform: translate(0px, 0px); } 100% { transform: translate(5px, 0px); } }</style><g id="leaf"><rect width="9" height="9"/></g><g id="soil" transform="translate(50 50)"/></svg>"#;
    const TWIG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg"><style>#leaf { animation: sway 1s linear infinite; } @keyframes sway { 0% { transform: rotate(0deg); } 100% { transform: rotate(5deg); } }</style><g id="leaf"><rect width="4" height="4"/></g><g id="tip" transform="translate(0 -20)"></g></svg>"#;

    #[test]
    fn a_prop_can_hang_on_a_prop_and_names_dont_clash() {
        let one = attach(BODY, "soil", "twig", TWIG).unwrap();
        let two = attach(&one, "twig.tip", "bud", TWIG).unwrap();
        let drawing = Drawing::parse(&two).unwrap();
        assert!(drawing.warnings().is_empty(), "{:?}", drawing.warnings());
        assert_eq!(drawing.moving(), 3);
        let canvas = drawing.player(100).draw(0.0).clone();
        assert_eq!(canvas.pixel(52, 52).unwrap().alpha(), 255, "the twig is in the soil");
        assert_eq!(canvas.pixel(52, 32).unwrap().alpha(), 255, "the bud is on the twig");
    }

    #[test]
    fn an_effect_is_as_wide_as_the_drawing() {
        let effect = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 50"><rect id="leaf" x="180" width="20" height="20"/></svg>"#;
        let drawing = Drawing::parse(&cover(BODY, "dot", effect).unwrap()).unwrap();
        let canvas = drawing.player(100).draw(0.0).clone();
        assert_eq!(canvas.pixel(95, 5).unwrap().alpha(), 255, "in the corner, at half the size");
        assert_eq!(canvas.pixel(85, 5).unwrap().alpha(), 0);
        assert!(cover(BODY, "dot", "<svg></svg>").is_err());
    }

    #[test]
    fn a_missing_part_is_explained() {
        let error = attach(BODY, "hand", "twig", TWIG).unwrap_err().to_string();
        assert!(error.contains("no part `hand`"), "{error}");
    }
}
