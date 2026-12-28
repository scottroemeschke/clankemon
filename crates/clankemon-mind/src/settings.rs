//! Which AI is used, in `ai.toml`, and the keys. They're encrypted in `keys.toml`, where the system can do that. Whoever
//! wants to can write a key into `.env` instead, and it's never written there by us. Where the system can't encrypt,
//! `.env` is where we save it, too. All of them are in one folder.

use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Write as _},
    path::Path,
};

use anyhow::{Context as _, Result, anyhow};
use clankemon_events::log;
use serde::{Deserialize, Serialize};

use crate::{
    service::{Compatible, Key, OpenRouter, Service},
    spent::{Limit, Per},
    vault,
};

/// Where Ollama is. LM Studio has 1234 instead.
const LOCAL: &str = "http://localhost:11434/v1";
const FILE: &str = "ai.toml";
const KEYS: &str = ".env";
const LOCKED: &str = "keys.toml";
const OPENROUTER_KEY: &str = "OPENROUTER_API_KEY";
const COMPATIBLE_KEY: &str = "COMPATIBLE_API_KEY";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Uses {
    /// You turned AI off.
    Nothing,
    /// Nothing is sent before it has a key.
    #[default]
    #[serde(rename = "openrouter")]
    OpenRouter,
    /// A model on your own computer, such as with Ollama.
    Local,
    /// Any other address.
    Compatible,
}

/// It remembers all ways to connect, so you can switch between them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub uses: Uses,
    pub openrouter: OpenRouter,
    pub local: Compatible,
    pub compatible: Compatible,
    pub limit: Limit,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            uses: Uses::default(),
            openrouter: OpenRouter::default(),
            local: Compatible { url: LOCAL.into(), ..Default::default() },
            compatible: Compatible::default(),
            limit: Limit { dollars: Some(1.0), per: Per::Month },
        }
    }
}

impl Settings {
    /// From files that may not be there yet.
    pub fn load(home: &Path) -> Result<Self> {
        let text = read(&home.join(FILE))?;
        // Only the message: the complete error would show the line.
        let mut settings: Self =
            toml::from_str(&text).map_err(|e| anyhow!("{FILE} has a mistake: {}", e.message()))?;
        let keys = Keys::load(home)?;
        settings.openrouter.key = keys.get(OPENROUTER_KEY);
        settings.compatible.key = keys.get(COMPATIBLE_KEY);
        Ok(settings)
    }

    pub fn save(&self, home: &Path) -> Result<()> {
        fs::create_dir_all(home).with_context(|| format!("can't create {}", home.display()))?;
        let mut keys = Keys::load(home)?;
        keys.set(OPENROUTER_KEY, self.openrouter.key.as_ref());
        keys.set(COMPATIBLE_KEY, self.compatible.key.as_ref());
        keys.save(home)?;
        write(home, FILE, &toml::to_string(self)?)
    }

    /// Nothing, as long as something is missing.
    pub fn service(&self) -> Option<Service> {
        match self.uses {
            Uses::Nothing => None,
            Uses::OpenRouter => {
                self.openrouter.key.as_ref().map(|_| Service::OpenRouter(self.openrouter.clone()))
            }
            Uses::Local => Some(&self.local).filter(|l| l.is_complete()).cloned().map(Service::Compatible),
            Uses::Compatible => {
                Some(&self.compatible).filter(|c| c.is_complete()).cloned().map(Service::Compatible)
            }
        }
    }
}

/// The keys in both files, as they're saved.
#[derive(Clone, Default, PartialEq)]
struct Keys {
    /// `.env`. Lines that aren't ours stay as they are.
    plain: String,
    /// By name, and encrypted.
    locked: BTreeMap<String, String>,
}

impl Keys {
    fn load(home: &Path) -> Result<Self> {
        // A broken file is like no file: then it asks for the key again.
        let locked = toml::from_str(&read(&home.join(LOCKED))?).unwrap_or_else(|_| {
            log::warn("ai", format_args!("{LOCKED} is broken, so there's no key"));
            BTreeMap::new()
        });
        Ok(Self { plain: read(&home.join(KEYS))?, locked })
    }

    /// One that you typed into the window comes before one in `.env`.
    fn get(&self, name: &str) -> Option<Key> {
        let locked = self.locked.get(name).and_then(|locked| {
            let key = vault::unlock(locked);
            if key.is_none() {
                log::warn("ai", "the system doesn't decrypt a key. Is it from another computer?");
            }
            key
        });
        locked.and_then(|key| Key::new(&key)).or_else(|| find(&self.plain, name))
    }

    fn set(&mut self, name: &str, key: Option<&Key>) {
        if self.get(name).as_ref() == key {
            return;
        }
        let locked = key.and_then(|key| vault::lock(key.reveal()));
        // The old one in `.env` has to go, or it would come back.
        self.plain = with(&self.plain, name, key.filter(|_| locked.is_none()));
        self.locked.remove(name);
        self.locked.extend(locked.map(|locked| (name.to_string(), locked)));
    }

