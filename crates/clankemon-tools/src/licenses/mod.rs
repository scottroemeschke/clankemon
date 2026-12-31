//! Writes down who else's work is in the program for one system, and under which license. The licenses ask for that.
//!
//! It reads the sources that cargo has downloaded, and finds everything new by itself. It stops when a license isn't in
//! `FINE`, or when a text is missing.

mod choices;
mod found;
mod text;

use std::{collections::HashMap, fs, path::Path};

use anyhow::{Context as _, Result, bail};

use crate::project;
use choices::choices;
use text::{is_gpl, key, plain, split};

/// What may be in a program under MIT, and how to recognize its text. MPL-2.0 is only fine because we change nothing in
/// those crates and say where their source is. Never put GPL, LGPL or AGPL here.
const FINE: [(&str, &str); 15] = [
    ("MIT", "permission is hereby granted, free of charge"),
    ("MIT-0", "permission is hereby granted, free of charge"),
    ("Apache-2.0", "apache license version 2.0, january 2004"),
    ("Apache-2.0 WITH LLVM-exception", "llvm exceptions to the apache 2.0 license"),
    ("BSD-2-Clause", "redistributions in binary form"),
    ("BSD-3-Clause", "redistributions in binary form"),
    ("ISC", "permission to use, copy, modify, and"),
    ("0BSD", "permission to use, copy, modify, and"),
    ("Zlib", "altered source versions must be plainly marked"),
    ("BSL-1.0", "boost software license"),
    ("Unlicense", "free and unencumbered software"),
    ("CC0-1.0", "cc0 1.0 universal"),
    ("Unicode-3.0", "unicode license v3"),
    ("CDLA-Permissive-2.0", "community data license agreement"),
    ("MPL-2.0", "mozilla public license version 2.0"),
];

/// They aren't crates, so nothing would find them.
const FONTS: [(&str, &str); 2] = [("Lilita One", "LilitaOne-OFL.txt"), ("Figtree", "Figtree-OFL.txt")];

/// The only crate with something under the LGPL, and why it's fine: KDE's descriptions of what its desktop can do on
/// Wayland, which GPUI needs on Linux. The LGPL asks that people can build the program again with another version of
/// it, and everybody has our whole source for that. Its text comes along like all others.
const LGPL_IS_FINE: [&str; 1] = ["wayland-protocols-plasma"];

fn sign_of(license: &str) -> Option<&'static str> {
    FINE.iter().find(|(name, _)| *name == license).map(|(_, sign)| *sign)
}

/// Our own copies, for crates that came without the text.
fn standard_text(license: &str) -> Option<String> {
    let file = project().join("crates/clankemon-tools/licenses").join(format!("{license}.txt"));
    text::read(&file).ok()
}

struct Crate {
    name: String,
    version: String,
    license: String,
    authors: String,
    texts: Vec<String>,
    /// Those of `texts` that were files. The others were comments in the code.
    files: usize,
    copyrights: Vec<String>,
    numbers: Vec<usize>,
}

/// A text that's in the file once, and who has it.
struct Shared {
    text: String,
    names: Vec<String>,
}

pub fn run(args: &[&str]) -> Result<()> {
    match args {
        ["--check"] => found::SYSTEMS.iter().try_for_each(|(name, system)| write(name, system, None)),
        [name, out] => {
            let it = found::SYSTEMS.iter().find(|it| it.0 == *name);
            let (name, system) = it.context("windows, linux or mac, and then a file")?;
            write(name, system, Some(Path::new(out)))
        }
        _ => bail!("either --check, or windows, linux or mac, and then a file"),
    }
}

fn write(name: &str, system: &str, out: Option<&Path>) -> Result<()> {
    let (mut ours, mut rusts) = (found::crates_here(system)?, found::crates_of_rust()?);
    let mut wrong = String::new();
    for it in ours.iter_mut().chain(&mut rusts) {
        if let Some(why) = whats_wrong(it) {
            wrong += &format!("\n  {} {}: {why}", it.name, it.version);
        }
    }
    if !wrong.is_empty() {
        bail!("these can't be in the program for {name}:{wrong}");
    }
    let texts = number(ours.iter_mut().chain(&mut rusts));
    println!(
        "{name}: {} crates, {} parts of Rust, and {} different texts. All licenses are fine",
        ours.len(),
        rusts.len(),
        texts.len()
    );
    let Some(out) = out else { return Ok(()) };
    if let Some(folder) = out.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(fs::write(out, page(&ours, &rusts, &texts)?)?)
}

