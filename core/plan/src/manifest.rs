//! `Cargo.toml` as a package: its targets, dependencies and features, with what it takes from its workspace.
use crate::document::{Document, Item, Table, Value};
use crate::error::{fail, Error, Result};
use crate::platform::Condition;
use semver::{Version, VersionReq};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

/// Where a package comes from. The order is that of cargo's: a package from a folder is before the others.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Path(PathBuf),
    /// The url, with the full name of the commit behind `#`.
    Git(String),
    CratesIo,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Edition {
    E2015,
    E2018,
    E2021,
    E2024,
}
impl Edition {
    pub fn name(self) -> &'static str {
        match self {
            Edition::E2015 => "2015",
            Edition::E2018 => "2018",
            Edition::E2021 => "2021",
            Edition::E2024 => "2024",
        }
    }
    fn parse(text: &str) -> Result<Edition> {
        let all = [Edition::E2015, Edition::E2018, Edition::E2021, Edition::E2024];
        match all.into_iter().find(|e| e.name() == text) {
            Some(e) => Ok(e),
            None => fail!("edition `{text}` is not supported"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrateType {
    Lib,
    Rlib,
    Dylib,
    Cdylib,
    Staticlib,
    ProcMacro,
    Bin,
}
impl CrateType {
    pub fn name(self) -> &'static str {
        match self {
            CrateType::Lib => "lib",
            CrateType::Rlib => "rlib",
            CrateType::Dylib => "dylib",
            CrateType::Cdylib => "cdylib",
            CrateType::Staticlib => "staticlib",
            CrateType::ProcMacro => "proc-macro",
            CrateType::Bin => "bin",
        }
    }
    fn parse(text: &str) -> Result<CrateType> {
        use CrateType::*;
        match [Lib, Rlib, Dylib, Cdylib, Staticlib, ProcMacro, Bin]
            .into_iter()
            .find(|t| t.name() == text)
        {
            Some(t) => Ok(t),
            None => fail!("crate type `{text}` is not supported"),
        }
    }
    /// Can other crates name one of this type?
    pub fn is_linkable(self) -> bool {
        matches!(self, CrateType::Lib | CrateType::Rlib | CrateType::Dylib | CrateType::ProcMacro)
    }
    /// Is it made without the machine code of what it needs?
    pub fn is_rlib(self) -> bool {
        matches!(self, CrateType::Lib | CrateType::Rlib)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetKind {
    Lib,
    Bin,
    Example,
    Script,
}
/// What becomes a crate: the library, a program, an example or the build script.
#[derive(Clone, Debug)]
pub struct Target {
    pub kind: TargetKind,
    pub name: String,
    pub types: Vec<CrateType>,
    /// The whole path of its first file.
    pub path: PathBuf,
    pub edition: Edition,
    pub required_features: Vec<String>,
    /// `proc-macro = true`, or its crate type says so.
    pub is_macro: bool,
}
impl Target {
    pub fn crate_name(&self) -> String {
        self.name.replace('-', "_")
    }
    pub fn is_linkable(&self) -> bool {
        self.kind == TargetKind::Lib && self.types.iter().any(|t| t.is_linkable())
    }
    /// Is it for the machine that compiles?
    pub fn is_for_host(&self) -> bool {
        self.is_macro || self.kind == TargetKind::Script
    }
    /// Is it a program?
    pub fn is_program(&self) -> bool {
        matches!(self.kind, TargetKind::Bin | TargetKind::Example) && self.types == [CrateType::Bin]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DependencyKind {
    Normal,
    Dev,
    Build,
}
/// From where a dependency wants its package.
#[derive(Clone, Debug, PartialEq)]
pub enum Wants {
    CratesIo,
    Git,
    Path(PathBuf),
}
#[derive(Clone, Debug)]
pub struct Dependency {
    /// As the manifest calls it.
    pub name: Rc<str>,
    pub package: String,
    /// Another name than that of the package?
    pub is_renamed: bool,
    pub kind: DependencyKind,
    pub wants: Wants,
    pub version: Option<VersionReq>,
    pub features: Vec<String>,
    pub default_features: bool,
    pub is_optional: bool,
    pub condition: Option<Condition>,
}
/// What a feature turns on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeatureValue {
    Feature(Rc<str>),
    /// `dep:x`
    Dependency(Rc<str>),
    /// `x/feature`, or `x?/feature`, which is weak: it does not turn `x` on.
    Of {
        dependency: Rc<str>,
        feature: Rc<str>,
        is_weak: bool,
    },
}
impl FeatureValue {
    pub fn parse(text: &str) -> FeatureValue {
        if let Some((dep, feature)) = text.split_once('/') {
            let strong = dep.strip_suffix('?');
            return FeatureValue::Of {
                dependency: strong.unwrap_or(dep).into(),
                feature: feature.into(),
                is_weak: strong.is_some(),
            };
        }
        match text.strip_prefix("dep:") {
            Some(dep) => FeatureValue::Dependency(dep.into()),
            None => FeatureValue::Feature(text.into()),
        }
    }
}

pub struct Package {
    pub name: String,
    pub version: Version,
    pub source: Source,
    pub manifest: PathBuf,
    pub root: PathBuf,
    pub edition: Edition,
    pub targets: Vec<Target>,
    pub dependencies: Vec<Dependency>,
    /// With those that optional dependencies are by themselves.
    pub features: BTreeMap<Rc<str>, Vec<FeatureValue>>,
    pub links: Option<String>,
    pub rust_version: Option<String>,
    pub default_run: Option<String>,
    /// `CARGO_PKG_AUTHORS` and the like.
    pub environment: Vec<(&'static str, String)>,
    /// `--warn=..` from `[lints]`.
    pub lints: Vec<String>,
}
impl Package {
    pub fn library(&self) -> Option<&Target> {
        self.targets.iter().find(|t| t.kind == TargetKind::Lib)
    }
    /// Is it on this disk to be edited, not downloaded?
    pub fn is_local(&self) -> bool {
        matches!(self.source, Source::Path(_))
    }
    /// For people: `name v1.2.3`.
    pub fn title(&self) -> String {
        format!("{} v{}", self.name, self.version)
    }
}

/// `path` without `.` and `..`, by its words alone.
pub fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// Reads manifests, each file once.
#[derive(Default)]
pub struct Reader {
    documents: HashMap<PathBuf, Rc<Document>>,
    /// The root of the workspace of a manifest that has none written in it.
    roots: HashMap<PathBuf, Option<PathBuf>>,
}
impl Reader {
    pub fn document(&mut self, path: &Path) -> Result<Rc<Document>> {
        if let Some(d) = self.documents.get(path) {
            return Ok(d.clone());
        }
        let d = Document::read(path)?;
        self.documents.insert(path.into(), d.clone());
        Ok(d)
    }
    /// All files of packages that may be edited, which decide what the plan is.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.documents.keys().map(|p| p.as_path())
    }
    /// The manifest of the workspace that the one at `path` belongs to, which may be itself.
    pub fn workspace_of(&mut self, path: &Path) -> Result<Option<PathBuf>> {
        if let Some(found) = self.roots.get(path) {
            return Ok(found.clone());
        }
        let found = self.find_workspace(path)?;
        self.roots.insert(path.into(), found.clone());
        Ok(found)
    }
    fn find_workspace(&mut self, path: &Path) -> Result<Option<PathBuf>> {
        let here = self.document(path)?;
        if here.root().get("workspace").is_some() {
            return Ok(Some(path.into()));
        }
        if let Some(package) = here.root().table("package")? {
            if let Some(folder) = package.text("workspace")? {
                return Ok(Some(normal(&here.folder().join(folder)).join("Cargo.toml")));
            }
        }
        for folder in here.folder().ancestors().skip(1) {
            let above = folder.join("Cargo.toml");
            // What cargo has downloaded belongs to nobody around it.
            if folder.ends_with("registry/src") || folder.ends_with("git/checkouts") {
                break;
            }
            if !above.is_file() {
                continue;
            }
            let document = self.document(&above)?;
            if let Some(workspace) = document.root().table("workspace")? {
                if !is_excluded(&workspace, folder, path)? {
                    return Ok(Some(above));
                }
            } else if let Some(package) = document.root().table("package")? {
                if let Some(folder) = package.text("workspace")? {
                    return Ok(Some(normal(&document.folder().join(folder)).join("Cargo.toml")));
                }
            }
        }
        Ok(None)
    }
    /// The package of the manifest at `path`, or `None` if that has only a workspace. `source`: of what is not a
    /// folder.
    pub fn package(&mut self, path: &Path, source: Option<Source>) -> Result<Option<Package>> {
        let document = match &source {
            // Of these there are hundreds, and nobody asks for one again.
            Some(Source::CratesIo) => Document::read(path)?,
            _ => self.document(path)?,
        };
        let root = document.root();
        if root.get("package").or(root.get("project")).is_none() {
            return Ok(None);
        }
        let workspace = match &source {
            Some(Source::CratesIo) => None,
            _ => match self.workspace_of(path)? {
                Some(at) => Some(self.document(&at)?),
                None => None,
            },
        };
        let folder = document.folder().to_path_buf();
        let m = Manifest { root, folder, workspace: workspace.as_deref() };
        let source = source.unwrap_or_else(|| Source::Path(m.folder.clone()));
        m.package(path, source).map(Some)
    }
}
/// Does `[workspace]` of the manifest in `folder` leave out the one at `path`?
pub fn is_excluded(workspace: &Table, folder: &Path, path: &Path) -> Result<bool> {
    let names = |key: &str| -> Result<bool> {
        let l = workspace.texts(key)?.unwrap_or_default();
        Ok(l.iter().any(|x| path.starts_with(normal(&folder.join(x)))))
    };
    Ok(names("exclude")? && !names("members")?)
}

/// A manifest while it is read.
struct Manifest<'a> {
    root: Table<'a>,
    folder: PathBuf,
    workspace: Option<&'a Document>,
}
/// Fields that can only be had with a compiler or a cargo of every night, or that are not done yet.
const NOT_YET: [&str; 4] = ["metabuild", "default-target", "forced-target", "im-a-teapot"];

impl<'a> Manifest<'a> {
    fn package(&self, path: &Path, source: Source) -> Result<Package> {
        let package = match self.root.table("package")? {
            Some(p) => p,
            None => self.root.table("project")?.expect("asked before"),
        };
        if let Some(l) = self.root.texts("cargo-features")? {
            if !l.is_empty() {
                fail!("{}: `cargo-features = {l:?}` needs a nightly cargo", path.display());
            }
        }
        for key in NOT_YET {
            if package.either(key).is_some() {
                fail!("{}: `package.{key}` is not supported", path.display());
            }
        }
        let Some(name) = package.text("name")? else {
            fail!("{}: `package.name` is missing", path.display())
        };
        let version = match self.field(&package, "version")? {
            None => Version::new(0, 0, 0),
            Some(Value::Text(v)) => match v.trim().parse() {
                Ok(v) => v,
                Err(e) => fail!("{}: version `{v}`: {e}", path.display()),
            },
            Some(_) => fail!("{}: `package.version` has to be a string", path.display()),
        };
        let edition = match self.field(&package, "edition")? {
            Some(Value::Text(e)) => Edition::parse(e).map_err(|e| e.of(path.display()))?,
            _ => Edition::E2015,
        };
        let dependencies = self.dependencies(edition).map_err(|e| e.of(path.display()))?;
        let features = self.features(&dependencies).map_err(|e| e.of(path.display()))?;
        Ok(Package {
            name: name.into(),
            version,
            source,
            manifest: path.into(),
            root: self.folder.clone(),
            edition,
            targets: self.targets(&package, name, edition).map_err(|e| e.of(path.display()))?,
            dependencies,
            features,
            links: package.text("links")?.map(str::to_string),
            rust_version: self.words(&package, "rust-version")?,
            default_run: package.text("default-run")?.map(str::to_string),
            environment: self.environment(&package)?,
            lints: self.lints()?,
        })
    }
    /// `[workspace.TABLE]` of the workspace.
    fn inherited(&self, table: &str) -> Result<Table<'a>> {
        let workspace = match self.workspace {
            Some(w) => w.root().table("workspace")?,
            None => None,
        };
        let Some(workspace) = workspace else {
            fail!("{}: `workspace = true`, but there is no workspace", self.root.file.path.display())
        };
        match workspace.table(table)? {
            Some(t) => Ok(t),
            None => fail!("{}: `workspace.{table}` is missing", workspace.file.path.display()),
        }
    }
    /// A field of `[package]`, or that of the workspace if it says `{ workspace = true }`.
    fn field(&self, package: &Table<'a>, key: &str) -> Result<Option<&'a Value>> {
        match package.either(key) {
            Some(Item { value: Value::Table(t), .. }) if t.contains_key("workspace") => {
                match self.inherited("package")?.either(key) {
                    Some(i) => Ok(Some(&i.value)),
                    None => fail!("{}: `workspace.package.{key}` is missing", self.root.file.path.display()),
                }
            }
            other => Ok(other.map(|i| &i.value)),
        }
    }
    /// Such a field that is a string, or a list of them with `:` between.
    fn words(&self, package: &Table<'a>, key: &str) -> Result<Option<String>> {
        Ok(match self.field(package, key)? {
            Some(Value::Text(s)) => Some(s.clone()),
            Some(Value::List(l)) => {
                let text = |i: &Item| match &i.value {
                    Value::Text(s) => Some(s.clone()),
                    _ => None,
                };
                Some(l.iter().filter_map(text).collect::<Vec<_>>().join(":"))
            }
            _ => None,
        })
    }
    fn environment(&self, package: &Table<'a>) -> Result<Vec<(&'static str, String)>> {
        const NAMES: [(&str, &str); 7] = [
            ("CARGO_PKG_DESCRIPTION", "description"),
            ("CARGO_PKG_HOMEPAGE", "homepage"),
            ("CARGO_PKG_REPOSITORY", "repository"),
            ("CARGO_PKG_LICENSE", "license"),
            ("CARGO_PKG_LICENSE_FILE", "license-file"),
            ("CARGO_PKG_AUTHORS", "authors"),
            ("CARGO_PKG_RUST_VERSION", "rust-version"),
        ];
        let mut l = vec![];
        for (variable, key) in NAMES {
            l.push((variable, self.words(package, key)?.unwrap_or_default()));
        }
        // These two are paths, which are written as from the workspace.
        let is_inherited = |key: &str| matches!(package.either(key), Some(Item { value: Value::Table(_), .. }));
        for (variable, key) in [("CARGO_PKG_LICENSE_FILE", "license-file"), ("CARGO_PKG_README", "readme")] {
            if !is_inherited(key) {
                continue;
            }
            if let (Some(file), Some(w)) = (self.words(package, key)?, self.workspace) {
                l.retain(|x| x.0 != variable);
                l.push((variable, relative(&self.folder, &w.folder().join(file))));
            }
        }
        if !l.iter().any(|x| x.0 == "CARGO_PKG_README") {
            let readme = match self.field(package, "readme")? {
                Some(Value::Text(s)) => s.clone(),
                Some(Value::Truth(true)) => "README.md".into(),
                Some(_) => String::new(),
                None => ["README.md", "README.txt", "README"]
                    .into_iter()
                    .find(|n| self.folder.join(n).is_file())
                    .unwrap_or("")
                    .into(),
            };
            l.push(("CARGO_PKG_README", readme));
        }
        Ok(l)
    }

    // ---- dependencies and features ----

    fn dependencies(&self, edition: Edition) -> Result<Vec<Dependency>> {
        use DependencyKind::*;
        const TABLES: [(&str, DependencyKind); 3] =
            [("dependencies", Normal), ("dev-dependencies", Dev), ("build-dependencies", Build)];
        let mut l = vec![];
        let mut places = vec![(self.root.clone(), None)];
        if let Some(targets) = self.root.table("target")? {
            for (name, table) in targets.each_table()? {
                places.push((table, Some(Condition::parse(name)?)));
            }
        }
        for (place, condition) in &places {
            for (key, kind) in TABLES {
                let Some(table) = place.table(key)? else { continue };
                for (name, item) in table.map {
                    let d = self.dependency(&table, name, item, kind, edition);
                    l.push(Dependency {
                        condition: condition.clone(),
                        ..d.map_err(|e| e.of(format!("`{key}.{name}`")))?
                    });
                }
            }
        }
        Ok(l)
    }
    fn dependency(
        &self,
        table: &Table<'a>,
        name: &str,
        item: &'a Item,
        kind: DependencyKind,
        edition: Edition,
    ) -> Result<Dependency> {
        let own = match &item.value {
            Value::Text(v) => return self.simple(name, v, kind),
            Value::Table(_) => table.table(name)?.expect("it is a table"),
            _ => fail!("it has to be a version or a table"),
        };
        if own.truth("workspace")? != Some(true) {
            return self.detailed(name, &own, &self.folder, kind);
        }
        let shared = self.inherited("dependencies")?;
        let mut d = match shared.get(name) {
            Some(Item { value: Value::Text(v), .. }) => self.simple(name, v, kind)?,
            Some(_) => {
                let folder = self.workspace.expect("it was asked").folder();
                self.detailed(name, &shared.table(name)?.expect("it is there"), folder, kind)?
            }
            None => fail!("`workspace.dependencies` does not have it"),
        };
        d.features.extend(own.texts("features")?.unwrap_or_default());
        d.is_optional = own.truth("optional")?.unwrap_or(false);
        match own.truth("default-features")? {
            Some(wanted) if wanted || edition >= Edition::E2024 => d.default_features = wanted,
            _ => {}
        }
        Ok(d)
    }
    fn simple(&self, name: &str, version: &str, kind: DependencyKind) -> Result<Dependency> {
        Ok(Dependency {
            name: name.into(),
            package: name.into(),
            is_renamed: false,
            kind,
            wants: Wants::CratesIo,
            version: Some(requirement(version)?),
            features: vec![],
            default_features: true,
            is_optional: false,
            condition: None,
        })
    }
    /// `folder`: where its path begins.
    fn detailed(&self, name: &str, t: &Table<'a>, folder: &Path, kind: DependencyKind) -> Result<Dependency> {
        for key in ["artifact", "lib", "target", "base", "builtin"] {
            if t.either(key).is_some() {
                fail!("`{key}` is not supported");
            }
        }
        let version = t.text("version")?.map(requirement).transpose()?;
        let wants = match (t.text("path")?, t.text("git")?) {
            (Some(path), _) => Wants::Path(normal(&folder.join(path))),
            (None, Some(_)) => Wants::Git,
            (None, None) if version.is_none() => fail!("neither a version, a path nor a git repository"),
            (None, None) => Wants::CratesIo,
        };
        // Cargo writes its own index into the manifests of the registry where it is not the only one.
        let registry = t.text("registry")?.or(t.text("registry-index")?);
        if let (Wants::CratesIo, Some(r)) = (&wants, registry) {
            if r != "crates-io" && !r.contains("crates.io-index") {
                fail!("the registry `{r}` is not supported, only crates.io");
            }
        }
        let package = t.text("package")?;
        Ok(Dependency {
            name: name.into(),
            package: package.unwrap_or(name).into(),
            is_renamed: package.is_some(),
            kind,
            wants,
            version,
            features: t.texts("features")?.unwrap_or_default(),
            default_features: t.truth("default-features")?.unwrap_or(true),
            is_optional: t.truth("optional")?.unwrap_or(false),
            condition: None,
        })
    }
    fn features(&self, dependencies: &[Dependency]) -> Result<BTreeMap<Rc<str>, Vec<FeatureValue>>> {
        let mut all: BTreeMap<Rc<str>, Vec<FeatureValue>> = BTreeMap::new();
        if let Some(table) = self.root.table("features")? {
            for name in table.map.keys() {
                let l = table.texts(name)?.unwrap_or_default();
                all.insert(name.as_str().into(), l.iter().map(|v| FeatureValue::parse(v)).collect());
            }
        }
        // An optional dependency is a feature too, unless some feature says `dep:x`.
        let said: BTreeSet<Rc<str>> = all
            .values()
            .flatten()
            .filter_map(|v| match v {
                FeatureValue::Dependency(d) => Some(d.clone()),
                _ => None,
            })
            .collect();
        for d in dependencies.iter().filter(|d| d.is_optional && !said.contains(&d.name)) {
            all.entry(d.name.clone())
                .or_insert_with(|| vec![FeatureValue::Dependency(d.name.clone())]);
        }
        Ok(all)
    }

    // ---- lints ----

    fn lints(&self) -> Result<Vec<String>> {
        let Some(mut lints) = self.root.table("lints")? else {
            return Ok(vec![]);
        };
        if lints.truth("workspace").ok().flatten() == Some(true) {
            lints = self.inherited("lints")?;
        }
        let mut l = vec![];
        let mut check = vec![];
        for (tool, table) in lints.each_table()?.into_iter().filter(|t| t.0 != "cargo") {
            for (name, item) in table.map {
                let (level, priority) = match &item.value {
                    Value::Text(level) => (level.as_str(), 0),
                    _ => {
                        let t = table.table(name)?.expect("it is there");
                        if (tool, name.as_str()) == ("rust", "unexpected_cfgs") {
                            check = t.texts("check-cfg")?.unwrap_or_default();
                        }
                        (t.text("level")?.unwrap_or(""), t.number("priority")?.unwrap_or(0))
                    }
                };
                if !["forbid", "deny", "warn", "allow"].contains(&level) {
                    fail!("{}: `{level}` is no level for a lint", table.place(item));
                }
                let tool = if tool == "rust" {
                    String::new()
                } else {
                    format!("{tool}::")
                };
                l.push((priority, std::cmp::Reverse(name), format!("--{level}={tool}{name}")));
            }
        }
        l.sort();
        let mut words: Vec<String> = l.into_iter().map(|x| x.2).collect();
        words.extend(check.into_iter().flat_map(|c| ["--check-cfg".into(), c]));
        Ok(words)
    }

    // ---- targets ----

    fn targets(&self, package: &Table<'a>, name: &str, edition: Edition) -> Result<Vec<Target>> {
        let mut l = vec![];
        l.extend(self.library(package, name, edition)?);
        let has_library = !l.is_empty();
        let mut found = vec![];
        if self.folder.join("src/main.rs").exists() {
            found.push((name.to_string(), "src/main.rs".into()));
        }
        found.extend(self.found_in("src/bin"));
        l.extend(self.programs(package, TargetKind::Bin, found, edition, has_library)?);
        let found = self.found_in("examples");
        l.extend(self.programs(package, TargetKind::Example, found, edition, has_library)?);
        if l.is_empty() && !self.has_tests()? {
            fail!("it has neither a library nor a program");
        }
        let script = match package.either("build").map(|i| &i.value) {
            None => self.folder.join("build.rs").is_file().then_some("build.rs"),
            Some(Value::Truth(false)) => None,
            Some(Value::Truth(true)) => Some("build.rs"),
            Some(Value::Text(path)) => Some(path.as_str()),
            Some(_) => fail!("several build scripts in one package are not supported"),
        };
        if let Some(path) = script {
            let path = normal(Path::new(path));
            let stem = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
            l.push(Target {
                kind: TargetKind::Script,
                name: format!("build-script-{stem}"),
                types: vec![CrateType::Bin],
                path: self.folder.join(path),
                edition,
                required_features: vec![],
                is_macro: false,
            });
        } else if package.either("links").is_some() {
            fail!("it has `links`, but no build script");
        }
        Ok(l)
    }
    /// Are there tests or benchmarks? They are not built here, but a package may have nothing else.
    fn has_tests(&self) -> Result<bool> {
        let is_there =
            |key: &str, folder: &str| Ok(!self.root.tables(key)?.is_empty() || !self.found_in(folder).is_empty());
        Ok(is_there("test", "tests")? || is_there("bench", "benches")?)
    }
    fn library(&self, package: &Table<'a>, name: &str, edition: Edition) -> Result<Option<Target>> {
        let there = self.folder.join("src/lib.rs").exists() && package.truth("autolib")? != Some(false);
        let table = self.root.table("lib")?;
        if table.is_none() && !there {
            return Ok(None);
        }
        // What the manifest does not say is as if it had an empty table.
        let nothing = BTreeMap::new();
        let t = table.unwrap_or(self.root.with(&nothing));
        let name = t.text("name")?.map_or_else(|| name.replace('-', "_"), str::to_string);
        let path = match t.text("path")? {
            Some(p) => p.to_string(),
            None if self.folder.join("src/lib.rs").exists() => "src/lib.rs".into(),
            None if edition == Edition::E2015 && self.folder.join(format!("src/{name}.rs")).exists() => {
                format!("src/{name}.rs")
            }
            None => fail!("cannot find the library `{name}`: name its file in `lib.path`"),
        };
        let said = t.truth("proc-macro")?;
        let types = match t.texts("crate-type")? {
            Some(l) if l.iter().any(|x| x == "proc-macro") => vec![CrateType::ProcMacro],
            Some(l) => l.iter().map(|x| CrateType::parse(x)).collect::<Result<_>>()?,
            None if said == Some(true) => vec![CrateType::ProcMacro],
            None => vec![CrateType::Lib],
        };
        Ok(Some(Target {
            kind: TargetKind::Lib,
            name,
            is_macro: said.unwrap_or(types.contains(&CrateType::ProcMacro)),
            types,
            path: self.folder.join(normal(Path::new(&path))),
            edition: t.text("edition")?.map(Edition::parse).transpose()?.unwrap_or(edition),
            required_features: vec![],
        }))
    }
    /// The files directly in `folder`, and `x/main.rs`: names and paths.
    fn found_in(&self, folder: &str) -> Vec<(String, String)> {
        let Ok(entries) = std::fs::read_dir(self.folder.join(folder)) else {
            return vec![];
        };
        let one = |e: std::fs::DirEntry| {
            let name = e.file_name().into_string().ok().filter(|n| !n.starts_with('.'))?;
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                e.path()
                    .join("main.rs")
                    .exists()
                    .then(|| (name.clone(), format!("{folder}/{name}/main.rs")))
            } else {
                let stem = name.strip_suffix(".rs")?.to_string();
                Some((stem, format!("{folder}/{name}")))
            }
        };
        entries.flatten().filter_map(one).collect()
    }
    /// The programs, or the examples: those of the manifest, and those that are where cargo looks for them.
    fn programs(
        &self,
        package: &Table<'a>,
        kind: TargetKind,
        found: Vec<(String, String)>,
        edition: Edition,
        has_library: bool,
    ) -> Result<Vec<Target>> {
        let (key, automatic) = match kind {
            TargetKind::Bin => ("bin", "autobins"),
            _ => ("example", "autoexamples"),
        };
        let tables = self.root.tables(key)?;
        let mut l = vec![];
        for t in &tables {
            let Some(name) = t.text("name")? else {
                fail!("a `[[{key}]]` has no name")
            };
            let path = match t.text("path")? {
                Some(p) => p.to_string(),
                None => match found.iter().filter(|f| f.0 == name).collect::<Vec<_>>()[..] {
                    [one] => one.1.clone(),
                    [] => match self.old_place(kind, name, edition, has_library) {
                        Some(p) => p,
                        None => fail!("cannot find {key} `{name}`: name its file in `{key}.path`"),
                    },
                    _ => fail!("there are several files for {key} `{name}`: name one in `{key}.path`"),
                },
            };
            let types = match (kind, t.texts("crate-type")?) {
                (TargetKind::Example, Some(l)) if !l.is_empty() => {
                    l.iter().map(|x| CrateType::parse(x)).collect::<Result<_>>()?
                }
                _ => vec![CrateType::Bin],
            };
            l.push(Target {
                kind,
                name: name.into(),
                is_macro: t.truth("proc-macro")?.unwrap_or(types.contains(&CrateType::ProcMacro)),
                types,
                path: self.folder.join(normal(Path::new(&path))),
                edition: t.text("edition")?.map(Edition::parse).transpose()?.unwrap_or(edition),
                required_features: t.texts("required-features")?.unwrap_or_default(),
            });
        }
        // In the first edition one table was enough to stop the search for others.
        let by_default = tables.is_empty() || edition != Edition::E2015;
        if package.truth(automatic)?.unwrap_or(by_default) {
            for (name, path) in found {
                let path = self.folder.join(path);
                if !l.iter().any(|t: &Target| t.name == name || t.path == path) {
                    l.push(Target {
                        kind,
                        name,
                        types: vec![CrateType::Bin],
                        path,
                        edition,
                        required_features: vec![],
                        is_macro: false,
                    });
                }
            }
        }
        l.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(l)
    }
    /// Where a program of the first edition may lie as well.
    fn old_place(&self, kind: TargetKind, name: &str, edition: Edition, has_library: bool) -> Option<String> {
        if kind != TargetKind::Bin || edition != Edition::E2015 {
            return None;
        }
        let own = (!has_library).then(|| format!("src/{name}.rs"));
        own.into_iter()
            .chain(["src/main.rs".into(), "src/bin/main.rs".into()])
            .find(|p| self.folder.join(p).exists())
    }
}
fn requirement(text: &str) -> Result<VersionReq> {
    text.parse().map_err(|e| Error::Said(format!("version `{text}`: {e}")))
}
/// The way from `folder` to `file`.
fn relative(folder: &Path, file: &Path) -> String {
    let file = normal(file);
    let shared = folder.components().zip(file.components()).take_while(|(a, b)| a == b).count();
    let up = folder.components().skip(shared).map(|_| Component::ParentDir);
    let path: PathBuf = up.chain(file.components().skip(shared)).collect();
    path.to_string_lossy().into_owned()
}
