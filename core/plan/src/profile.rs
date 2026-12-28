//! `[profile.dev]`, `[profile.release]` and those of the user's own.
use crate::config::Config;
use crate::document::{Table, Value};
use crate::error::{fail, Result};
use crate::manifest::{Package, Source};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lto {
    /// `lto = "off"`, which is less than `false`.
    Off,
    No,
    Yes,
    Named(String),
}
/// How a crate is compiled.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Profile {
    pub opt_level: String,
    pub lto: Lto,
    pub codegen_units: Option<u32>,
    /// As in `-C debuginfo=`; empty for none.
    pub debug: String,
    pub split_debuginfo: Option<String>,
    pub debug_assertions: bool,
    pub overflow_checks: bool,
    pub rpath: bool,
    pub incremental: bool,
    /// Does a panic end the process?
    pub aborts: bool,
    pub strip: Strip,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Strip {
    /// Nobody has said it.
    Default,
    None,
    Named(String),
}
/// The settings that a table of a profile has: those that are set.
#[derive(Clone, Debug, Default)]
struct Settings {
    opt_level: Option<String>,
    lto: Option<Lto>,
    codegen_units: Option<u32>,
    debug: Option<String>,
    split_debuginfo: Option<String>,
    debug_assertions: Option<bool>,
    overflow_checks: Option<bool>,
    rpath: Option<bool>,
    incremental: Option<bool>,
    aborts: Option<bool>,
    strip: Option<Strip>,
}
/// A profile with its exceptions.
#[derive(Clone, Debug, Default)]
struct Layer {
    inherits: Option<String>,
    own: Settings,
    for_build: Settings,
    packages: BTreeMap<String, Settings>,
}
pub struct Profiles {
    /// `target/debug` for `dev`, else the name.
    pub folder: String,
    /// What build scripts get as `PROFILE`.
    pub is_release: bool,
    /// The first one is `dev` or `release`; each next one inherits from that before it.
    layers: Vec<Layer>,
    incremental: Option<bool>,
}
const KEYS: [&str; 14] = [
    "opt-level",
    "lto",
    "codegen-units",
    "debug",
    "split-debuginfo",
    "debug-assertions",
    "overflow-checks",
    "rpath",
    "incremental",
    "panic",
    "strip",
    "inherits",
    "package",
    "build-override",
];

