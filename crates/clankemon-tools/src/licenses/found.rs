//! Whose work is in the program, and the texts that came with it.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context as _, Result, ensure};
use serde::Deserialize;

use super::{
    Crate, sign_of, standard_text,
    text::{self, grants, plain},
};
use crate::{everyone, project, text::pattern};

const PROGRAMS: [&str; 2] = ["clankemon", "clankemon-hook"];
/// Those that we have a download for.
pub const SYSTEMS: [(&str, &str); 3] = [
    ("windows", "x86_64-pc-windows-msvc"),
    ("linux", "x86_64-unknown-linux-gnu"),
    ("mac", "aarch64-apple-darwin"),
];
/// Neither code nor pictures, such as `license.rs` and `copyright.svg`.
const NOT_A_TEXT: [&str; 10] = ["rs", "svg", "py", "html", "json", "toml", "c", "h", "sh", "yml"];
/// These aren't in the program.
const ASIDE: [&str; 10] = [
    "tests",
    "test",
    "benches",
    "examples",
    "fuzz",
    "test_fonts",
    "html5lib-tests",
    "xml5lib-tests",
    "docs",
    "target",
];
const CODE: [&str; 7] = ["rs", "c", "h", "inl", "hlsl", "cc", "cpp"];

#[derive(Deserialize)]
struct Told {
    packages: Vec<Package>,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    license_file: Option<PathBuf>,
    authors: Vec<String>,
    /// Ours have none.
    source: Option<String>,
    manifest_path: PathBuf,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Needs>,
}

#[derive(Deserialize)]
struct Needs {
    pkg: String,
    dep_kinds: Vec<Kind>,
}

#[derive(Deserialize)]
struct Kind {
    /// `build` or `dev`, and nothing for what's in the program.
    kind: Option<String>,
}

fn said(program: &str, args: &[&str]) -> Result<String> {
    let mut command = Command::new(program);
    let done = command.args(args).current_dir(project()).stderr(Stdio::inherit()).output();
    let done = done.with_context(|| program.to_owned())?;
    ensure!(done.status.success(), "{program} {} failed", args[0]);
    Ok(String::from_utf8(done.stdout)?)
}

/// The crates of both programs. Of a macro, only itself: what it needs runs while building, and never in the program.
fn in_the_program(system: &str) -> Result<Vec<Package>> {
    // `cargo run` says which cargo it was.
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let told = ["metadata", "--locked", "--format-version", "1", "--filter-platform", system];
    let told: Told = serde_json::from_str(&said(&cargo, &told)?)?;
    // `metadata` mixes in what other crates of ours turn on. `tree` doesn't, but it only has names.
    let mut tree = vec![
        "tree", "--locked", "--edges", "normal", "--target", system, "--prefix", "none", "--format", "{p}",
    ];
    tree.extend(PROGRAMS.iter().flat_map(|name| ["--package", *name]));
    let tree = said(&cargo, &tree)?;
    let needed: HashSet<_> = tree
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.next()?.strip_prefix('v')?))
        })
        .collect();
    let packages: HashMap<_, _> = told.packages.iter().map(|it| (it.id.as_str(), it)).collect();
    let nodes: HashMap<_, _> = told.resolve.nodes.iter().map(|it| (it.id.as_str(), it)).collect();
    let ours = told.packages.iter().filter(|it| PROGRAMS.contains(&it.name.as_str()));
    let mut todo: Vec<_> = ours.map(|it| it.id.as_str()).collect();
    let mut seen = HashSet::new();
    while let Some(id) = todo.pop() {
        let it = packages[id];
        if !needed.contains(&(it.name.as_str(), it.version.as_str())) || !seen.insert(id.to_owned()) {
            continue;
        }
        if !it.targets.iter().any(|target| target.kind.iter().any(|kind| kind == "proc-macro")) {
            let needs = nodes[id].deps.iter().filter(|to| to.dep_kinds.iter().any(|it| it.kind.is_none()));
            todo.extend(needs.map(|to| to.pkg.as_str()));
        }
    }
    let mut others: Vec<_> =
        told.packages.into_iter().filter(|it| it.source.is_some() && seen.contains(&it.id)).collect();
    ensure!(!others.is_empty(), "there are no crates by others, so something is wrong in here");
    others.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(others)
}

