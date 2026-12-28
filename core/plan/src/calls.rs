//! The calls of the compiler and of build scripts for the units: arguments, variables and folders, as cargo has them.
use crate::error::{Error, Result};
use crate::manifest::{CrateType, Package, TargetKind};
use crate::packages::Packages;
use crate::platform::{Compiler, Target};
use crate::profile::{Lto, Profile, Strip};
use crate::script::{variable_name, Hears};
use crate::units::{Graph, Mode, Side, UnitId};
use crate::{Call, Kind};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// All that decides the calls besides the units.
pub struct Setting<'a> {
    pub packages: &'a Packages,
    pub graph: &'a Graph,
    pub compiler: &'a Compiler,
    pub host: &'a Target,
    pub target: &'a Target,
    pub is_cross: bool,
    pub is_release: bool,
    /// The folder of the manifest of the workspace.
    pub root: &'a Path,
    /// `target`, and in it the folder of the profile.
    pub target_dir: &'a Path,
    pub profile_folder: &'a str,
    pub jobs: usize,
    /// `[env]`
    pub variables: &'a [(String, String)],
    /// The real one, which build scripts may call.
    pub cargo: &'a Path,
    pub rustdoc: &'a Path,
}
/// What the bitcode of a crate is needed for. The compiler makes none, but gets the words that rustc would.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Bitcode {
    Run(Option<String>),
    Off,
    Only,
    Both,
    No,
}

pub fn calls(s: &Setting) -> Result<Vec<Call>> {
    let mut m = Making {
        s,
        hashes: HashMap::new(),
        lto: bitcode(s)?,
        linked: HashMap::new(),
        number: HashMap::new(),
        calls: vec![],
    };
    for root in &s.graph.roots {
        m.call(*root)?;
    }
    Ok(m.calls)
}