    fn save(&self, home: &Path) -> Result<()> {
        let old = Self::load(home)?;
        if self.locked != old.locked {
            write(home, LOCKED, &toml::to_string(&self.locked)?)?;
        }
        if self.plain != old.plain {
            write(home, KEYS, &self.plain)?;
        }
        Ok(())
    }
}

fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        text => text.with_context(|| format!("can't read {}", path.display())),
    }
}

/// Writes a new file next to it first, so there's never half of one. Only you can read it.
fn write(home: &Path, name: &str, text: &str) -> Result<()> {
    let (path, new) = (home.join(name), home.join(format!("{name}.new")));
    let save = || {
        _ = fs::remove_file(&new);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, &path)
    };
    save().with_context(|| format!("can't write {}", path.display()))
}

fn value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (found, value) = line.trim().trim_start_matches("export ").split_once('=')?;
    (found.trim() == name).then(|| value.trim().trim_matches(['"', '\'']))
}

fn find(text: &str, name: &str) -> Option<Key> {
    text.lines().find_map(|line| value(line, name)).and_then(Key::new)
}

fn with(text: &str, name: &str, key: Option<&Key>) -> String {
    let new = key.map(|key| format!("{name}={}", key.reveal()));
    let mut lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| value(l, name).is_some());
    lines.retain(|l| value(l, name).is_none());
    if let Some(new) = &new {
        lines.insert(at.unwrap_or(lines.len()), new);
    }
    lines.iter().map(|l| format!("{l}\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let home = std::env::temp_dir().join(format!("clankemon-mind-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&home);
        home
    }

    #[test]
    fn settings_come_back_as_they_were_saved_and_keys_are_encrypted_where_possible() {
        let home = folder("save");
        assert_eq!(Settings::load(&home).unwrap(), Settings::default());
        assert_eq!(Settings::default().service(), None, "nothing is sent before you choose");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join(".env"), "# mine\nOTHER=1\nexport OPENROUTER_API_KEY=\"old\"\nLAST=2\n").unwrap();
        let mut settings = Settings::load(&home).unwrap();
        assert_eq!(settings.openrouter.key, Key::new("old"));
        settings.uses = Uses::Compatible;
        settings.openrouter.key = Key::new("new-key-1");
        settings.compatible.key = Key::new("home-key-2");
        settings.compatible.url = "https://example.com/v1".into();
        settings.compatible.model = "small".into();
        settings.limit = Limit { dollars: None, per: Per::Week };
        settings.save(&home).unwrap();
        assert_eq!(Settings::load(&home).unwrap(), settings);
        assert!(matches!(settings.service(), Some(Service::Compatible(_))));
        let env = fs::read_to_string(home.join(".env")).unwrap();
        if cfg!(any(windows, target_os = "macos", target_os = "linux")) {
            assert_eq!(env, "# mine\nOTHER=1\nLAST=2\n", "the old key is gone, too");
            let locked = fs::read_to_string(home.join("keys.toml")).unwrap();
            assert!(locked.contains("OPENROUTER_API_KEY") && !locked.contains("-key-"), "{locked}");
        } else {
            assert_eq!(
                env,
                "# mine\nOTHER=1\nOPENROUTER_API_KEY=new-key-1\nLAST=2\nCOMPATIBLE_API_KEY=home-key-2\n"
            );
        }
        let toml = fs::read_to_string(home.join("ai.toml")).unwrap();
        assert!(!toml.contains("key"), "{toml}");

        settings.openrouter.key = None;
        settings.save(&home).unwrap();
        assert_eq!(Settings::load(&home).unwrap().openrouter.key, None, "a key can be removed");
        #[cfg(unix)]
        for name in [".env", "ai.toml"] {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(home.join(name)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "only you can read {name}");
        }
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_key_that_you_wrote_into_env_yourself_stays_there() {
        let home = folder("own");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join(".env"), "OPENROUTER_API_KEY=mine\n").unwrap();
        fs::write(home.join("keys.toml"), "OPENROUTER_API_KEY = \"from another computer\"").unwrap();
        let mut settings = Settings::load(&home).unwrap();
        assert_eq!(settings.openrouter.key, Key::new("mine"));
        settings.uses = Uses::Nothing;
        settings.save(&home).unwrap();
        assert_eq!(fs::read_to_string(home.join(".env")).unwrap(), "OPENROUTER_API_KEY=mine\n");
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn who_already_has_another_model_keeps_it() {
        let home = folder("keeps");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("ai.toml"), "[openrouter]\ndecides = \"typesafe/jev-1.16\"\n").unwrap();
        let settings = Settings::load(&home).unwrap();
        assert_eq!(settings.openrouter.decides, "typesafe/jev-1.16");
        assert_ne!(settings.openrouter.decides, Settings::default().openrouter.decides);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_mistake_in_the_file_is_reported_without_its_content() {
        let home = folder("mistake");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("ai.toml"), "uses = \"open_router\"\nkey = sk-secret").unwrap();
        let error = format!("{:#}", Settings::load(&home).unwrap_err());
        assert!(error.contains("ai.toml has a mistake") && !error.contains("sk-secret"), "{error}");
        fs::remove_dir_all(&home).unwrap();
    }
}