fn lto(text: &str) -> Lto {
    match text {
        "off" | "n" | "no" | "none" => Lto::Off,
        "false" => Lto::No,
        "true" => Lto::Yes,
        name => Lto::Named(name.into()),
    }
}
fn debug(text: &str) -> String {
    match text {
        "0" | "none" | "false" => "",
        "true" | "full" => "2",
        "limited" => "1",
        other => other,
    }
    .into()
}
fn strip(text: &str) -> Strip {
    match text {
        "none" | "false" => Strip::None,
        "true" => Strip::Named("symbols".into()),
        name => Strip::Named(name.into()),
    }
}
impl Settings {
    fn read(t: &Table) -> Result<Settings> {
        if let Some((key, item)) = t.map.iter().find(|x| !KEYS.contains(&x.0.replace('_', "-").as_str())) {
            fail!("{}: `{key}` in a profile is not supported", t.place(item));
        }
        // A number, a string or a truth, as it is written.
        let word = |key: &str| match t.either(key).map(|i| &i.value) {
            None => Ok(None),
            Some(Value::Text(s)) => Ok(Some(s.clone())),
            Some(Value::Number(n)) => Ok(Some(n.to_string())),
            Some(Value::Truth(b)) => Ok(Some(b.to_string())),
            Some(_) => fail!("`{key}` in a profile has a value of a wrong type"),
        };
        Settings::with(word)
    }
    fn with(word: impl Fn(&str) -> Result<Option<String>>) -> Result<Settings> {
        let truth = |key: &str| match word(key)?.as_deref() {
            None => Ok(None),
            Some("true") => Ok(Some(true)),
            Some("false") => Ok(Some(false)),
            Some(other) => fail!("`{key} = {other}` in a profile: it has to be true or false"),
        };
        Ok(Settings {
            opt_level: word("opt-level")?,
            lto: word("lto")?.map(|w| lto(&w)),
            codegen_units: match word("codegen-units")?.map(|n| n.parse()) {
                None => None,
                Some(Ok(n)) => Some(n),
                Some(Err(e)) => fail!("`codegen-units` in a profile: {e}"),
            },
            debug: word("debug")?.map(|w| debug(&w)),
            split_debuginfo: word("split-debuginfo")?,
            debug_assertions: truth("debug-assertions")?,
            overflow_checks: truth("overflow-checks")?,
            rpath: truth("rpath")?,
            incremental: truth("incremental")?,
            aborts: match word("panic")?.as_deref() {
                None => None,
                Some("unwind") => Some(false),
                Some("abort") => Some(true),
                Some(other) => fail!("`panic = \"{other}\"` in a profile is not supported"),
            },
            strip: word("strip")?.map(|w| strip(&w)),
        })
    }
    fn onto(&self, p: &mut Profile) {
        let s = self.clone();
        fn put<T>(to: &mut T, from: Option<T>) {
            if let Some(v) = from {
                *to = v;
            }
        }
        put(&mut p.opt_level, s.opt_level);
        put(&mut p.lto, s.lto);
        p.codegen_units = s.codegen_units.or(p.codegen_units);
        put(&mut p.debug, s.debug);
        p.split_debuginfo = s.split_debuginfo.or(p.split_debuginfo.take());
        put(&mut p.debug_assertions, s.debug_assertions);
        put(&mut p.overflow_checks, s.overflow_checks);
        put(&mut p.rpath, s.rpath);
        put(&mut p.incremental, s.incremental);
        put(&mut p.aborts, s.aborts);
        put(&mut p.strip, s.strip);
    }
    /// `self`, and what `later` says instead.
    fn merge(&mut self, later: Settings) {
        fn put<T>(to: &mut Option<T>, from: Option<T>) {
            if from.is_some() {
                *to = from;
            }
        }
        put(&mut self.opt_level, later.opt_level);
        put(&mut self.lto, later.lto);
        put(&mut self.codegen_units, later.codegen_units);
        put(&mut self.debug, later.debug);
        put(&mut self.split_debuginfo, later.split_debuginfo);
        put(&mut self.debug_assertions, later.debug_assertions);
        put(&mut self.overflow_checks, later.overflow_checks);
        put(&mut self.rpath, later.rpath);
        put(&mut self.incremental, later.incremental);
        put(&mut self.aborts, later.aborts);
        put(&mut self.strip, later.strip);
    }
}
impl Layer {
    fn read(t: &Table) -> Result<Layer> {
        let mut packages = BTreeMap::new();
        if let Some(l) = t.table("package")? {
            for (name, table) in l.each_table()? {
                packages.insert(name.to_string(), Settings::read(&table)?);
            }
        }
        let for_build = t
            .table("build-override")?
            .map(|t| Settings::read(&t))
            .transpose()?
            .unwrap_or_default();
        Ok(Layer {
            inherits: t.text("inherits")?.map(str::to_string),
            own: Settings::read(t)?,
            for_build,
            packages,
        })
    }
    fn merge(&mut self, later: Layer) {
        self.inherits = later.inherits.or(self.inherits.take());
        self.own.merge(later.own);
        self.for_build.merge(later.for_build);
        for (name, s) in later.packages {
            self.packages.entry(name).or_default().merge(s);
        }
    }
}
/// `name` from the manifest, then the files of the configuration, then the variables. None if nobody says anything.
fn layer(name: &str, manifest: Option<&Table>, config: &Config) -> Result<Option<Layer>> {
    let mut found: Option<Layer> = None;
    let mut add = |l: Layer| match &mut found {
        Some(f) => f.merge(l),
        None => found = Some(l),
    };
    if let Some(t) = manifest.map(|m| m.table(name)).transpose()?.flatten() {
        add(Layer::read(&t)?);
    }
    for t in config.tables(&["profile", name])?.iter().rev() {
        add(Layer::read(t)?);
    }
    let own = Settings::with(|key| Ok(config.of_profile(name, key).map(str::to_string)))?;
    let for_build =
        Settings::with(|key| Ok(config.of_profile(name, &format!("build-override-{key}")).map(str::to_string)))?;
    let inherits = config.of_profile(name, "inherits").map(str::to_string);
    if KEYS.iter().any(|k| {
        config.of_profile(name, k).is_some() || config.of_profile(name, &format!("build-override-{k}")).is_some()
    }) {
        add(Layer { inherits, own, for_build, packages: BTreeMap::new() });
    }
    Ok(found)
}

