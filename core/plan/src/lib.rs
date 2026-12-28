//! Which calls of the compiler a project needs, from its `Cargo.toml` and `Cargo.lock`, without starting cargo.
//!  Cargo is the judge: the calls are those that it makes. The modules follow the way of a plan: `options` (the
//! command), `config`, `manifest` and `workspace` (what the user has written), `lock` and `packages` (what cargo has
//! chosen), `features`, `profile`, `units` (what is to be done), `calls` (how), and `script` (what only build scripts
//! know).
//!
//! What is not supported is an error that names it. `designs/build/DESIGN.md` says what that is, and why.
mod calls;
mod config;
mod document;
mod error;
mod features;
mod lock;
mod manifest;
mod options;
mod packages;
mod platform;
mod profile;
pub mod script;
mod units;
mod workspace;

pub use config::Environment;
use error::fail;
pub use error::{Error, Result, Wanted};
use features::Wish;
pub use manifest::TargetKind;
use manifest::{FeatureValue, Package, Target};
use options::Names;
pub use options::{Command, Options};
use packages::{PackageId, Packages};
pub use platform::{Cfg, Compiler};
use script::Hears;
use std::path::{Path, PathBuf};
use units::{Maker, Mode};
use workspace::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Library,
    Macro,
    Program,
    /// Runs a build script.
    Run,
}
/// A call of the compiler, or the run of a build script.
#[derive(Clone, Debug)]
pub struct Call {
    pub kind: Kind,
    /// `name v1.2.3`
    pub package: String,
    /// The crate, or the script.
    pub target: String,
    pub target_kind: TargetKind,
    /// Is it what the command asks for, and not only needed for that?
    pub is_root: bool,
    /// The calls that have to be done before, by their places in the plan.
    pub needs: Vec<usize>,
    /// The arguments of the compiler, or the script that runs.
    pub words: Vec<String>,
    pub variables: Vec<(String, String)>,
    /// Where it runs.
    pub folder: PathBuf,
    /// The file that it makes, or the folder `out` of a script.
    pub makes: PathBuf,
    /// What it gets from build scripts, once they have run.
    pub hears: Vec<Hears>,
    pub package_folder: PathBuf,
    /// Is the package one that may be edited?
    pub is_local: bool,
}
/// A program that the user asked for.
#[derive(Clone, Debug)]
pub struct Program {
    pub call: usize,
    pub name: String,
    /// Where the user looks for it.
    pub link: PathBuf,
}
pub struct Plan {
    pub calls: Vec<Call>,
    pub programs: Vec<Program>,
    /// The files that decide the plan: if none has changed, it holds.
    pub files: Vec<PathBuf>,
    /// `target/debug`, or that of a named target.
    pub folder: PathBuf,
    /// Of `run`: the program to run, and what is to run it.
    pub runner: Option<Vec<String>>,
    /// May a process stay behind for the next build?
    pub keep: bool,
    pub warnings: Vec<String>,
}

/// What the process around is like.
pub struct Around {
    pub folder: PathBuf,
    pub environment: Environment,
    pub compiler: Compiler,
    /// The real cargo and rustdoc, for build scripts.
    pub cargo: PathBuf,
    pub rustdoc: PathBuf,
    pub cores: usize,
    /// A folder in `target` for all that is made, so that cargo's is not disturbed.
    pub inside: Option<&'static str>,
}

/// The manifest that `cargo` has to be called with, if it has to do something.
pub fn manifest(options: &Options, folder: &Path) -> Result<PathBuf> {
    match &options.manifest {
        Some(p) => {
            let p = manifest::normal(&folder.join(p));
            if p.is_file() {
                Ok(p)
            } else {
                fail!("manifest path `{}` does not exist", p.display())
            }
        }
        None => workspace::nearest_manifest(folder),
    }
}

