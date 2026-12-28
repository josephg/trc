//! `.cargo/config.toml` in the folder of the command, in those above it and at home, and the variables that say the
//! same. The nearest file wins; lists are joined.
use crate::document::{Document, Item, Table, Value};
use crate::error::{fail, Result};
use crate::platform::{Cfg, Condition, Target};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The variables of the process, or of a test.
pub type Environment = BTreeMap<String, String>;

pub struct Config {
    /// The nearest first.
    files: Vec<Rc<Document>>,
    pub environment: Environment,
    /// Where cargo has what it downloads.
    pub home: PathBuf,
    /// Where the command was typed.
    pub here: PathBuf,
}
/// What changes a build and is not done here. All else that is not read below says how things are fetched or shown,
/// or is not known to a stable cargo either.
const NOT_YET: [(&str, &str); 6] = [
    ("", "source"),
    ("", "patch"),
    ("", "paths"),
    ("", "include"),
    ("resolver", "lockfile-path"),
    ("build", "build-dir"),
];
const OF_TARGET: [&str; 4] = ["linker", "runner", "rustflags", "rustdocflags"];

impl Config {
    pub fn read(here: &Path, environment: Environment) -> Result<Config> {
        let home = match (environment.get("CARGO_HOME"), environment.get("HOME")) {
            (Some(home), _) if !home.is_empty() => here.join(home),
            (_, Some(home)) => Path::new(home).join(".cargo"),
            _ => fail!("neither CARGO_HOME nor HOME is set"),
        };
        let folders = here
            .ancestors()
            .map(|a| a.join(".cargo"))
            .filter(|f| *f != home)
            .chain([home.clone()]);
        let mut files = vec![];
        for folder in folders {
            // The name without an ending is the older one, and wins if both are there.
            if let Some(path) = ["config", "config.toml"].iter().map(|n| folder.join(n)).find(|p| p.is_file()) {
                files.push(Document::read(&path)?);
            }
        }
        let config = Config { files, environment, home, here: here.into() };
        for file in &config.files {
            config.check(file)?;
        }
        Ok(config)
    }
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|f| f.path.as_path())
    }
    /// Else the build would be another one than that of cargo.
    fn check(&self, file: &Document) -> Result<()> {
        for (table, key) in NOT_YET {
            let place = if table.is_empty() {
                Some(file.root())
            } else {
                file.root().table(table)?
            };
            if let Some(item) = place.as_ref().and_then(|p| p.either(key)) {
                fail!(
                    "{}: `{}` is not supported yet",
                    file.root().place(item),
                    [table, key].join(".").trim_matches('.')
                );
            }
        }
        Ok(())
    }
    fn variable(&self, path: &[&str]) -> Option<&str> {
        let name = path.join("_").to_uppercase().replace(['-', '.'], "_");
        self.environment.get(&format!("CARGO_{name}")).map(String::as_str)
    }
    /// The tables at `path`, each with its file, the nearest first.
    pub fn tables(&self, path: &[&str]) -> Result<Vec<Table<'_>>> {
        let mut l = vec![];
        for file in &self.files {
            let mut table = Some(file.root());
            for key in path {
                table = match table {
                    Some(t) => t.table(key)?,
                    None => None,
                };
            }
            l.extend(table);
        }
        Ok(l)
    }
    /// A path, as written from the folder that has `.cargo`, or from here if a variable says it.
    fn path(&self, path: &[&str], key: &str) -> Result<Option<PathBuf>> {
        if let Some(v) = self.variable(&[path, &[key]].concat()) {
            return Ok(Some(self.here.join(v)));
        }
        for t in self.tables(path)? {
            if let Some(v) = t.text(key)? {
                return Ok(Some(base(t.file).join(v)));
            }
        }
        Ok(None)
    }
    pub fn target_dir(&self) -> Result<Option<PathBuf>> {
        if let Some(v) = self.environment.get("CARGO_TARGET_DIR").filter(|v| !v.is_empty()) {
            return Ok(Some(self.here.join(v)));
        }
        self.path(&["build"], "target-dir")
    }
    /// `build.target`, if it is one.
    pub fn target(&self) -> Result<Option<String>> {
        if let Some(v) = self.variable(&["build", "target"]) {
            return Ok(Some(v.into()));
        }
        for t in self.tables(&["build"])? {
            match t.get("target") {
                Some(Item { value: Value::List(l), .. }) if l.len() != 1 => fail!("several targets are not supported"),
                Some(Item { value: Value::List(_), .. }) => return Ok(t.texts("target")?.and_then(|mut l| l.pop())),
                Some(_) => return Ok(t.text("target")?.map(str::to_string)),
                None => {}
            }
        }
        Ok(None)
    }
    pub fn incremental(&self) -> Result<Option<bool>> {
        if let Some(v) = self.environment.get("CARGO_INCREMENTAL") {
            return Ok(Some(v == "1"));
        }
        if let Some(v) = self.variable(&["build", "incremental"]) {
            return Ok(Some(v == "true"));
        }
        for t in self.tables(&["build"])? {
            if let Some(v) = t.truth("incremental")? {
                return Ok(Some(v));
            }
        }
        // Machines that build each thing once.
        Ok((self.environment.contains_key("CI") || self.environment.contains_key("TF_BUILD")).then_some(false))
    }
    /// A list of words, or one string of them, from all files: the nearest last.
    fn words(&self, path: &[&str], key: &str) -> Result<Vec<String>> {
        let mut l = vec![];
        for t in self.tables(path)?.iter().rev() {
            l.extend(words_of(t, key)?);
        }
        if let Some(v) = self.variable(&[path, &[key]].concat()) {
            l.extend(v.split_whitespace().map(str::to_string));
        }
        Ok(l)
    }
    /// The conditions of `[target.'cfg(..)']` that hold.
    fn conditions(&self, cfg: &[Cfg]) -> Result<Vec<String>> {
        let mut l = std::collections::BTreeSet::new();
        for t in self.tables(&["target"])? {
            for name in t.map.keys().filter(|n| n.starts_with("cfg(")) {
                let there = Target {
                    triple: String::new(),
                    cfg: cfg.to_vec(),
                    libraries: PathBuf::new(),
                    flags: vec![],
                    linker: None,
                    runner: None,
                };
                if Condition::parse(name)?.holds(&there) {
                    l.insert(name.clone());
                }
            }
        }
        Ok(l.into_iter().collect())
    }
    /// The flags for the compiler: of the variables, else of the target, else of `build`.
    pub fn flags(&self, triple: &str, cfg: &[Cfg]) -> Result<Vec<String>> {
        if let Some(v) = self.environment.get("CARGO_ENCODED_RUSTFLAGS") {
            return Ok(v.split('\x1f').filter(|w| !w.is_empty()).map(str::to_string).collect());
        }
        if let Some(v) = self.environment.get("RUSTFLAGS") {
            return Ok(v
                .split(' ')
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect());
        }
        let mut l = self.words(&["target", triple], "rustflags")?;
        for condition in self.conditions(cfg)? {
            l.extend(self.words(&["target", &condition], "rustflags")?);
        }
        if l.is_empty() {
            l = self.words(&["build"], "rustflags")?;
        }
        Ok(l)
    }
    /// A program that `[target.TRIPLE]` or `[target.'cfg(..)']` names, such as the linker, with its arguments.
    fn program(&self, triple: &str, cfg: &[Cfg], key: &str) -> Result<Option<Vec<String>>> {
        let names = [vec![triple.to_string()], self.conditions(cfg)?].concat();
        for name in names {
            if let Some(v) = self.variable(&["target", &name, key]) {
                return Ok(Some(v.split_whitespace().map(str::to_string).collect()));
            }
            for t in self.tables(&["target", &name])? {
                let mut words = words_of(&t, key)?;
                if words.is_empty() {
                    continue;
                }
                // A name alone is looked for in PATH.
                if words[0].contains('/') {
                    words[0] = base(t.file).join(&words[0]).to_string_lossy().into_owned();
                }
                return Ok(Some(words));
            }
        }
        Ok(None)
    }
    pub fn linker(&self, triple: &str, cfg: &[Cfg]) -> Result<Option<String>> {
        Ok(self.program(triple, cfg, "linker")?.and_then(|l| l.into_iter().next()))
    }
    pub fn runner(&self, triple: &str, cfg: &[Cfg]) -> Result<Option<Vec<String>>> {
        for t in self.tables(&["target", triple])? {
            if let Some((key, item)) = t.map.iter().find(|x| !OF_TARGET.contains(&x.0.replace('_', "-").as_str())) {
                fail!("{}: `target.{triple}.{key}` is not supported yet", t.place(item));
            }
        }
        self.program(triple, cfg, "runner")
    }
    /// `[env]`: variables for the compiler, for build scripts and for the program, but for those that are set already.
    pub fn variables(&self) -> Result<Vec<(String, String)>> {
        let mut found: BTreeMap<&str, String> = BTreeMap::new();
        for t in self.tables(&["env"])? {
            for (name, item) in t.map {
                if found.contains_key(name.as_str()) {
                    continue;
                }
                let (value, is_forced) = match &item.value {
                    Value::Table(_) => {
                        let own = t.table(name)?.expect("it is there");
                        let value = own.text("value")?.unwrap_or("").to_string();
                        let is_path = own.truth("relative")? == Some(true);
                        let value = if is_path {
                            base(t.file).join(value).to_string_lossy().into_owned()
                        } else {
                            value
                        };
                        (value, own.truth("force")? == Some(true))
                    }
                    _ => (t.text(name)?.unwrap_or("").to_string(), false),
                };
                if is_forced || !self.environment.contains_key(name) {
                    found.insert(name, value);
                }
            }
        }
        Ok(found.into_iter().map(|(n, v)| (n.into(), v)).collect())
    }
    /// May a process stay behind for the next build? `DERUST_KEEP=0` or `[derust] keep = false` say no, and so does a
    /// machine that builds each thing once.
    pub fn keep(&self) -> Result<bool> {
        if let Some(v) = self.environment.get("DERUST_KEEP") {
            return Ok(v != "0");
        }
        for t in self.tables(&["derust"])? {
            if let Some(v) = t.truth("keep")? {
                return Ok(v);
            }
        }
        Ok(!self.environment.contains_key("CI"))
    }
    /// What a variable `CARGO_PROFILE_DEV_OPT_LEVEL` says.
    pub fn of_profile(&self, profile: &str, key: &str) -> Option<&str> {
        self.variable(&["profile", profile, key])
    }
}
/// The folder that has the `.cargo` with this file.
fn base(file: &Document) -> &Path {
    file.folder().parent().unwrap_or(file.folder())
}
fn words_of(t: &Table, key: &str) -> Result<Vec<String>> {
    match t.either(key).map(|i| &i.value) {
        Some(Value::Text(s)) => Ok(s.split_whitespace().map(str::to_string).collect()),
        _ => Ok(t.texts(key)?.unwrap_or_default()),
    }
}
