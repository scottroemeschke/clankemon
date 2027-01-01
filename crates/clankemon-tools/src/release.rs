//! Makes a version, or checks one. Nothing here pushes: pushing the tag is what releases it.

use std::{fmt, fs, path::PathBuf, process::Command, str::FromStr};

use anyhow::{Context as _, Error, Result, ensure};

use crate::project;

pub fn run(args: &[&str]) -> Result<()> {
    let it = Project(project());
    match args {
        ["--check", tag] => it.check(tag),
        ["--notes", tag] => {
            println!("{}", it.page(tag.trim_start_matches('v').parse()?)?);
            Ok(())
        }
        [version] if !version.starts_with('-') => it.make(version.trim_start_matches('v').parse()?),
        _ => anyhow::bail!("a version such as 1.2.0 or 1.2.0-beta.1, or --check or --notes with a tag"),
    }
}

/// 1.2.0, or 1.2.0-beta.1, which comes before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    numbers: [u32; 3],
    stage: Stage,
}

/// In the order in which they come. By the alphabet, a prealpha would be newer than a beta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Prealpha(u32),
    Alpha(u32),
    Beta(u32),
    /// A release candidate: the version itself, if nobody finds something.
    Rc(u32),
    Final,
}

impl Stage {
    fn read(text: &str) -> Option<Self> {
        let (name, number) = text.split_once('.')?;
        let number = number.parse().ok().filter(|it| *it > 0)?;
        Some(match name {
            "prealpha" => Self::Prealpha(number),
            "alpha" => Self::Alpha(number),
            "beta" => Self::Beta(number),
            "rc" => Self::Rc(number),
            _ => return None,
        })
    }
}

impl FromStr for Version {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let read = || {
            let (numbers, stage) = match text.split_once('-') {
                Some((numbers, stage)) => (numbers, Stage::read(stage)?),
                None => (text, Stage::Final),
            };
            let numbers: Vec<_> = numbers.split('.').map(|it| it.parse().ok()).collect::<Option<_>>()?;
            let version = Self { numbers: numbers.try_into().ok()?, stage };
            // Not `01.2.0`, for example.
            (version.to_string() == text).then_some(version)
        };
        read().with_context(|| {
            format!("\"{text}\" has to look like 1.2.0, or like 1.2.0-prealpha.1, -alpha.1, -beta.1 or -rc.1")
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [large, middle, small] = self.numbers;
        write!(f, "{large}.{middle}.{small}")?;
        match self.stage {
            Stage::Prealpha(number) => write!(f, "-prealpha.{number}"),
            Stage::Alpha(number) => write!(f, "-alpha.{number}"),
            Stage::Beta(number) => write!(f, "-beta.{number}"),
            Stage::Rc(number) => write!(f, "-rc.{number}"),
            Stage::Final => Ok(()),
        }
    }
}

struct Project(PathBuf);

impl Project {
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn read(&self, name: &str) -> Result<String> {
        fs::read_to_string(self.file(name)).with_context(|| name.to_owned())
    }

    /// Whether it worked, and what it said.
    fn asked_git(&self, args: &[&str]) -> Result<(bool, String)> {
        let done = Command::new("git").args(args).current_dir(&self.0).output().context("git")?;
        let said = if done.status.success() { done.stdout } else { done.stderr };
        Ok((done.status.success(), String::from_utf8_lossy(&said).trim().to_owned()))
    }

    fn git(&self, args: &[&str]) -> Result<String> {
        let (worked, said) = self.asked_git(args)?;
        ensure!(worked, "git {}: {said}", args.join(" "));
        Ok(said)
    }

    /// The one in Cargo.toml.
    fn version(&self) -> Result<Version> {
        let cargo = self.read("Cargo.toml")?;
        let (_, rest) =
            cargo.split_once(IN_CARGO).context("Cargo.toml has no version where it used to be")?;
        rest.split('"').next().unwrap_or_default().parse()
    }

    /// What CHANGELOG.md says about it. A prerelease has what's collected so far.
    fn notes(&self, version: Version) -> Result<String> {
        let name = match version.stage {
            Stage::Final => version.to_string(),
            _ => "Unreleased".into(),
        };
        section(&self.read("CHANGELOG.md")?, &name)
            .with_context(|| format!("CHANGELOG.md says nothing under \"{name}\""))
    }