pub fn plan(options: &Options, around: &Around) -> Result<Plan> {
    let config = config::Config::read(&around.folder, around.environment.clone())?;
    let mut reader = manifest::Reader::default();
    let current = manifest(options, &around.folder)?;
    let mut workspace = workspace::read(&mut reader, current)?;
    let root = workspace.folder().to_path_buf();
    let lock = root.join("Cargo.lock");
    if !lock.is_file() {
        return Err(Error::AskCargo(Wanted { why: "there is no Cargo.lock".into(), all_platforms: false }));
    }
    let locked = lock::read(&lock)?;
    let document = reader.document(&workspace.root)?;
    let profiles = {
        let table = document.root().table("profile")?;
        profile::Profiles::new(&options.profile, table.as_ref(), &config)?
    };
    let packages = Packages::new(reader, &mut workspace, locked, &config.home)?;

    let triple = options.target.clone().or(config.target()?);
    let target = |triple: Option<&str>, with_flags: bool| -> Result<platform::Target> {
        let name = triple.unwrap_or(&around.compiler.host).to_string();
        // Flags may depend on what the target is, and the other way round.
        let (cfg, libraries) = around.compiler.target(triple, &[])?;
        let flags = if with_flags { config.flags(&name, &cfg)? } else { vec![] };
        let (cfg, libraries) = if flags.is_empty() {
            (cfg, libraries)
        } else {
            around.compiler.target(triple, &flags)?
        };
        let (linker, runner) = (config.linker(&name, &cfg)?, config.runner(&name, &cfg)?);
        Ok(platform::Target { triple: name, cfg, libraries, flags, linker, runner })
    };
    let host = target(None, triple.is_none())?;
    let target = match &triple {
        Some(t) => target(Some(t), true)?,
        None => host.clone(),
    };

    let chosen = chosen(options, &workspace, &packages)?;
    let with_dev = options.only.as_ref().is_some_and(|o| o.examples != Names::None);
    let wishes = wishes(options, &workspace, &packages, &chosen)?;
    let features = features::solve(&packages, &wishes, workspace.resolver, (&host, &target), with_dev)?;
    let mode = if options.command == Command::Check {
        Mode::Check
    } else {
        Mode::Build
    };
    let mut roots = vec![];
    for id in &chosen {
        for i in targets(options, &packages, &features, *id)? {
            roots.push((*id, i));
        }
    }
    let mut warnings = missing(options, &packages, &chosen, &roots)?;
    let maker = Maker {
        packages: &packages,
        features: &features,
        profiles: &profiles,
        host: &host,
        target: &target,
        is_cross: triple.is_some(),
    };
    let graph = maker.graph(&roots, mode)?;
    is_new_enough(&packages, &graph, &around.compiler)?;

    let target_dir = match &options.target_dir {
        Some(d) => around.folder.join(d),
        None => config.target_dir()?.unwrap_or_else(|| root.join("target")),
    };
    let mut target_dir = manifest::normal(&target_dir);
    target_dir.extend(around.inside);
    let variables = config.variables()?;
    let setting = calls::Setting {
        packages: &packages,
        graph: &graph,
        compiler: &around.compiler,
        host: &host,
        target: &target,
        is_cross: triple.is_some(),
        is_release: profiles.is_release,
        root: &root,
        target_dir: &target_dir,
        profile_folder: &profiles.folder,
        jobs: options.jobs.unwrap_or(around.cores),
        variables: &variables,
        cargo: &around.cargo,
        rustdoc: &around.rustdoc,
    };
    let calls = calls::calls(&setting)?;
    let mut folder = target_dir.clone();
    folder.extend(triple.as_deref());
    folder.push(&profiles.folder);
    let programs = programs(&calls, &folder);
    warnings.extend(for_c(&packages, &roots)?);
    let mut files: Vec<PathBuf> = packages.files();
    files.extend(config.paths().map(Path::to_path_buf));
    files.push(lock);
    files.sort();
    files.dedup();
    Ok(Plan {
        calls,
        programs,
        files,
        folder,
        runner: target.runner.clone(),
        keep: config.keep()?,
        warnings,
    })
}

/// The members that the command is about.
fn chosen(options: &Options, workspace: &Workspace, packages: &Packages) -> Result<Vec<PackageId>> {
    let named = |spec: &String| -> Result<Vec<PackageId>> {
        let pattern = spec.contains(['*', '?', '[']).then(|| glob::Pattern::new(spec));
        let mut l = vec![];
        for id in &packages.members {
            let p = packages.get(*id)?;
            let fits = match &pattern {
                Some(Ok(g)) => g.matches(&p.name),
                Some(Err(e)) => fail!("cannot read the pattern `{spec}`: {e}"),
                None => profile::names(spec, &p)?,
            };
            if fits {
                l.push(*id);
            }
        }
        if l.is_empty() {
            fail!("package `{spec}` is not in the workspace `{}`", workspace.folder().display());
        }
        Ok(l)
    };
    let mut l = vec![];
    if options.whole_workspace {
        let mut out = vec![];
        for spec in &options.excluded {
            out.extend(named(spec)?);
        }
        l.extend(packages.members.iter().copied().filter(|m| !out.contains(m)));
    } else if options.packages.is_empty() {
        l.extend(workspace.default_members.iter().map(|i| packages.members[*i]));
    } else {
        for spec in &options.packages {
            l.extend(named(spec)?);
        }
    }
    l.sort();
    l.dedup();
    if l.is_empty() {
        fail!("the workspace `{}` has no members", workspace.folder().display());
    }
    Ok(l)
}

