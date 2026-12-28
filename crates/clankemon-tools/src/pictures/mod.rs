//! Pictures of drawings: to look at while you draw, and those for the README, the website and the icon.

mod icon;
mod sheet;

use std::{fs, path::Path};

use anyhow::{Context as _, Result, bail, ensure};

pub use sheet::{Item, Sheet};

use crate::{browser::Page, project};

pub fn run(what: &str, args: &[&str]) -> Result<()> {
    match (what, args) {
        ("look", [svg, out]) => look(svg, out),
        ("look", [svg, out, part @ ..]) => {
            let part: Vec<f32> = part.iter().map(|x| x.parse()).collect::<Result<_, _>>()?;
            enlarged(svg, out, part.try_into().ok().context("a part is x, y, width and height")?)
        }
        ("sheet", [list, out]) => {
            let list: Sheet =
                serde_json::from_str(&fs::read_to_string(list)?).with_context(|| (*list).to_owned())?;
            save(out, &list.draw()?)
        }
        ("readme", []) => readme(),
        ("share", []) => share(),
        ("icon", []) => icon::all(None),
        ("icon", [preview]) => icon::all(Some(preview)),
        _ => bail!("there's look, sheet, readme, share and icon"),
    }
}

/// Large, on dark, small, and as a shadow.
fn look(svg: &str, out: &str) -> Result<()> {
    let mut page = Page::new(1200, 1010)?;
    let it = page.svg(&fs::read_to_string(svg)?)?;
    let html = format!(
        r#"<body style="margin:0;background:#fff">
<img src="{it}" style="width:1200px;display:block;background:#f4f1ea">
<div style="display:flex"><img src="{it}" style="width:600px;background:#1d1f2b"><div style="width:600px"
><img src="{it}" style="width:300px"><img src="{it}" style="width:300px;filter:brightness(0)"></div></div>"#
    );
    save(out, &page.picture(&html)?)
}

/// Only a part of it, in the drawing's own units.
fn enlarged(svg: &str, out: &str, [x, y, width, height]: [f32; 4]) -> Result<()> {
    ensure!(width > 0.0 && height > 0.0, "a part needs a size");
    let mut page = Page::new(1000, (1000.0 * height / width).round() as u32)?;
    let it = page.svg(&framed(&fs::read_to_string(svg)?, [x, y, width, height])?)?;
    let high = page.height;
    let html = format!(
        r#"<body style="margin:0;background:#f4f1ea"><img src="{it}" style="width:1000px;height:{high}px;display:block">"#
    );
    save(out, &page.picture(&html)?)
}

/// The same drawing, but only this part of it is seen.
fn framed(svg: &str, frame: [f32; 4]) -> Result<String> {
    let start = svg.find("viewBox=\"").context("the drawing has no viewBox")? + "viewBox=\"".len();
    let end = start + svg[start..].find('"').context("its viewBox has no end")?;
    Ok(format!("{}{}{}", &svg[..start], frame.map(|x| x.to_string()).join(" "), &svg[end..]))
}

/// The picture at the top of the README. Only who's on the website in color too, and of the three starters only the
/// babies: the rest is for people to find.
fn readme() -> Result<()> {
    let who = [
        ("ace", "grown"),
        ("tugg", "baby"),
        ("panthem", "grown"),
        ("purrrl", "baby"),
        ("gami", "grown"),
        ("clay", "baby"),
        ("patchypus", "grown"),
    ];
    let mut page = Page::new(1280, 240)?;
    page.scale = 1.5;
    let mut all = String::new();
    for (id, form) in who {
        all += &format!(r#"<img class="{form}" src="{}">"#, page.svg(&drawing(id, form)?)?);
    }
    let html = format!(
        "<style>
body {{ margin: 0; height: 240px; background: #17132b; display: flex; align-items: end; justify-content: center;
  padding-bottom: 26px; box-sizing: border-box }}
img {{ object-fit: contain; object-position: bottom; filter: drop-shadow(0 6px 5px #0008) }}
.grown {{ width: 230px; height: 260px }}
.baby {{ width: 150px; height: 165px; margin: 0 -18px }}
</style>{all}"
    );
    // In the public project, it's in docs/images.
    let folder = ["docs/spec/images", "docs/images"].map(|folder| project().join(folder));
    let folder = folder.iter().find(|folder| folder.is_dir()).context("there's no folder for it")?;
    save(folder.join("readme.png"), &page.picture(&html)?)
}

/// What people see when somebody shares the website's address. Starters only as babies, as on the website.
fn share() -> Result<()> {
    // Who, and how wide in pixels.
    let who = [
        ("cubby+mufflurr", "grown", 236),
        ("boxwoof+turnkee", "baby", 160),
        ("gala+shufflet", "grown", 220),
        ("tugg", "baby", 152),
        ("moppup", "grown", 226),
        ("purrrl", "baby", 140),
    ];
    let site = project().join("site");
    let index = fs::read_to_string(site.join("index.html"))?;
    let headline = index.split_once("headline: '").and_then(|(_, rest)| rest.split_once('\''));
    let (headline, _) = headline.context("site/index.html has no headline anymore")?;
    let mut page = Page::new(1200, 630)?;
    let mut all = String::new();
    for (id, form, width) in who {
        all += &format!(r#"<img style="width:{width}px" src="{}">"#, page.svg(&drawing(id, form)?)?);
    }
    let font = page.file("woff2", &fs::read(site.join("font/bricolage-grotesque.woff2"))?)?;
    let icon = page.svg(&fs::read_to_string(site.join("art/icon.svg"))?)?;
    let html = format!(
        r#"<style>
@font-face {{ font-family: B; src: url({font}); font-weight: 200 800 }}
body {{ margin: 0; width: 1200px; height: 630px; overflow: hidden; position: relative; color: #fff; font-family: B;
  background: radial-gradient(900px 420px at 50% 88%, #3a3280, #17142f 75%) }}
.name {{ position: absolute; left: 64px; top: 50px; display: flex; align-items: center; gap: 16px; font-size: 36px;
  font-weight: 700 }}
.name img {{ width: 56px }}
h1 {{ position: absolute; left: 64px; top: 128px; width: 1060px; margin: 0; font-size: 52px; line-height: 1.1;
  font-weight: 750; letter-spacing: -1px; text-wrap: balance }}
.all {{ position: absolute; left: 24px; right: 24px; bottom: 34px; display: flex; align-items: flex-end;
  justify-content: space-between }}
.all img {{ flex: none; margin: 0 -8px }}
</style><div class="name"><img src="{icon}">Clankemon</div><h1>{headline}</h1><div class="all">{all}</div>"#
    );
    save(site.join("share.png"), &page.picture(&html)?)
}

fn drawing(id: &str, form: &str) -> Result<String> {
    let file = project().join("docs/clankemon/art").join(id).join(format!("{form}.svg"));
    fs::read_to_string(&file).with_context(|| format!("{}", file.display()))
}

pub fn save(out: impl AsRef<Path>, picture: &[u8]) -> Result<()> {
    let out = out.as_ref();
    fs::write(out, picture).with_context(|| format!("{}", out.display()))?;
    println!("{}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_drawing_is_only_another_frame() {
        let svg = r#"<svg viewBox="0 0 600 400"><path d="M0 0"/></svg>"#;
        let part = framed(svg, [10.0, 20.5, 30.0, 40.0]).unwrap();
        assert_eq!(part, r#"<svg viewBox="10 20.5 30 40"><path d="M0 0"/></svg>"#);
        assert!(framed("<svg/>", [0.0; 4]).is_err());
    }
}