pub fn crates_here(system: &str) -> Result<Vec<Crate>> {
    let read = |it: &Package| {
        let folder = it.manifest_path.parent().context("it has no folder")?;
        let (mut files, mut comments) = (Vec::new(), Vec::new());
        notices(folder, &mut files, &mut comments)?;
        if let Some(file) = &it.license_file
            && !is_license(file)
        {
            files.push(text::read(&folder.join(file))?);
        }
        // Such as what GPUI has from Microsoft's terminal: it names the license, and leaves out the text.
        let mit = sign_of("MIT").context("MIT is fine")?;
        let only_names_it = |text: &String| {
            pattern!("(?i)licensed under the mit").is_match(text) && !plain(text).contains(mit)
        };
        if comments.iter().any(only_names_it) {
            comments.push(standard_text("MIT").context("there's no text for MIT")?);
        }
        Ok(Crate {
            name: it.name.clone(),
            version: it.version.clone(),
            license: it.license.clone().unwrap_or_default(),
            authors: it.authors.join(", "),
            files: files.len(),
            texts: [files, comments].concat(),
            copyrights: vec![],
            numbers: vec![],
        })
    };
    everyone::each(&in_the_program(system)?, read).into_iter().collect()
}

fn is_license(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    pattern!(r"(?i)^(.*[-_.])?(un)?(licen[cs]e|copying|copyright|notice)([-_.].*)?$").is_match(name)
}

/// The files with a license, and the comments in the code that have one of their own.
fn notices(folder: &Path, files: &mut Vec<String>, comments: &mut Vec<String>) -> Result<()> {
    let mut all = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    all.sort_by_key(fs::DirEntry::file_name);
    let (folders, inside): (Vec<_>, Vec<_>) = all.into_iter().partition(|it| it.path().is_dir());
    for path in inside.iter().map(fs::DirEntry::path) {
        let kind = path.extension().and_then(|kind| kind.to_str()).unwrap_or_default();
        if is_license(&path) && !NOT_A_TEXT.contains(&kind.to_lowercase().as_str()) {
            files.push(text::read(&path)?);
        } else if CODE.contains(&kind) {
            comments.extend(licenses_in_comments(&text::read(&path)?));
        }
    }
    for it in folders {
        let is_aside = it.file_name().to_str().is_some_and(|name| ASIDE.contains(&name));
        if !is_aside && it.file_type()?.is_dir() {
            notices(&it.path(), files, comments)?;
        }
    }
    Ok(())
}

fn licenses_in_comments(code: &str) -> Vec<String> {
    if !code.contains("opyright") {
        return vec![];
    }
    let comments = pattern!(r"(?m)/\*[\s\S]*?\*/|(?:^[ \t]*//.*\n)+").find_iter(code).map(|it| it.as_str());
    let has_one = |text: &&str| grants(text) && pattern!("(?i)copyright").is_match(text);
    // Without what makes it a comment.
    let sign = pattern!(r"^\s*(/\*+|\*+/|\*|//[/!]?)? ?(// ?)?|\s*\*+/\s*$");
    let bare = |text: &str| {
        let lines: Vec<_> = text::lines(text).map(|line| sign.replace_all(line, "")).collect();
        lines.join("\n").trim_end_matches('\n').to_owned()
    };
    comments.filter(has_one).map(bare).collect()
}