/// The features that the command turns on, for each member.
fn wishes(
    options: &Options,
    workspace: &Workspace,
    packages: &Packages,
    chosen: &[PackageId],
) -> Result<Vec<(PackageId, Wish)>> {
    let asked: Vec<FeatureValue> = options.features.iter().map(|f| FeatureValue::parse(f)).collect();
    let is_plain = asked.is_empty() && !options.all_features && !options.no_default_features;
    let mut found = vec![false; asked.len()];
    let mut l = vec![];
    // Before the second resolver the features were those of the package in this folder, which counted always.
    let current = packages
        .members
        .iter()
        .position(|m| packages.get(*m).is_ok_and(|p| p.manifest == workspace.current));
    let is_old = workspace.resolver == workspace::Resolver::Joined && !workspace.is_virtual;
    for (i, id) in packages.members.iter().enumerate() {
        if is_old && current == Some(i) {
            let wish = Wish {
                features: asked.clone(),
                all: options.all_features,
                no_default: options.no_default_features,
            };
            found.fill(true);
            l.push((*id, wish));
            continue;
        }
        if !chosen.contains(id) {
            continue;
        }
        if is_old {
            l.push((*id, Wish { all: options.all_features, ..Default::default() }));
            continue;
        }
        let p = packages.get(*id)?;
        let has = |f: &std::rc::Rc<str>| p.features.contains_key(f);
        let mut features = vec![];
        for (f, found) in asked.iter().zip(&mut found) {
            let own = match f {
                FeatureValue::Feature(n) if has(n) => f.clone(),
                FeatureValue::Of { dependency, .. } if p.dependencies.iter().any(|d| d.name == *dependency) => {
                    f.clone()
                }
                FeatureValue::Of { dependency, feature, .. } if **dependency == *p.name && has(feature) => {
                    FeatureValue::Feature(feature.clone())
                }
                _ => continue,
            };
            *found = true;
            features.push(own);
        }
        l.push((*id, Wish { features, all: options.all_features, no_default: options.no_default_features }));
    }
    match options.features.iter().zip(found).find(|x| !x.1) {
        Some((f, _)) if !is_plain => fail!("none of the selected packages has the feature `{f}`"),
        _ => Ok(l),
    }
}