/// What's wrong with its license, or nothing. If the crate came without the text, it gets the standard one.
fn whats_wrong(it: &mut Crate) -> Option<String> {
    let Some(every) = choices(&it.license) else {
        return Some(match it.license.as_str() {
            "" => "it doesn't say its license".into(),
            license => format!("its license is \"{license}\""),
        });
    };
    let is_fine = |choice: &&Vec<String>| choice.iter().all(|name| sign_of(name).is_some());
    let fine: Vec<_> = every.iter().filter(is_fine).collect();
    if fine.is_empty() {
        return Some(format!("its license is {}", it.license));
    }
    let has = plain(&it.texts[..it.files].join("\n"));
    // A choice with GPL is fine, because we take the other one. But its text would say something wrong.
    if !LGPL_IS_FINE.contains(&it.name.as_str()) && it.texts[..it.files].iter().any(|text| is_gpl(text)) {
        if fine.len() == every.len() {
            return Some(format!("it says {}, but it has a file with the GPL", it.license));
        }
        it.texts.retain(|text| !is_gpl(text));
    }
    let missing = |choice: &[String]| -> Vec<String> {
        let is_missing = |name: &&String| sign_of(name).is_some_and(|sign| !has.contains(&plain(sign)));
        choice.iter().filter(is_missing).cloned().collect()
    };
    let missing: Vec<_> = fine.into_iter().map(|choice| missing(choice)).collect();
    if missing.iter().any(Vec::is_empty) {
        return None;
    }
    for names in missing {
        if let Some(texts) = names.iter().map(|name| standard_text(name)).collect::<Option<Vec<_>>>() {
            it.texts.extend(texts);
            return None;
        }
    }
    let folder = "crates/clankemon-tools/licenses";
    Some(format!("its license is {}, and it came without the text. Put that into {folder}", it.license))
}

/// Takes everybody's texts apart, and gives each different one a number.
fn number<'a>(crates: impl Iterator<Item = &'a mut Crate>) -> Vec<Shared> {
    let (mut texts, mut known) = (Vec::<Shared>::new(), HashMap::new());
    for it in crates {
        for text in &it.texts {
            let (owners, rest) = split(text);
            for owner in owners {
                if !it.copyrights.contains(&owner) {
                    it.copyrights.push(owner);
                }
            }
            if rest.is_empty() {
                continue;
            }
            let index = *known.entry(key(&rest)).or_insert_with(|| {
                texts.push(Shared { text: rest, names: Vec::new() });
                texts.len() - 1
            });
            if !it.numbers.contains(&(index + 1)) {
                it.numbers.push(index + 1);
                texts[index].names.push(format!("{} {}", it.name, it.version));
            }
        }
    }
    texts
}

fn page(ours: &[Crate], rusts: &[Crate], texts: &[Shared]) -> Result<String> {
    let title = |title: &str| {
        let line = "=".repeat(80);
        format!("{line}\n{title}\n{line}")
    };
    let mut parts = vec![
        "Clankemon is made with the work of many others. This file says whose, and under which license.
Each text is here once, with a number."
            .into(),
        title("CLANKEMON ITSELF"),
        text::read(&project().join("LICENSE"))?.trim().into(),
        title("WHAT'S IN THE PROGRAM"),
        "The source code of each is at https://crates.io/crates/<name>/<version>.
The icons in the window are from Lucide, in gpui-kit-assets.
This software is based in part on the work of the Independent JPEG Group."
            .into(),
    ];
    parts.extend(ours.iter().map(listed));
    parts.push(title("RUST'S OWN LIBRARY, AND WHAT IT'S MADE FROM ON ALL SYSTEMS"));
    parts.extend(rusts.iter().map(listed));
    parts.push(title("THE FONTS IN THE WINDOWS"));
    for (font, file) in FONTS {
        let text = text::read(&project().join("crates/clankemon/fonts").join(file))?;
        parts.push(format!("{font}, unchanged, under the SIL Open Font License 1.1\n\n{}", text.trim()));
    }
    parts.push(title("THE TEXTS"));
    let line = "-".repeat(80);
    for (index, Shared { text, names }) in texts.iter().enumerate() {
        parts.push(format!("{line}\nText {}, for {}\n{line}\n\n{text}", index + 1, names.join(", ")));
    }
    Ok(parts.join("\n\n") + "\n")
}

