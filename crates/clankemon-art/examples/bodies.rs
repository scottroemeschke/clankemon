//! Finds the feet, tails, necks and free places of all clankemon, for `data/bodies.toml`, and writes down who can't have
//! which trait. Run it again when a drawing changed, or when there's a new one. With names, it only shows those.
//! `SHOW=<file.png>` draws what it finds: feet in red, the tail in yellow, the neck in blue, free places in green.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
    sync::Mutex,
};

use clankemon_art::{
    Form, Move, Pack,
    looks::body::{Body, measure, missing},
};
use clankemon_svg::{
    Drawing, Pixmap, put,
    skia::{Color, FillRule, Paint, PathBuilder, Rect, Transform},
};

fn joints(id: &str, form: Form) -> anyhow::Result<HashMap<String, [f32; 2]>> {
    let rig = fs::read_to_string(Path::new("docs/clankemon/art").join(id).join("rig.json"))?;
    let rig: serde_json::Value = serde_json::from_str(&rig)?;
    let mut found = HashMap::new();
    for (name, joint) in rig["forms"][form.file()]["joints"].as_object().into_iter().flatten() {
        let at = [0, 1].map(|i| joint["at"][i].as_f64().unwrap_or(0.0) as f32);
        // A joint can move other groups than the one with its name.
        let ids = joint["ids"].as_array().into_iter().flatten().filter_map(|id| id.as_str());
        for name in ids.chain([name.as_str()]) {
            found.insert(name.to_string(), at);
        }
    }
    Ok(found)
}

fn main() -> anyhow::Result<()> {
    let only: Vec<_> = std::env::args().skip(1).collect();
    let ids: Vec<_> =
        Pack::get().ids().into_iter().filter(|id| only.is_empty() || only.iter().any(|o| o == id)).collect();
    let (all, next) = (Mutex::new(BTreeMap::<String, Body>::new()), std::sync::atomic::AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                while let Some(id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    for form in Form::ALL {
                        let svg = Pack::get().svg(id, form, Move::Idle);
                        match svg.and_then(|svg| measure(&svg, form, &joints(id, form)?)) {
                            Ok(body) => _ = all.lock().unwrap().insert(format!("{id}-{}", form.file()), body),
                            Err(error) => eprintln!("{id} {form:?}: {error:#}"),
                        }
                    }
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    let mut without: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for id in &ids {
        let forms: Vec<_> = Form::ALL.iter().filter_map(|f| all.get(&format!("{id}-{}", f.file()))).collect();
        for what in missing(&forms) {
            without.entry(what).or_default().push(id);
        }
    }
    if let Ok(file) = std::env::var("SHOW") {
        return show(&all, &file);
    }
    let text = toml::to_string(&all)?;
    if only.is_empty() {
        fs::write("crates/clankemon-art/data/bodies.toml", text)?;
        let about = "# Who has no feet, no tail, or no neck. `cargo run -p clankemon-art --example bodies` writes this.\n";
        fs::write(
            "crates/clankemon-core/data/bodies.toml",
            about.to_string() + &toml::to_string_pretty(&without)?,
        )?;
    } else {
        println!("{text}");
    }
    for (what, who) in &without {
        println!("{} have no {what}", who.len());
    }
    Ok(())
}

fn show(all: &BTreeMap<String, Body>, file: &str) -> anyhow::Result<()> {
    const SIDE: u32 = 130;
    let columns = 15;
    let mut page = Pixmap::new(columns * SIDE, (all.len() as u32).div_ceil(columns) * SIDE).unwrap();
    page.fill(Color::from_rgba8(92, 98, 120, 255));
    for (i, (name, body)) in all.iter().enumerate() {
        let (id, form) = name.rsplit_once('-').unwrap();
        let form = Form::ALL.into_iter().find(|f| f.file() == form).unwrap();
        let svg = Pack::get().svg(id, form, Move::Idle)?;
        let still = Drawing::parse(&format!("{}</svg>", &svg[..svg.find("<style>").unwrap()]))?;
        let [left, top, w, h] = Pack::get().frame(id, form)?;
        let scale = SIDE as f32 / w.max(h);
        let picture = still.player((w * scale) as u32).draw(0.0).clone();
        let (x, y) = (i as u32 % columns * SIDE, i as u32 / columns * SIDE);
        put(&picture, x as i32, y as i32, 1.0, &mut page);
        let mut dot = |at: [f32; 2], wide: f32, high: f32, rgb: [u8; 3]| {
            let (cx, cy) = (x as f32 + (at[0] - left) * scale, y as f32 + (at[1] - top) * scale);
            let (w, h) = ((wide * scale).max(3.0), (high * scale).max(3.0));
            let mut paint = Paint::default();
            paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 190);
            if let Some(rect) = Rect::from_xywh(cx - w / 2.0, cy - h / 2.0, w, h) {
                page.fill_path(
                    &PathBuilder::from_oval(rect).unwrap(),
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        };
        for (i, room) in body.room.iter().enumerate() {
            dot(room.at, room.radius * 1.6, room.radius * 1.6, [0, 230 - i as u8 * 50, 60]);
        }
        for foot in &body.feet {
            dot(foot.at, foot.wide, 10.0, [255, 0, 0]);
        }
        for eye in &body.eyes {
            let [l, t, w, h] = eye.map(|x| x as f32);
            dot([l + w / 2.0, t + h / 2.0], w, h, [0, 220, 255]);
        }
        if let Some(tail) = &body.tail {
            dot(tail.at, 14.0, 14.0, [255, 240, 0]);
        }
        if let Some(neck) = body.neck {
            dot(neck.map(|x| x as f32), 12.0, 12.0, [40, 60, 255]);
        }
    }
    page.save_png(file)?;
    Ok(())
}
