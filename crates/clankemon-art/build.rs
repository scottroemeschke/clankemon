//! Puts all drawings into one file, which becomes a part of the program.

use std::{
    env, fs,
    io::Write as _,
    path::{Path, PathBuf},
};

use resvg::usvg;
use zip::{ZipWriter, write::SimpleFileOptions};

fn main() {
    let docs = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../docs/clankemon");
    println!("cargo::rerun-if-changed={}", docs.join("art").display());
    println!("cargo::rerun-if-changed={}", docs.join("reviews.json").display());
    let rejected = rejected(&fs::read_to_string(docs.join("reviews.json")).unwrap_or_default());

    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("clankemon.zip");
    let mut zip = ZipWriter::new(fs::File::create(out).unwrap());
    let options = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    for folder in sorted(&docs.join("art")) {
        let id = folder.file_name().unwrap().to_string_lossy().into_owned();
        if rejected.contains(&id) || !folder.join("grown-idle.css").exists() {
            continue;
        }
        for file in sorted(&folder) {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let is_drawing = name.ends_with(".svg") && name != "sheet.svg";
            if is_drawing || name.ends_with(".css") || name == "about.toml" {
                zip.start_file(format!("{id}/{name}"), options).unwrap();
                zip.write_all(&fs::read(&file).unwrap()).unwrap();
            }
        }
    }
    let typed = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("data/typed.txt");
    println!("cargo::rerun-if-changed={}", typed.display());
    zip.start_file("typed.txt", options).unwrap();
    zip.write_all(&fs::read(typed).unwrap()).unwrap();
    zip.finish().unwrap();
    props();
}

/// A list of everything in `data/props`: the name, the drawing, and how much room it needs.
fn props() {
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("data/props");
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut list = String::from("static PROPS: &[(&str, &str, [f32; 4])] = &[\n");
    for file in sorted(&folder) {
        let name = file.file_stem().unwrap().to_string_lossy();
        let svg = fs::read_to_string(&file).unwrap();
        let (options, resolvers) = (usvg::Options::default(), usvg::Resolvers::default());
        let tree = usvg::Tree::from_str(&svg, &options, &resolvers).unwrap_or_else(|e| panic!("{name}: {e}"));
        // What moves needs a bit more.
        let more = if svg.contains("@keyframes") { 10.0 } else { 3.0 };
        let r = tree.root().abs_stroke_bounding_box().unwrap();
        // All of them have the viewBox -100 -120 200 200, and usvg starts counting at its corner.
        assert!(svg.contains(r#"viewBox="-100 -120 200 200""#), "{name} has another viewBox");
        let [x, y] = [100.0, 120.0];
        let room = [r.left() - x - more, r.top() - y - more, r.right() - x + more, r.bottom() - y + more];
        list += &format!("    ({name:?}, include_str!({:?}), {room:?}),\n", file.display().to_string());
    }
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("props.rs"), list + "];\n").unwrap();
}

fn sorted(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> =
        fs::read_dir(folder).into_iter().flatten().map(|entry| entry.unwrap().path()).collect();
    all.sort();
    all
}

/// The ones that `reviews.json` calls `rejected`.
fn rejected(reviews: &str) -> Vec<String> {
    let reviews: serde_json::Value = serde_json::from_str(reviews).unwrap_or_default();
    let all = reviews.as_object().into_iter().flatten();
    all.filter(|(_, review)| review["state"] == "rejected").map(|(id, _)| id.clone()).collect()
}
