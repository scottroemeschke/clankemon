//! Many drawings next to each other, each with its name above it.

use anyhow::Result;
use serde::Deserialize;

use crate::browser::Page;

/// What `pictures sheet` reads. `width` and `height` are of one drawing.
#[derive(Deserialize)]
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub label: String,
    pub svg: String,
    /// The moment to look at, in seconds, for a drawing that moves.
    #[serde(default)]
    pub at: f32,
}

impl Item {
    pub fn still(label: String, svg: String) -> Self {
        Self { label, svg, at: 0.0 }
    }
}

impl Sheet {
    /// A PNG of it.
    pub fn draw(&self) -> Result<Vec<u8>> {
        let Sheet { width, height, columns, items } = self;
        let rows = (items.len() as u32).div_ceil(*columns);
        let mut page = Page::new(width * columns, (height + 18) * rows)?;
        let mut cells = String::new();
        for item in items {
            // Each is a page of its own, because the same names are in all drawings.
            let own = format!(
            "<!doctype html><style>body{{margin:0}}body>svg{{width:100vw;height:100vh;display:block}}</style>{}
<script>for (const it of document.getAnimations()) {{ it.pause(); it.currentTime = {} }}</script>",
            item.svg,
            item.at * 1000.0
        );
            let name = page.file("html", own.as_bytes())?;
            let label = item.label.replace('&', "&amp;").replace('<', "&lt;");
            cells += &format!(
                r#"<div class="cell"><div class="label">&nbsp;{label}</div><iframe src="{name}"></iframe></div>"#
            );
        }
        page.picture(&format!(
        "<style>
body {{ margin: 0; display: grid; grid-template-columns: repeat({columns}, {width}px); font: 600 11px sans-serif;
  background: #f4f1ea }}
.cell {{ height: {}px; outline: 1px solid #ddd; overflow: hidden }}
.label {{ height: 18px; overflow: hidden; white-space: nowrap }}
iframe {{ border: 0; width: {width}px; height: {height}px }}
</style>{cells}",
        height + 18
    ))
    }
}