    /// The whole text of its page at GitHub: how finished it is, which file is for whom, and what's new.
    fn page(&self, version: Version) -> Result<String> {
        let early = match version.stage {
            Stage::Prealpha(_) => {
                "**A prealpha: the very first ones to try, for the brave.** Much of it has only been seen on one computer, \
                 so expect things that break. [Tell us what does](ISSUES)."
            }
            Stage::Alpha(_) => {
                "**An alpha, for trying it early.** Things are missing, and some will break. [Tell us](ISSUES)."
            }
            Stage::Beta(_) => {
                "**A beta.** Everything should be there. If something doesn't work, use *Feedback* in the program, or \
                 [tell us here](ISSUES)."
            }
            Stage::Rc(_) => {
                "**A release candidate.** If nobody finds something, this becomes the version. [Did you?](ISSUES)"
            }
            Stage::Final => "",
        };
        let page = PAGE.replace("EARLY", early);
        let page = page.replace("ISSUES", &format!("{AT_GITHUB}/issues"));
        let page = page.replace("DOCS", &format!("{AT_GITHUB}/blob/v{version}/docs/program"));
        let page = page.replace("VERSION", &version.to_string());
        // Last, so that nothing in them gets replaced.
        Ok(page.replace("NEW", &self.notes(version)?).trim().to_owned())
    }

    fn check(&self, tag: &str) -> Result<()> {
        let version: Version = tag.strip_prefix('v').context("a tag starts with v")?.parse()?;
        let now = self.version()?;
        ensure!(now == version, "Cargo.toml says {now}, but the tag is {tag}");
        let commit = format!("refs/tags/{tag}^{{commit}}");
        let (is_on_main, _) =
            self.asked_git(&["merge-base", "--is-ancestor", &commit, "refs/remotes/origin/main"])?;
        ensure!(is_on_main, "{tag} isn't on main at GitHub");
        self.notes(version).map(|_| ())
    }

    fn make(&self, version: Version) -> Result<()> {
        let (tag, now) = (format!("v{version}"), self.version()?);
        let is_final = version.stage == Stage::Final;
        ensure!(self.git(&["branch", "--show-current"])? == "main", "releases are made on main");
        ensure!(self.git(&["status", "--porcelain"])?.is_empty(), "there are changes that aren't committed");
        self.git(&["fetch", "--quiet", "--tags", "origin", "main"])?;
        let (has_all, _) = self.asked_git(&["merge-base", "--is-ancestor", "origin/main", "HEAD"])?;
        ensure!(has_all, "GitHub has something that you don't: git pull");
        ensure!(self.git(&["tag", "--list", &tag])?.is_empty(), "{tag} is there already");
        // Before the first version, Cargo.toml already says which one it'll be, and nobody has that yet.
        let is_out = !self.git(&["tag", "--list", &format!("v{now}")])?.is_empty();
        ensure!(version >= now || !is_out, "{version} is older than {now}");
        ensure!(
            !is_final || !self.read("README.md")?.contains("<address>"),
            "README.md still has <address> in it: docs/program/releasing.md says what goes there"
        );
        let log = self.read("CHANGELOG.md")?;
        ensure!(section(&log, "Unreleased").is_some(), "CHANGELOG.md says nothing under \"Unreleased\"");

        let cargo = self.read("Cargo.toml")?;
        let changed = cargo.replacen(&format!("{IN_CARGO}{now}\""), &format!("{IN_CARGO}{version}\""), 1);
        fs::write(self.file("Cargo.toml"), changed)?;
        fs::write(self.file("Cargo.lock"), locked(&self.read("Cargo.lock")?, &self.crates()?, version))?;
        let site = self.read(SITE)?;
        let (before, rest) = site.split_once(IN_SITE).with_context(|| format!("{SITE} has no version"))?;
        let (_, after) =
            rest.split_once('\'').with_context(|| format!("the version in {SITE} has no end"))?;
        fs::write(self.file(SITE), format!("{before}{IN_SITE}{version}'{after}"))?;
        if is_final {
            let today = jiff::ZonedDateTime::now().strftime("%B %-d, %Y").to_string();
            let head = format!("\n## Unreleased\n\n## {version} ({today})\n");
            fs::write(self.file("CHANGELOG.md"), log.replacen("\n## Unreleased\n", &head, 1))?;
        }
        let has_changes = !self.git(&["status", "--porcelain"])?.is_empty();
        let message = format!("Version {version}");
        if has_changes {
            self.git(&["commit", "--quiet", "--all", "--message", &message])?;
        }
        self.git(&["tag", "--annotate", &tag, "--message", &message])?;
        let back = if has_changes { " && git reset --keep HEAD~1" } else { "" };
        println!(
            "{tag} is made, but only here. This releases it:

  git push --atomic origin main {tag}

And this takes it back, as long as you haven't pushed:

  git tag -d {tag}{back}"
        );
        Ok(())
    }