impl Profiles {
    /// `manifest`: `[profile]` of the root of the workspace.
    pub fn new(name: &str, manifest: Option<&Table>, config: &Config) -> Result<Profiles> {
        let (mut layers, mut names, mut next) = (vec![], vec![], name.to_string());
        let is_release = loop {
            if names.contains(&next) {
                fail!("profile `{name}` inherits from itself");
            }
            names.push(next.clone());
            let found = layer(&next, manifest, config)?;
            if next == "dev" || next == "release" {
                layers.extend(found);
                break next == "release";
            }
            let by_itself = match next.as_str() {
                "test" | "debug" => Some("dev"),
                "bench" => Some("release"),
                _ => None,
            };
            let from = found
                .as_ref()
                .and_then(|l| l.inherits.clone())
                .or(by_itself.map(str::to_string));
            layers.extend(found);
            next = match from {
                Some(n) => n,
                None => fail!("profile `{next}` is not defined, or does not say what it `inherits`"),
            };
        };
        layers.reverse();
        let folder = match name {
            "dev" | "test" => "debug",
            "bench" => "release",
            other => other,
        };
        Ok(Profiles { folder: folder.into(), is_release, layers, incremental: config.incremental()? })
    }
    fn base(&self) -> Profile {
        Profile {
            opt_level: if self.is_release { "3" } else { "0" }.into(),
            lto: Lto::No,
            codegen_units: None,
            debug: if self.is_release { "" } else { "2" }.into(),
            split_debuginfo: None,
            debug_assertions: !self.is_release,
            overflow_checks: !self.is_release,
            rpath: false,
            incremental: !self.is_release,
            aborts: false,
            strip: Strip::Default,
        }
    }
    /// How `package` is compiled, and whether nobody has said that it gets debug information here. `for_build`: for
    /// what runs while the project is built.
    pub fn of(
        &self,
        package: &Package,
        is_member: bool,
        for_build: bool,
        may_abort: bool,
        triple: &str,
    ) -> Result<(Profile, bool)> {
        let mut p = self.base();
        // Each inheritor has all that it inherits, and what is said for packages goes over what is said for all.
        self.layers.iter().for_each(|l| l.own.onto(&mut p));
        let mut unasked = false;
        if for_build {
            p.opt_level = "0".into();
            p.codegen_units = None;
            self.layers.iter().for_each(|l| l.for_build.onto(&mut p));
            unasked = self.layers.iter().all(|l| l.for_build.debug.is_none());
        }
        let mut exceptions: BTreeMap<&str, Settings> = BTreeMap::new();
        for (name, s) in self.layers.iter().flat_map(|l| &l.packages) {
            exceptions.entry(name).or_default().merge(s.clone());
        }
        if let Some(all) = exceptions.get("*").filter(|_| !is_member) {
            all.onto(&mut p);
            unasked &= all.debug.is_none();
        }
        for (name, s) in exceptions.iter().filter(|x| *x.0 != "*") {
            if names(name, package)? {
                s.onto(&mut p);
                unasked &= s.debug.is_none();
            }
        }
        p.aborts &= may_abort;
        if !p.debug.is_empty() && p.split_debuginfo.is_none() && triple.contains("-apple-") {
            p.split_debuginfo = Some("unpacked".into());
        }
        p.incremental = self.incremental.unwrap_or(p.incremental) && matches!(package.source, Source::Path(_));
        Ok((p, unasked))
    }
}
/// Does `name`, `name@1.2` or `name:1.2.3` mean this package?
pub fn names(spec: &str, package: &Package) -> Result<bool> {
    if spec.contains("://") {
        fail!("`{spec}`: only names and versions of packages are supported");
    }
    let (name, version) = spec.split_once(['@', ':']).map_or((spec, None), |(n, v)| (n, Some(v)));
    let v = &package.version;
    let fits = |text: &str| {
        let whole = v.to_string();
        whole == text
            || whole
                .strip_prefix(text)
                .is_some_and(|rest| rest.starts_with('.') && v.pre.is_empty())
    };
    Ok(name == package.name && version.is_none_or(fits))
}