/// The targets of a member that the command is about, by their places.
fn targets(options: &Options, packages: &Packages, features: &features::Features, id: PackageId) -> Result<Vec<usize>> {
    let p = packages.get(id)?;
    let own: Vec<_> = [features::For::Program, features::For::Build]
        .into_iter()
        .flat_map(|w| features.of(id, w))
        .collect();
    let mut l = vec![];
    for (i, t) in p.targets.iter().enumerate() {
        let (is_wanted, by_name) = match (&options.only, t.kind) {
            (_, TargetKind::Script) => (false, false),
            (None, TargetKind::Lib) => (options.command != Command::Run, false),
            (None, TargetKind::Bin) => {
                (options.command != Command::Run || is_the_one(&p, t), options.command == Command::Run)
            }
            (None, TargetKind::Example) => (false, false),
            (Some(o), TargetKind::Lib) => (o.library, false),
            (Some(o), TargetKind::Bin) => of_names(&o.programs, &t.name),
            (Some(o), TargetKind::Example) => of_names(&o.examples, &t.name),
        };
        if !is_wanted {
            continue;
        }
        let missing: Vec<_> = t
            .required_features
            .iter()
            .filter(|f| !has_feature(packages, features, id, &own, f))
            .collect();
        match (missing.is_empty(), by_name) {
            (true, _) => l.push(i),
            (false, false) => {}
            (false, true) => fail!(
                "`{}` of {} needs the features {}: `--features=\"{}\"`",
                t.name,
                p.title(),
                t.required_features.join(", "),
                t.required_features.join(" ")
            ),
        }
    }
    Ok(l)
}
fn of_names(names: &Names, name: &str) -> (bool, bool) {
    match names {
        Names::None => (false, false),
        Names::All => (true, false),
        Names::These(l) => (l.iter().any(|n| glob::Pattern::new(n).is_ok_and(|g| g.matches(name))), true),
    }
}
/// Of several programs `run` takes the one that the manifest names.
fn is_the_one(p: &Package, t: &Target) -> bool {
    p.default_run.as_ref().is_none_or(|n| *n == t.name)
}
/// `x`, or `dependency/x`.
fn has_feature(
    packages: &Packages,
    features: &features::Features,
    id: PackageId,
    own: &[std::rc::Rc<str>],
    f: &str,
) -> bool {
    match FeatureValue::parse(f) {
        FeatureValue::Of { dependency, feature, .. } => {
            let (Ok(p), Ok(edges)) = (packages.get(id), packages.edges(id)) else {
                return false;
            };
            edges.iter().any(|e| {
                e.dependencies.iter().any(|i| p.dependencies[*i].name == dependency)
                    && features.of(e.to, features::For::Program).contains(&feature)
            })
        }
        _ => own.iter().any(|o| **o == *f),
    }
}
/// Names that the command says and nobody has; and what `run` needs.
fn missing(
    options: &Options,
    packages: &Packages,
    chosen: &[PackageId],
    roots: &[(PackageId, usize)],
) -> Result<Vec<String>> {
    if let Some(o) = &options.only {
        for (names, kind) in [(&o.programs, TargetKind::Bin), (&o.examples, TargetKind::Example)] {
            let Names::These(l) = names else { continue };
            for n in l {
                let mut there = false;
                for (id, i) in roots {
                    let t = &packages.get(*id)?.targets[*i];
                    there |= t.kind == kind && of_names(&Names::These(vec![n.clone()]), &t.name).0;
                }
                if !there {
                    fail!("no program or example `{n}` in the selected packages");
                }
            }
        }
        if o.library
            && !roots
                .iter()
                .any(|(id, i)| packages.get(*id).is_ok_and(|p| p.targets[*i].kind == TargetKind::Lib))
        {
            fail!("no library in the selected packages");
        }
    }
    if options.command == Command::Run && roots.len() != 1 {
        let mut names = vec![];
        for id in chosen {
            let p = packages.get(*id)?;
            names.extend(p.targets.iter().filter(|t| t.kind == TargetKind::Bin).map(|t| t.name.clone()));
        }
        if names.is_empty() {
            fail!("there is no program to run");
        }
        fail!("which program is to run? Name it with `--bin`, or in `default-run`: {}", names.join(", "));
    }
    Ok(if roots.is_empty() {
        vec!["there is nothing to build".into()]
    } else {
        vec![]
    })
}
/// Libraries for C are not made yet: told, as the user may wait for one.
fn for_c(packages: &Packages, roots: &[(PackageId, usize)]) -> Result<Vec<String>> {
    let mut l = vec![];
    for (id, i) in roots {
        let p = packages.get(*id)?;
        let t = &p.targets[*i];
        for x in t
            .types
            .iter()
            .map(|t| t.name())
            .filter(|n| ["cdylib", "staticlib", "dylib"].contains(n))
        {
            l.push(format!("the {x} of {} is not made: derust cannot do that yet", p.title()));
        }
    }
    Ok(l)
}
fn is_new_enough(packages: &Packages, graph: &units::Graph, compiler: &Compiler) -> Result<()> {
    for u in &graph.units {
        let p = packages.get(u.package)?;
        let Some(wanted) = &p.rust_version else { continue };
        let numbers: Vec<u64> = wanted.split(['.', '-']).filter_map(|n| n.parse().ok()).collect();
        let v = &compiler.version;
        if numbers > vec![v.major, v.minor, v.patch] {
            fail!("{} needs rustc {wanted}, and this is {v}", p.title());
        }
    }
    Ok(())
}
fn programs(calls: &[Call], folder: &Path) -> Vec<Program> {
    let of = |(i, c): (usize, &Call)| {
        let place = match c.target_kind {
            TargetKind::Bin => folder.to_path_buf(),
            TargetKind::Example => folder.join("examples"),
            _ => return None,
        };
        (c.kind == Kind::Program).then(|| Program { call: i, name: c.target.clone(), link: place.join(&c.target) })
    };
    calls.iter().enumerate().filter_map(of).collect()
}

impl Plan {
    /// As the engine reads it, see the top of `project.rs`: a line for each call, with 0x1f between its words.
    pub fn text(&self) -> String {
        self.calls.iter().map(|c| c.text(false, Some) + "\n").collect()
    }
}
impl Call {
    /// Its line. A value that has 0x1f itself, as `CARGO_ENCODED_RUSTFLAGS`, has 0x1b for that.
    /// `is_old`: a script that need not run again, as its output is still there. `number`: which line a call
    /// has; what has none is not to be done.
    pub fn text(&self, is_old: bool, number: impl Fn(usize) -> Option<usize>) -> String {
        let kind = match self.kind {
            Kind::Library => "L",
            Kind::Run if is_old => "O",
            Kind::Run => "R",
            Kind::Program | Kind::Macro => "P",
        };
        let needs: Vec<String> = match is_old {
            true => vec![],
            false => self.needs.iter().filter_map(|n| number(*n)).map(|n| n.to_string()).collect(),
        };
        let mut l = vec![kind.to_string(), needs.join(" ")];
        l.extend(self.words.iter().cloned());
        l.extend(
            self.variables
                .iter()
                .map(|(n, v)| format!("\x1e{n}={}", v.replace('\x1f', "\x1b"))),
        );
        l.push(format!("\x1d{}", self.folder.display()));
        if !is_old {
            l.extend(
                self.hears
                    .iter()
                    .filter_map(|h| Some(format!("\x1c{}", h.with_run(number(h.run())?).text()))),
            );
        }
        // A line is a call, whatever a description has in it.
        l.join("\x1f").replace(['\r', '\n'], " ")
    }
}