fn listed(it: &Crate) -> String {
    let mut numbers = it.numbers.clone();
    numbers.sort_unstable();
    let numbers: Vec<_> = numbers.iter().map(usize::to_string).collect();
    let mut all =
        format!("{} {}\n  License: {}. Text {}", it.name, it.version, it.license, numbers.join(", "));
    if it.license.contains("MPL-2.0") {
        all +=
            &format!("\n  Its source code, unchanged: https://crates.io/crates/{}/{}", it.name, it.version);
    }
    if LGPL_IS_FINE.contains(&it.name.as_str()) {
        all += &format!(
            "\n  Parts of it are KDE's, under the LGPL 2.1 or later. Its source code, unchanged: \
             https://crates.io/crates/{}/{}\n  Ours, for building the program with another version of it: \
             https://github.com/scottroemeschke/clankemon",
            it.name, it.version
        );
    }
    match (it.copyrights.as_slice(), it.authors.as_str()) {
        ([], "") => all += &format!("\n  By the authors of {}", it.name),
        ([], authors) => all += &format!("\n  By {authors}"),
        (owners, _) => owners.iter().for_each(|owner| all += &format!("\n  {owner}")),
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(license: &str, files: &[&str]) -> Crate {
        Crate {
            name: "it".into(),
            version: "1.0.0".into(),
            license: license.into(),
            authors: String::new(),
            texts: files.iter().map(|text| (*text).to_owned()).collect(),
            files: files.len(),
            copyrights: vec![],
            numbers: vec![],
        }
    }

    const MIT: &str =
        "Copyright (c) 2020 Somebody\n\nPermission is hereby granted, free of charge, to any person";
    const GPL: &str = "GNU GENERAL PUBLIC LICENSE\nVersion 3";

    #[test]
    fn a_license_that_isnt_fine_stops_it() {
        for license in ["GPL-3.0", "MIT AND LGPL-2.1", "", "something (odd"] {
            assert!(whats_wrong(&mut with(license, &[MIT])).is_some(), "{license}");
        }
        assert!(whats_wrong(&mut with("MIT", &[MIT, GPL])).unwrap().contains("a file with the GPL"));
        assert!(whats_wrong(&mut with("Zlib", &[])).unwrap().contains("without the text"));
        let mut kde = Crate { name: LGPL_IS_FINE[0].into(), ..with("MIT", &[MIT, GPL]) };
        assert_eq!(whats_wrong(&mut kde), None);
        assert_eq!(kde.texts.len(), 2, "its text comes along");
        assert!(listed(&kde).contains("LGPL"));
    }

    #[test]
    fn of_two_licenses_we_take_the_fine_one() {
        let mut it = with("MIT OR GPL-3.0", &[MIT, GPL]);
        assert_eq!(whats_wrong(&mut it), None);
        assert_eq!(it.texts, [MIT]);
    }

    #[test]
    fn who_came_without_a_text_gets_the_standard_one() {
        let mut it = with("MIT", &[]);
        assert_eq!(whats_wrong(&mut it), None);
        assert!(plain(&it.texts[0]).contains(sign_of("MIT").unwrap()));
    }

    #[test]
    fn the_same_text_is_there_once() {
        let other = MIT.replace("Somebody", "Somebody else");
        let mut all = [with("MIT", &[MIT]), with("MIT", &[&other])];
        let texts = number(all.iter_mut());
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].names.len(), 2);
        assert_eq!(all[1].copyrights, ["Copyright (c) 2020 Somebody else"]);
    }
}