/// Rust's own library is in every program too. It comes with a page that has all of this.
pub fn crates_of_rust() -> Result<Vec<Crate>> {
    let root = said("rustc", &["--print", "sysroot"])?;
    let folder = Path::new(root.trim()).join("share/doc/rust");
    let page = text::read(&folder.join("COPYRIGHT-library.html"))?;
    let (own, others) = page.split_once("<h3>").context(LOOKS_DIFFERENT)?;
    let version = said("rustc", &["--version"])?;
    let version =
        pattern!(r"\d+\.\d+\.\d+").find(&version).context("rustc doesn't say its version")?.as_str();

    let owners = pattern!("(?s)<p><b>Copyright:</b>(.*?)</p>").captures_iter(own).map(|it| clean(&it[1]));
    let mut copyrights: Vec<String> = Vec::new();
    for owner in owners.map(|owner| format!("Copyright {owner}")) {
        if !copyrights.contains(&owner) {
            copyrights.push(owner);
        }
    }
    ensure!(!copyrights.is_empty(), LOOKS_DIFFERENT);
    let text = |name| standard_text(name).with_context(|| format!("there's no text for {name}"));
    let mut texts = vec![text("MIT")?, text("Apache-2.0")?];
    // Parts of it have another license as well, and their texts are beside the page.
    let parts = pattern!(r"<b>License:</b>\s*(.*?)</p>").captures_iter(own);
    let names: BTreeSet<_> = parts
        .flat_map(|it| {
            pattern!(r"[\w.-]+").find_iter(it.get(1).map_or("", |it| it.as_str())).map(|it| it.as_str())
        })
        .collect();
    for name in names.into_iter().filter(|name| !["MIT", "Apache-2.0"].contains(name)) {
        let file = folder.join("licenses").join(format!("{name}.txt"));
        if file.exists() {
            texts.push(text::read(&file)?);
        }
    }
    let mut all = vec![Crate {
        name: "The Rust standard library".into(),
        version: version.into(),
        license: "MIT OR Apache-2.0".into(),
        authors: String::new(),
        files: texts.len(),
        texts,
        copyrights,
        numbers: vec![],
    }];
    for part in others.split("<h3>") {
        let (title, rest) = part.split_once("</h3>").context(LOOKS_DIFFERENT)?;
        let title = clean(title);
        let title = pattern!(r"^\W*(.+?)-(\d+\.\d+.*)$").captures(&title).context(LOOKS_DIFFERENT)?;
        let says = |what: &str| {
            let mut all = pattern!(r"(?s)<b>(\w+):</b>(.*?)</p>").captures_iter(rest);
            all.find(|it| &it[1] == what).map(|it| clean(&it[2])).unwrap_or_default()
        };
        let texts: Vec<_> =
            pattern!("(?s)<pre>(.*?)</pre>").captures_iter(rest).map(|it| unescaped(&it[1])).collect();
        all.push(Crate {
            name: title[1].into(),
            version: title[2].into(),
            license: says("License"),
            authors: says("Authors"),
            files: texts.len(),
            texts,
            copyrights: vec![],
            numbers: vec![],
        });
    }
    ensure!(all.len() > 1, LOOKS_DIFFERENT);
    Ok(all)
}

const LOOKS_DIFFERENT: &str = "Rust's page about its licenses looks different now: COPYRIGHT-library.html";

/// The text of a piece of HTML.
fn clean(html: &str) -> String {
    unescaped(&pattern!("<[^>]*>").replace_all(html, "")).trim().to_owned()
}

fn unescaped(html: &str) -> String {
    let named = html.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
    let numbers = pattern!(r"&#(\d+);").replace_all(&named, |it: &regex::Captures| {
        it[1].parse().ok().and_then(char::from_u32).unwrap_or('\u{fffd}').to_string()
    });
    numbers.replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_license_has_many_names() {
        for name in ["LICENSE", "license-mit", "UNLICENSE", "LICENCE.txt", "COPYING", "third.NOTICE.md"] {
            assert!(is_license(Path::new(name)), "{name}");
        }
        for name in ["licensed.rs", "README.md", "relicense"] {
            assert!(!is_license(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_comment_can_have_a_license_of_its_own() {
        let code = "/*\n * Copyright 2020 Somebody\n * Permission is hereby granted\n */\nfn it() {}\n// Copyright is a word\n";
        assert_eq!(licenses_in_comments(code), ["\nCopyright 2020 Somebody\nPermission is hereby granted"]);
        let code = "fn it() {}\n  // Copyright 2020 Somebody\n  // Licensed under the MIT license\n";
        assert_eq!(licenses_in_comments(code), ["Copyright 2020 Somebody\nLicensed under the MIT license"]);
    }

    #[test]
    fn html_becomes_text() {
        assert_eq!(clean(" <b>It&#39;s</b> &lt;fine&gt; &amp;#39; "), "It's <fine> &#39;");
    }
}