struct Making<'a> {
    s: &'a Setting<'a>,
    hashes: HashMap<UnitId, u64>,
    lto: HashMap<UnitId, Bitcode>,
    linked: HashMap<UnitId, Rc<[UnitId]>>,
    number: HashMap<UnitId, usize>,
    calls: Vec<Call>,
}
/// `name=value` behind `-C`.
fn code(words: &mut Vec<String>, option: String) {
    words.extend(["-C".into(), option]);
}
impl Making<'_> {
    /// The call for a unit, after those of all that it needs. Its number.
    fn call(&mut self, id: UnitId) -> Result<usize> {
        if let Some(n) = self.number.get(&id) {
            return Ok(*n);
        }
        let mut needs = BTreeSet::new();
        for n in self.s.graph.needs(id) {
            needs.insert(self.call(n.unit)?);
        }
        let unit = &self.s.graph[id];
        let package = self.s.packages.get(unit.package)?;
        let mut call = if unit.mode == Mode::Run {
            self.run(id, &package)?
        } else {
            self.compile(id, &package)?
        };
        needs.extend(call.hears.iter().map(|h| h.run()));
        call.needs = needs.into_iter().collect();
        self.calls.push(call);
        self.number.insert(id, self.calls.len() - 1);
        Ok(self.calls.len() - 1)
    }

    // ---- where things are ----

    /// The folder for what is made for a side.
    fn place(&self, side: Side) -> PathBuf {
        let mut p = self.s.target_dir.to_path_buf();
        if side == Side::Target && self.s.is_cross {
            p.push(&self.s.target.triple);
        }
        p.join(self.s.profile_folder)
    }
    /// What makes a unit another one than all others. It is in the names of its files and of its symbols.
    fn hash(&mut self, id: UnitId) -> Result<u64> {
        if let Some(h) = self.hashes.get(&id) {
            return Ok(*h);
        }
        let mut below = vec![];
        for n in self.s.graph.needs(id) {
            below.push(self.hash(n.unit)?);
        }
        below.sort();
        let unit = &self.s.graph[id];
        let package = self.s.packages.get(unit.package)?;
        let target = &package.targets[unit.target];
        let flags = &self.platform(unit.side).flags;
        let mut h = DefaultHasher::new();
        (&package.name, package.version.to_string(), &package.source).hash(&mut h);
        (&unit.features, &unit.profile, unit.side, unit.mode, target.kind, &target.name).hash(&mut h);
        (&self.s.compiler.says, flags, &self.lto.get(&id), below).hash(&mut h);
        if unit.side == Side::Target {
            self.s.target.triple.hash(&mut h);
        }
        let h = h.finish();
        self.hashes.insert(id, h);
        Ok(h)
    }
    fn platform(&self, side: Side) -> &Target {
        match side {
            Side::Host => self.s.host,
            Side::Target => self.s.target,
        }
    }
    /// Where a unit puts what it makes: each has a folder of its own.
    fn folder_of(&mut self, id: UnitId, package: &Package) -> Result<PathBuf> {
        let hash = self.hash(id)?;
        let unit = &self.s.graph[id];
        Ok(self
            .place(unit.side)
            .join("build")
            .join(&package.name)
            .join(format!("{hash:016x}/out")))
    }
    /// The end of the names of the files of a unit. A program and a library for C have just their names.
    fn extra(&mut self, id: UnitId, package: &Package) -> Result<String> {
        let unit = &self.s.graph[id];
        let target = &package.targets[unit.target];
        let is_for_c = target.types.iter().any(|t| matches!(t, CrateType::Dylib | CrateType::Cdylib));
        let is_program = target.kind == TargetKind::Script || target.is_program();
        if unit.mode != Mode::Check && (is_for_c || is_program) {
            return Ok(String::new());
        }
        Ok(format!("-{:016x}", self.hash(id)?))
    }

    // ---- the compiler ----

    fn compile(&mut self, id: UnitId, package: &Package) -> Result<Call> {
        let s = self.s;
        let unit = &s.graph[id];
        let (target, p) = (&package.targets[unit.target], &*unit.profile);
        let platform = self.platform(unit.side).clone();
        let is_check = unit.mode == Mode::Check;
        let is_rlib = target.kind != TargetKind::Script && target.types.iter().all(|t| t.is_rlib());
        let (folder, file) = match target.path.strip_prefix(s.root) {
            Ok(rest) if package.is_local() => (s.root.to_path_buf(), rest.to_path_buf()),
            _ => (package.root.clone(), target.path.clone()),
        };
        let mut w: Vec<String> = vec!["--crate-name".into(), target.crate_name()];
        w.push(format!("--edition={}", target.edition.name()));
        w.push(file.to_string_lossy().into_owned());
        for t in &target.types {
            w.extend(["--crate-type".into(), t.name().into()]);
        }
        w.push(match (is_check, is_rlib) {
            (true, _) => "--emit=dep-info,metadata".into(),
            (false, true) => "--emit=dep-info,metadata,link".into(),
            (false, false) => "--emit=dep-info,link".into(),
        });
        let is_primary = self.is_primary(id);
        if target.is_macro || target.types.contains(&CrateType::Dylib) && !is_primary {
            code(&mut w, "prefer-dynamic".into());
        }
        self.of_profile(&mut w, id, p);
        if package.is_local() {
            w.extend(package.lints.iter().cloned());
        }
        checks(&mut w, p);
        for f in unit.features.iter() {
            w.extend(["--cfg".into(), format!("feature=\"{f}\"")]);
        }
        let known: Vec<String> = package.features.keys().map(|f| format!("\"{f}\"")).collect();
        w.extend(["--check-cfg".into(), "cfg(docsrs,test)".into()]);
        w.extend(["--check-cfg".into(), format!("cfg(feature, values({}))", known.join(", "))]);
        code(&mut w, format!("metadata={:016x}", self.hash(id)?));
        let extra = self.extra(id, package)?;
        if !extra.is_empty() {
            code(&mut w, format!("extra-filename={extra}"));
        }
        if p.rpath {
            code(&mut w, "rpath".into());
        }
        let out = self.folder_of(id, package)?;
        w.extend(["--out-dir".into(), out.to_string_lossy().into_owned()]);
        if unit.side == Side::Target && s.is_cross {
            w.extend(["--target".into(), platform.triple.clone()]);
        }
        if let Some(l) = &platform.linker {
            code(&mut w, format!("linker={l}"));
        }
        if p.incremental {
            code(&mut w, format!("incremental={}", self.place(unit.side).join("incremental").display()));
        }
        match &p.strip {
            Strip::Named(n) => code(&mut w, format!("strip={n}")),
            Strip::Default | Strip::None => {}
        }
        for folder in self.indirect(id)? {
            w.extend(["-L".into(), format!("dependency={}", folder.display())]);
        }
        if unit.side == Side::Target && s.is_cross {
            // The same place for the host, as cargo has it.
            let hash = self.hash(id)?;
            let there = self
                .place(Side::Host)
                .join("build")
                .join(&package.name)
                .join(format!("{hash:016x}/out"));
            w.extend(["-L".into(), format!("dependency={}", there.display())]);
        }
        self.externs(&mut w, id, is_rlib)?;
        if target.is_macro {
            w.extend(["--extern".into(), "proc_macro".into()]);
        }
        if !package.is_local() {
            w.extend(["--cap-lints".into(), "allow".into()]);
        }
        w.extend(platform.flags.iter().cloned());

        let mut v = self.variables(package);
        if target.is_program() {
            v.push(("CARGO_BIN_NAME".into(), target.name.clone()));
        }
        v.push(("CARGO_CRATE_NAME".into(), target.crate_name()));
        if is_primary {
            v.push(("CARGO_PRIMARY_PACKAGE".into(), "1".into()));
        }
        if let Some(run) = s.graph.script(id) {
            v.push(("OUT_DIR".into(), self.folder_of(run, package)?.to_string_lossy().into_owned()));
        }
        let kind = match target.kind {
            _ if target.types == [CrateType::ProcMacro] => Kind::Macro,
            _ if is_check || is_rlib => Kind::Library,
            TargetKind::Lib => Kind::Library,
            _ => Kind::Program,
        };
        Ok(Call {
            kind,
            package: package.title(),
            target: target.name.clone(),
            target_kind: target.kind,
            is_root: s.graph.roots.contains(&id),
            needs: vec![],
            words: w,
            variables: self.with_those_of_user(v),
            folder,
            makes: self.file(id)?,
            hears: self.hears(id, package)?,
            package_folder: package.root.clone(),
            is_local: package.is_local(),
        })
    }
    fn is_primary(&self, id: UnitId) -> bool {
        self.s
            .graph
            .roots
            .iter()
            .any(|r| self.s.graph[*r].package == self.s.graph[id].package)
    }
    fn of_profile(&self, w: &mut Vec<String>, id: UnitId, p: &Profile) {
        if p.opt_level != "0" {
            code(w, format!("opt-level={}", p.opt_level));
        }
        if p.aborts {
            code(w, "panic=abort".into());
        }
        match &self.lto[&id] {
            Bitcode::Run(None) => code(w, "lto".into()),
            Bitcode::Run(Some(name)) => code(w, format!("lto={name}")),
            Bitcode::Off => {
                code(w, "lto=off".into());
                code(w, "embed-bitcode=no".into());
            }
            Bitcode::Only => code(w, "linker-plugin-lto".into()),
            Bitcode::Both => {}
            Bitcode::No => code(w, "embed-bitcode=no".into()),
        }
        if let Some(n) = p.codegen_units {
            code(w, format!("codegen-units={n}"));
        }
        if !p.debug.is_empty() {
            code(w, format!("debuginfo={}", p.debug));
            let splits = &self.platform(self.s.graph[id].side).splits;
            if let Some(split) = p.split_debuginfo.as_ref().filter(|s| splits.contains(s)) {
                code(w, format!("split-debuginfo={split}"));
            }
        }
    }
    /// The folders of the crates that those below a unit need: the compiler finds them there. What a macro needs is in
    /// it.
    fn indirect(&mut self, id: UnitId) -> Result<BTreeSet<PathBuf>> {
        let s = self.s;
        let near = |id: UnitId| s.graph.needs(id).iter().map(|n| n.unit);
        let target = |id: UnitId| -> Result<(bool, bool)> {
            let unit = &s.graph[id];
            let package = s.packages.get(unit.package)?;
            let t = &package.targets[unit.target];
            Ok((t.kind == TargetKind::Script, t.types.contains(&CrateType::ProcMacro)))
        };
        let (mut found, mut seen, mut todo) = (HashSet::new(), HashSet::new(), vec![]);
        for n in near(id) {
            if !target(n)?.0 {
                todo.push(n);
            }
        }
        while let Some(n) = todo.pop() {
            if !seen.insert(n) || target(n)?.1 {
                continue;
            }
            for m in near(n) {
                if !target(m)?.0 {
                    found.insert(m);
                    todo.push(m);
                }
            }
        }
        let mut folders = BTreeSet::new();
        for n in found {
            let package = s.packages.get(s.graph[n].package)?;
            folders.insert(self.folder_of(n, &package)?);
        }
        Ok(folders)
    }
    fn externs(&mut self, w: &mut Vec<String>, id: UnitId, is_rlib: bool) -> Result<()> {
        let s = self.s;
        for n in s.graph.needs(id) {
            let theirs = &s.graph[n.unit];
            let package = s.packages.get(theirs.package)?;
            let library = &package.targets[theirs.target];
            if !library.is_linkable() || theirs.mode == Mode::Run {
                continue;
            }
            let start = self.folder_of(n.unit, &package)?.join(format!(
                "lib{}{}",
                library.crate_name(),
                self.extra(n.unit, &package)?
            ));
            let start = start.to_string_lossy();
            let theirs_is_rlib = library.types.iter().all(|t| t.is_rlib());
            let of_metadata =
                theirs.mode == Mode::Check || is_rlib && s.graph[id].mode == Mode::Build && theirs_is_rlib;
            let mut add = |ending: &str| w.extend(["--extern".into(), format!("{}={start}{ending}", n.name)]);
            if of_metadata {
                add(".rmeta");
                continue;
            }
            for t in library.types.iter().filter(|t| t.is_linkable()) {
                add(if t.is_rlib() { ".rlib" } else { shared_ending(s.host) });
            }
        }
        Ok(())
    }
    /// The file that a unit makes, or that others are made from.
    fn file(&mut self, id: UnitId) -> Result<PathBuf> {
        let unit = &self.s.graph[id];
        let package = self.s.packages.get(unit.package)?;
        let target = &package.targets[unit.target];
        let start = format!("{}{}", target.crate_name(), self.extra(id, &package)?);
        let name = match target.types.first() {
            _ if unit.mode == Mode::Check => format!("lib{start}.rmeta"),
            Some(CrateType::Bin) | None => start,
            Some(CrateType::Lib | CrateType::Rlib) => format!("lib{start}.rlib"),
            Some(CrateType::Staticlib) => format!("lib{start}.a"),
            Some(_) => format!("lib{start}{}", shared_ending(self.s.host)),
        };
        Ok(self.folder_of(id, &package)?.join(name))
    }

    // ---- build scripts ----

    fn run(&mut self, id: UnitId, package: &Package) -> Result<Call> {
        let s = self.s;
        let unit = &s.graph[id];
        let target = &package.targets[unit.target];
        let script = s.graph.needs(id).iter().map(|n| n.unit).find(|n| s.graph[*n].mode != Mode::Run);
        let program = self.file(script.expect("a script is compiled before it runs"))?;
        let platform = self.platform(unit.side).clone();
        let out = self.folder_of(id, package)?;
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let mut v = self.variables(package);
        let mut add = |name: &str, value: String| v.push((name.into(), value));
        add("OUT_DIR", text(&out));
        add("NUM_JOBS", s.jobs.to_string());
        add("TARGET", platform.triple.clone());
        add("DEBUG", (!unit.profile.debug.is_empty()).to_string());
        add("OPT_LEVEL", unit.profile.opt_level.clone());
        add("PROFILE", if s.is_release { "release" } else { "debug" }.into());
        add("HOST", s.compiler.host.clone());
        add("RUSTC", text(&s.compiler.path));
        add("RUSTDOC", text(s.rustdoc));
        // Who runs it puts its own pipe there.
        add("CARGO_MAKEFLAGS", "-j --jobserver-fds=8,9 --jobserver-auth=8,9".into());
        add("CARGO_TRIM_PATHS_SCOPE", "none".into());
        add("CARGO_TRIM_PATHS_REMAP", String::new());
        if let Some(l) = &platform.linker {
            add("RUSTC_LINKER", l.clone());
        }
        if let Some(l) = &package.links {
            add("CARGO_MANIFEST_LINKS", l.clone());
        }
        for f in unit.features.iter() {
            add(&format!("CARGO_FEATURE_{}", variable_name(f)), "1".into());
        }
        let features: Vec<&str> = unit.features.iter().map(|f| &**f).collect();
        let mut cfgs: Vec<(&str, Vec<&str>)> = vec![("feature", features)];
        if unit.profile.debug_assertions {
            cfgs.push(("debug_assertions", vec![]));
        }
        for c in platform.cfg.iter().filter(|c| c.name != "debug_assertions") {
            let place = match cfgs.iter().position(|x| x.0 == c.name) {
                Some(i) => i,
                None => {
                    cfgs.push((&c.name, vec![]));
                    cfgs.len() - 1
                }
            };
            cfgs[place].1.extend(c.value.as_deref());
        }
        for (name, values) in cfgs {
            add(&format!("CARGO_CFG_{}", variable_name(name)), values.join(","));
        }
        add("CARGO_ENCODED_RUSTFLAGS", platform.flags.join("\x1f"));
        // Where a script may find libraries that others have made.
        let own = self.place(unit.side);
        let mut l = vec![text(&own), text(&s.host.libraries)];
        let name = if s.host.triple.contains("-apple-") {
            "DYLD_FALLBACK_LIBRARY_PATH"
        } else {
            "LD_LIBRARY_PATH"
        };
        l.extend(std::env::var(name).ok());
        v.push((name.into(), l.join(":")));

        let mut hears = vec![];
        for n in s
            .graph
            .needs(id)
            .iter()
            .map(|n| n.unit)
            .filter(|n| s.graph[*n].mode == Mode::Run)
        {
            let theirs = s.packages.get(s.graph[n].package)?;
            let links = theirs
                .links
                .clone()
                .ok_or_else(|| Error::Said(format!("{} has no `links`", theirs.title())))?;
            hears.push(Hears::Metadata { run: self.number[&n], links });
        }
        Ok(Call {
            kind: Kind::Run,
            package: package.title(),
            target: target.name.clone(),
            target_kind: target.kind,
            is_root: false,
            needs: vec![],
            words: vec![text(&program)],
            variables: self.with_those_of_user(v),
            folder: package.root.clone(),
            makes: out,
            hears,
            package_folder: package.root.clone(),
            is_local: package.is_local(),
        })
    }
    fn hears(&mut self, id: UnitId, package: &Package) -> Result<Vec<Hears>> {
        let unit = &self.s.graph[id];
        let target = &package.targets[unit.target];
        let own = self.s.graph.script(id);
        let mut l = vec![];
        for run in self.linked(id)?.iter() {
            let number = self.call(*run)?;
            l.push(if Some(*run) == own {
                let libraries = target.kind == TargetKind::Lib || package.library().is_none();
                Hears::Own { run: number, libraries, kind: target.kind, name: target.name.clone() }
            } else {
                Hears::Paths { run: number }
            });
        }
        Ok(l)
    }
    /// The runs of build scripts that say something about the libraries in a crate: its own, and those below it.
    fn linked(&mut self, id: UnitId) -> Result<Rc<[UnitId]>> {
        if let Some(l) = self.linked.get(&id) {
            return Ok(l.clone());
        }
        let s = self.s;
        let mut l: Vec<UnitId> = s.graph.script(id).into_iter().collect();
        let mut seen: HashSet<UnitId> = l.iter().copied().collect();
        for n in s.graph.needs(id) {
            let unit = &s.graph[n.unit];
            let package = s.packages.get(unit.package)?;
            let target = &package.targets[unit.target];
            if unit.mode == Mode::Run || target.is_for_host() || !target.is_linkable() {
                continue;
            }
            for run in self.linked(n.unit)?.iter() {
                if seen.insert(*run) {
                    l.push(*run);
                }
            }
        }
        let l: Rc<[UnitId]> = l.into();
        self.linked.insert(id, l.clone());
        Ok(l)
    }

    // ---- variables ----

    fn variables(&self, package: &Package) -> Vec<(String, String)> {
        let v = &package.version;
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let mut l: Vec<(String, String)> = vec![
            ("CARGO".into(), text(self.s.cargo)),
            ("CARGO_MANIFEST_DIR".into(), text(&package.root)),
            ("CARGO_MANIFEST_PATH".into(), text(&package.manifest)),
            ("CARGO_PKG_VERSION_MAJOR".into(), v.major.to_string()),
            ("CARGO_PKG_VERSION_MINOR".into(), v.minor.to_string()),
            ("CARGO_PKG_VERSION_PATCH".into(), v.patch.to_string()),
            ("CARGO_PKG_VERSION_PRE".into(), v.pre.to_string()),
            ("CARGO_PKG_VERSION".into(), v.to_string()),
            ("CARGO_PKG_NAME".into(), package.name.clone()),
        ];
        l.extend(package.environment.iter().map(|(n, v)| (n.to_string(), v.clone())));
        l
    }
    /// Those of `[env]` never change what cargo says itself.
    fn with_those_of_user(&self, mut l: Vec<(String, String)>) -> Vec<(String, String)> {
        for (name, value) in self.s.variables {
            if !l.iter().any(|x| x.0 == *name) {
                l.push((name.clone(), value.clone()));
            }
        }
        l
    }
}
/// The ending of a shared library, which a macro is.
fn shared_ending(host: &Target) -> &'static str {
    if host.triple.contains("-apple-") {
        ".dylib"
    } else {
        ".so"
    }
}
/// Overflow is checked if assertions are, unless something else is said.
fn checks(w: &mut Vec<String>, p: &Profile) {
    let is_usual = p.debug_assertions == (p.opt_level == "0");
    if !is_usual {
        code(w, format!("debug-assertions={}", if p.debug_assertions { "on" } else { "off" }));
    }
    if p.overflow_checks != p.debug_assertions {
        code(w, format!("overflow-checks={}", if p.overflow_checks { "on" } else { "off" }));
    }
}