    fn crates(&self) -> Result<Vec<String>> {
        let folders = fs::read_dir(self.file("crates"))?;
        Ok(folders.flatten().filter_map(|it| it.file_name().into_string().ok()).collect())
    }
}

const AT_GITHUB: &str = "https://github.com/scottroemeschke/clankemon";

/// The names of the files are those that .github/workflows/release.yml makes.
const PAGE: &str = "EARLY

## Which file is for you

| Your computer | File | The first start |
|---|---|---|
| **Windows 10 or 11** | `Clankemon-Setup-VERSION.exe` | Run it. Windows doesn't know us: *More info*, then *Run anyway* |
| **Mac with Apple's chip,** macOS 13 or newer | `Clankemon-VERSION-mac-arm64.zip` | [Move it to *Applications* first](DOCS/mac.md#downloading-it), then allow it in the settings |
| **Linux,** x86-64, with X11 or XWayland | `Clankemon-VERSION-linux-x86_64.tar.gz` | Unpack it, and run `./install.sh` in it |
| **Anything else** | *Source code* | [Build it yourself](DOCS/installing.md), with one command |

**None of them has a paid signature,** so your system warns you. GitHub built each one from the code of this version, \
and you can check that: `gh attestation verify <file> --repo scottroemeschke/clankemon`

**Then connect your coding agent** in the first start. Your clankemon stay when you update.

## What's new

NEW";

const IN_CARGO: &str = "[workspace.package]\nversion = \"";

/// The website's buttons download this version.
const SITE: &str = "site/index.html";
const IN_SITE: &str = "\n  version: '";

/// The new version for each of our own crates. They're in there as `name = "…"`, and then `version = "…"`.
fn locked(lock: &str, ours: &[String], version: Version) -> String {
    let mut is_ours = false;
    let mut all = String::new();
    for line in lock.split_inclusive('\n') {
        if is_ours && line.starts_with("version = ") {
            all += &format!("version = \"{version}\"\n");
        } else {
            all += line;
        }
        let name = line.strip_prefix("name = \"").and_then(|rest| rest.split('"').next());
        is_ours = name.is_some_and(|name| ours.iter().any(|it| it == name));
    }
    all
}

/// What's below `## name`, up to the next one. There can be a date after the name.
fn section(log: &str, name: &str) -> Option<String> {
    let is_it = |line: &&str| {
        line.strip_prefix("## ")
            .and_then(|title| title.strip_prefix(name))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    let below =
        log.lines().skip_while(|line| !is_it(line)).skip(1).take_while(|line| !line.starts_with("## "));
    let text = below.collect::<Vec<_>>().join("\n").trim().to_owned();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prerelease_comes_before_its_version() {
        let all = [
            "1.2.0-prealpha.1",
            "1.2.0-alpha.1",
            "1.2.0-beta.3",
            "1.2.0-rc.2",
            "1.2.0-rc.10",
            "1.2.0",
            "1.10.0-prealpha.1",
        ]
        .map(|it| it.parse::<Version>().unwrap());
        assert!(all.is_sorted());
        for wrong in [
            "1.2",
            "01.2.0",
            "1.2.0-rc.0",
            "1.2.0-beta",
            "1.2.0-gamma.1",
            "1.2.0-beta.01",
            "v1.2.0",
            "1.2.0.1",
            "+1.2.0",
            "",
        ] {
            assert!(wrong.parse::<Version>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_notes_end_at_the_next_version() {
        let log =
            "# Log\n\n## Unreleased\n\n## 1.2.0 (May 1, 2026)\n\n- One\n\n- Two\n\n## 1.2.0-rc.1\n\n- Old\n";
        assert_eq!(section(log, "1.2.0").unwrap(), "- One\n\n- Two");
        assert_eq!(section(log, "Unreleased"), None);
        assert_eq!(section(log, "1.2"), None);
    }

    #[test]
    fn only_our_crates_get_the_version() {
        let lock = "[[package]]\nname = \"ours\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"other\"\nversion = \"0.1.0\"\n";
        let new = locked(lock, &["ours".into()], "2.0.0".parse().unwrap());
        assert_eq!(new, lock.replacen("0.1.0", "2.0.0", 1));
    }

    #[test]
    fn the_website_downloads_the_files_of_a_release() {
        let site = Project(project()).read(SITE).unwrap();
        assert_eq!(site.matches(IN_SITE).count(), 1);
        let names: Vec<_> = PAGE.split('`').filter(|it| it.starts_with("Clankemon-")).collect();
        assert_eq!(names.len(), 3);
        for name in names {
            assert!(site.contains(&name.replace("VERSION", "${SITE.version}")), "{SITE} doesn't have {name}");
        }
    }

    #[test]
    fn a_release_only_changes_what_it_should() {
        let folder = std::env::temp_dir().join(format!("clankemon-release-{}", std::process::id()));
        let (origin, here) = (folder.join("origin"), Project(folder.join("here")));
        fs::create_dir_all(&here.0).unwrap();
        fs::create_dir_all(here.file("crates/ours")).unwrap();
        let write = |name: &str, text: &str| fs::write(here.file(name), text).unwrap();
        write("Cargo.toml", "[workspace.package]\nversion = \"0.1.0\"\n");
        write("Cargo.lock", "name = \"ours\"\nversion = \"0.1.0\"\n");
        write("CHANGELOG.md", "# Log\n\n## Unreleased\n\n- New `DOCS_VERSION`\n");
        write("README.md", "Hello\n");
        write("crates/ours/it", "");
        fs::create_dir_all(here.file("site")).unwrap();
        write(SITE, "{\n  version: '0.0.9',   // this one\n}\n");
        here.git(&["init", "--quiet", "--initial-branch", "main"]).unwrap();
        for (key, value) in [
            ("user.name", "Somebody"),
            ("user.email", "somebody@example.com"),
            ("commit.gpgsign", "false"),
            ("tag.gpgsign", "false"),
        ] {
            here.git(&["config", key, value]).unwrap();
        }
        here.git(&["add", "."]).unwrap();
        here.git(&["commit", "--quiet", "--message", "One"]).unwrap();
        here.git(&["clone", "--quiet", "--bare", ".", origin.to_str().unwrap()]).unwrap();
        here.git(&["remote", "add", "origin", origin.to_str().unwrap()]).unwrap();

        here.make("0.1.0-prealpha.1".parse().unwrap()).expect("nobody has 0.1.0 yet");
        assert_eq!(here.version().unwrap().to_string(), "0.1.0-prealpha.1");
        here.make("0.2.0-rc.1".parse().unwrap()).unwrap();
        assert!(!here.read("CHANGELOG.md").unwrap().contains("0.2.0"));
        assert!(here.make("0.1.0".parse().unwrap()).is_err(), "older");
        assert!(here.make("0.2.0-beta.4".parse().unwrap()).is_err(), "a beta comes before");
        let page = here.page("0.2.0-rc.1".parse().unwrap()).unwrap();
        assert!(
            page.starts_with("**A release candidate.**")
                && page.ends_with("## What's new\n\n- New `DOCS_VERSION`"),
            "{page}"
        );
        assert!(page.contains("`Clankemon-Setup-0.2.0-rc.1.exe`"), "{page}");
        here.make("0.2.0".parse().unwrap()).unwrap();
        assert_eq!(here.version().unwrap().to_string(), "0.2.0");
        assert!(here.read("Cargo.lock").unwrap().contains("0.2.0"));
        assert_eq!(here.read(SITE).unwrap(), "{\n  version: '0.2.0',   // this one\n}\n");
        assert_eq!(here.notes("0.2.0".parse().unwrap()).unwrap(), "- New `DOCS_VERSION`");
        assert!(here.page("0.2.0".parse().unwrap()).unwrap().starts_with("## Which file"));
        assert!(here.check("v0.2.0").unwrap_err().to_string().contains("isn't on main"));
        here.git(&["push", "--quiet", "origin", "main"]).unwrap();
        here.git(&["fetch", "--quiet", "origin"]).unwrap();
        here.check("v0.2.0").unwrap();
        assert!(here.check("v0.2.0-rc.1").is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
