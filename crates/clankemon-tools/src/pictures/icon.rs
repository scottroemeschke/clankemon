//! The icon in all its sizes: `icon.ico` for Windows, `icon.icns` for the Mac, and the ones of the website.
//!
//! Each size comes from the drawing that was made for it, because a large one is mush at 16 pixels.

use std::{fs, path::PathBuf};

use anyhow::{Context as _, Result};
use resvg::tiny_skia::{IntRect, Pixmap};

use super::save;
use crate::{browser::Page, project};

const WINDOWS: [u32; 7] = [256, 64, 48, 32, 24, 20, 16];
/// What the website links to.
const WEBSITE: [u32; 3] = [16, 32, 192];
/// An `.icns` has most of them twice: for a normal screen, and for a sharp one where they're half as large.
const MAC: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic13", 256),
    (b"ic14", 512),
    (b"ic10", 1024),
];

fn folder() -> PathBuf {
    project().join("crates/clankemon/icon")
}

fn drawing(size: u32) -> &'static str {
    match size {
        48.. => "icon",
        32.. => "icon-small",
        20.. => "icon-smaller",
        _ => "icon-tiny",
    }
}

pub fn all(preview: Option<&str>) -> Result<()> {
    let sizes: Vec<_> =
        WINDOWS.into_iter().chain(WEBSITE.into_iter().filter(|size| !WINDOWS.contains(size))).collect();
    let pictures =
        pictures(&sizes, |size, egg| format!(r#"<img src="{egg}" width="{size}" height="{size}">"#))?;
    let of = |size: u32| &pictures[sizes.iter().position(|it| *it == size).expect("every size is there")];
    for size in WEBSITE {
        save(folder().join(format!("favicon-{size}.png")), of(size))?;
    }
    save(folder().join("icon.ico"), &ico(&WINDOWS.map(|size| (size, of(size).as_slice()))))?;

    // A Mac puts every icon that isn't a rounded square onto a gray one. So the egg gets one of our own, with the edge
    // that Apple leaves free around it: 824 of 1024.
    let mut sizes = MAC.map(|(_, size)| size).to_vec();
    sizes.sort_unstable();
    sizes.dedup();
    let pictures = self::pictures(&sizes, |size, egg| {
        let (plate, egg_size) = (f64::from(size) * 0.805, f64::from(size) * 0.6);
        format!(
            r#"<div style="width:{plate}px;height:{plate}px;border-radius:{}px;display:grid;place-items:center;
background:linear-gradient(#2c3044,#141620)"><img src="{egg}" width="{egg_size}" height="{egg_size}"></div>"#,
            plate * 0.225
        )
    })?;
    let of = |size: u32| {
        pictures[sizes.iter().position(|it| *it == size).expect("every size is there")].as_slice()
    };
    save(folder().join("icon.icns"), &icns(&MAC.map(|(name, size)| (*name, of(size)))))?;

    let Some(preview) = preview else { return Ok(()) };
    let mut page = Page::new(560, 300)?;
    let mut row = String::new();
    for size in WINDOWS {
        let egg = page.svg(&fs::read_to_string(folder().join(format!("{}.svg", drawing(size))))?)?;
        row += &format!(r#"<img src="{egg}" width="{size}">"#);
    }
    let html = format!(
        r#"<body style="margin:0;padding:16px;display:flex;gap:12px;align-items:end;
background:linear-gradient(90deg,#1b1d27 50%,#e9ebf1 50%)">{row}"#
    );
    save(preview, &page.picture(&html)?)
}

/// One PNG for each size. They're all drawn on one page, one below the other, and then cut apart.
fn pictures(sizes: &[u32], inside: impl Fn(u32, &str) -> String) -> Result<Vec<Vec<u8>>> {
    let widest = sizes.iter().max().context("no size")?;
    let mut page = Page::new(*widest, sizes.iter().sum())?;
    let mut html = String::from(r#"<body style="margin:0">"#);
    for size in sizes {
        let egg = page.svg(&fs::read_to_string(folder().join(format!("{}.svg", drawing(*size))))?)?;
        let style = format!("width:{size}px;height:{size}px;display:grid;place-items:center");
        html += &format!(r#"<div style="{style}">{}</div>"#, inside(*size, &egg));
    }
    let all = Pixmap::decode_png(&page.picture(&html)?)?;
    let mut top = 0;
    let cut = |size: &u32| {
        let part = IntRect::from_xywh(0, top, *size, *size).and_then(|part| all.clone_rect(part));
        top += *size as i32;
        Ok(part.context("the page is too small")?.encode_png()?)
    };
    sizes.iter().map(cut).collect()
}

/// A small list, and then the PNGs.
fn ico(pictures: &[(u32, &[u8])]) -> Vec<u8> {
    let mut file = [0u16, 1, pictures.len() as u16].map(u16::to_le_bytes).concat();
    let mut at = file.len() + 16 * pictures.len();
    for (size, picture) in pictures {
        // 256 is written as 0.
        file.extend([*size as u8, *size as u8, 0, 0]);
        file.extend([1u16, 32].map(u16::to_le_bytes).as_flattened());
        file.extend([picture.len() as u32, at as u32].map(u32::to_le_bytes).as_flattened());
        at += picture.len();
    }
    file.extend(pictures.iter().flat_map(|(_, picture)| *picture));
    file
}

/// A list of PNGs, each after its name and its length.
fn icns(pictures: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let length: usize = pictures.iter().map(|(_, picture)| picture.len() + 8).sum();
    let mut file = b"icns".to_vec();
    file.extend((length as u32 + 8).to_be_bytes());
    for (name, picture) in pictures {
        file.extend(name);
        file.extend((picture.len() as u32 + 8).to_be_bytes());
        file.extend(*picture);
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ico_says_where_each_picture_is() {
        let file = ico(&[(256, b"large"), (16, b"tiny!!")]);
        assert_eq!(file[..6], [0, 0, 1, 0, 2, 0]);
        assert_eq!(file[6..8], [0, 0], "256");
        assert_eq!(file[22..24], [16, 16]);
        let at = u32::from_le_bytes(file[34..38].try_into().unwrap()) as usize;
        assert_eq!(&file[at..], b"tiny!!");
    }

    #[test]
    fn an_icns_knows_how_long_it_is() {
        let file = icns(&[(*b"icp4", b"abc")]);
        assert_eq!(file[4..8], (file.len() as u32).to_be_bytes());
        assert_eq!(&file[8..12], b"icp4");
        assert_eq!(file[12..16], 11u32.to_be_bytes());
    }
}