/// The rules of cargo's `lto.rs`.
fn bitcode(s: &Setting) -> Result<HashMap<UnitId, Bitcode>> {
    let mut found = HashMap::new();
    for root in &s.graph.roots {
        let unit = &s.graph[*root];
        let package = s.packages.get(unit.package)?;
        let target = &package.targets[unit.target];
        let start = match unit.profile.lto {
            Lto::No => Bitcode::No,
            Lto::Off => Bitcode::Off,
            _ if target.is_for_host() => Bitcode::No,
            _ if needs_object(&target.types) => with_object(&target.types),
            _ => Bitcode::Only,
        };
        bitcode_of(s, *root, start, &mut found)?;
    }
    Ok(found)
}
fn needs_object(types: &[CrateType]) -> bool {
    types.iter().any(|t| !t.is_rlib())
}
fn with_object(types: &[CrateType]) -> Bitcode {
    if types.iter().all(|t| *t == CrateType::Dylib) {
        Bitcode::No
    } else {
        Bitcode::Both
    }
}
fn bitcode_of(s: &Setting, id: UnitId, above: Bitcode, found: &mut HashMap<UnitId, Bitcode>) -> Result<()> {
    let unit = &s.graph[id];
    let package = s.packages.get(unit.package)?;
    let target = &package.targets[unit.target];
    let ends = |t: &CrateType| matches!(t, CrateType::Bin | CrateType::Staticlib | CrateType::Cdylib);
    let own = if target.is_for_host() {
        Bitcode::No
    } else if target.types.iter().all(ends) {
        match &unit.profile.lto {
            Lto::Named(n) => Bitcode::Run(Some(n.clone())),
            Lto::Off => Bitcode::Off,
            Lto::Yes => Bitcode::Run(None),
            Lto::No => Bitcode::No,
        }
    } else {
        match (above, needs_object(&target.types)) {
            (Bitcode::Run(_), false) => Bitcode::Only,
            (Bitcode::Run(_) | Bitcode::Only, true) => with_object(&target.types),
            (other, _) => other,
        }
    };
    let both = match (own, found.get(&id)) {
        (own, None) => own,
        (Bitcode::Run(n), _) => Bitcode::Run(n),
        (_, Some(Bitcode::Run(n))) => Bitcode::Run(n.clone()),
        (Bitcode::Off, _) | (_, Some(Bitcode::Off)) => Bitcode::Off,
        (a, Some(b)) if a == *b => a,
        _ => Bitcode::Both,
    };
    if found.get(&id) == Some(&both) {
        return Ok(());
    }
    found.insert(id, both.clone());
    for n in s.graph.needs(id) {
        bitcode_of(s, n.unit, both.clone(), found)?;
    }
    Ok(())
}
